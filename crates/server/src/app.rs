//! What the service knows right now, and how it is kept up to date.

use std::ffi::{OsStr, OsString};
use std::io::{ErrorKind, Read};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use sccache_dash_api::{Range, View};
use serde_json::Value;
use wait_timeout::ChildExt;

use crate::history::{History, Tracker};
use crate::stats::{self, Snapshot};
use crate::view;

/// How often sccache is asked for its counters.
pub const POLL: Duration = Duration::from_secs(10);
/// A sccache command that takes longer than this counts as failed.
const COMMAND_TIMEOUT: Duration = Duration::from_secs(20);
const PRUNE_EVERY: Duration = Duration::from_secs(86_400);
/// The ranges a view is kept for, in the order they are cached.
pub const RANGES: [Range; 5] = [
    Range::Hour,
    Range::Day,
    Range::Week,
    Range::Month,
    Range::SinceReset,
];

pub struct Config {
    /// The sccache command the service runs.
    pub sccache: OsString,
    /// The SQLite file the history is saved in.
    pub history: PathBuf,
}

impl Config {
    /// `SCCACHE_DASH_SCCACHE` names the sccache command (`sccache` when unset); the history
    /// lives in `$XDG_DATA_HOME/sccache-dash/history.db`.
    pub fn from_env() -> Result<Config, String> {
        let sccache = std::env::var_os("SCCACHE_DASH_SCCACHE").unwrap_or_else(|| "sccache".into());
        let dir = dirs::data_dir()
            .ok_or("cannot find the data directory ($XDG_DATA_HOME, or ~/.local/share)")?;
        Ok(Config {
            sccache,
            history: dir.join("sccache-dash").join("history.db"),
        })
    }
}

pub fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// The last reading sccache answered.
pub struct Live {
    pub at: i64,
    pub snapshot: Snapshot,
    /// sccache's output, exactly as it printed it.
    pub raw_text: String,
}

#[derive(Default)]
pub struct State {
    pub live: Option<Live>,
    /// sccache's output of the last good reading, as JSON.
    pub raw: Option<Value>,
    pub client_version: Option<String>,
    /// Why there is no live reading.
    pub error: Option<String>,
    /// What the previous poll and the last saved row saw.
    pub tracker: Tracker,
    /// One view per range of [`RANGES`], made after every poll.
    pub views: Vec<View>,
    /// How long making those views took at the last poll.
    pub views_took: Duration,
    /// Whether a failure to save, and the first timing, have already been reported.
    pub reported: bool,
}

pub struct App {
    pub cfg: Config,
    state: Mutex<State>,
    /// Wakes the polling task, as `/api/zero` needs: only that task holds the database.
    wake: (Sender<()>, Mutex<Option<Receiver<()>>>),
}

impl App {
    pub fn new(cfg: Config) -> App {
        let (send, receive) = channel();
        App {
            cfg,
            state: Mutex::new(State::default()),
            wake: (send, Mutex::new(Some(receive))),
        }
    }

    pub fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The view made for `range` at the last poll. A request never touches the database.
    pub fn view(&self, range: Range) -> View {
        let state = self.lock();
        match state.views.get(index(range)) {
            Some(view) => view.clone(),
            None => View {
                range: Some(range),
                ..View::default()
            },
        }
    }

    /// Opens the history for the polling task: what is too old is deleted, and what the
    /// previous run remembered is taken over.
    pub fn open_history(&self, now: i64) -> Result<History, String> {
        let file = self.cfg.history.display().to_string();
        let history =
            History::open(&self.cfg.history).map_err(|e| format!("cannot open {file}: {e}"))?;
        history
            .prune(now)
            .map_err(|e| format!("cannot prune {file}: {e}"))?;
        self.lock().tracker = history.tracker();
        Ok(history)
    }

    pub fn poll(&self, history: &History) {
        self.poll_at(history, unix_now());
    }

    /// Asks sccache for its counters and version, records what changed, and makes the views.
    pub fn poll_at(&self, history: &History, now: i64) {
        let version = run(&self.cfg.sccache, &["--version"])
            .ok()
            .and_then(|text| {
                text.split_whitespace()
                    .find(|w| w.starts_with(|c: char| c.is_ascii_digit()))
                    .map(str::to_owned)
            });
        let read = run(
            &self.cfg.sccache,
            &["--show-stats", "--stats-format", "json"],
        )
        .and_then(|text| stats::parse(&text).map(|snapshot| (text, snapshot)));
        let mut state = self.lock();
        state.client_version = version;
        match read {
            Ok((text, snapshot)) => {
                state.error = None;
                state.raw = serde_json::from_str(&text).ok();
                state.live = Some(Live {
                    at: now,
                    snapshot,
                    raw_text: text,
                });
            }
            Err(e) => {
                state.error = Some(e);
                state.live = None;
                state.raw = None;
            }
        }
        let file = self.cfg.history.display().to_string();
        if let Some(counters) = state.live.as_ref().map(|l| l.snapshot.counters.clone()) {
            match history.record(&mut state.tracker, &counters, now) {
                Ok(()) => {}
                Err(e) if !state.reported => {
                    state.reported = true;
                    eprintln!("sccache-dash: cannot save history to {file}: {e}");
                }
                Err(_) => {}
            }
        }
        let started = Instant::now();
        state.views = view::all(history, &state, now);
        state.views_took = started.elapsed();
        if !state.reported {
            state.reported = true;
            eprintln!(
                "sccache-dash: {} rows of history in {}; the five views take {:.2} ms per poll",
                history.row_count().unwrap_or(0),
                file,
                state.views_took.as_secs_f64() * 1e3
            );
        }
    }

    /// Runs `sccache --zero-stats`; the saved history stays as it is.
    pub fn zero(&self) -> Result<(), String> {
        run(&self.cfg.sccache, &["--zero-stats"])?;
        // The counters are read again right away by the polling task, which owns the database.
        let _ = self.wake.0.send(());
        Ok(())
    }

    /// Polls sccache every [`POLL`] (sooner when woken) and prunes the history once a day,
    /// until the process ends. This task alone holds the database.
    pub fn keep_updated(self: Arc<Self>) {
        thread::spawn(move || {
            let history = match self.open_history(unix_now()) {
                Ok(history) => history,
                Err(e) => {
                    eprintln!("sccache-dash: {e}");
                    std::process::exit(1);
                }
            };
            let wake = self
                .wake
                .1
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .take();
            let mut pruned = Instant::now();
            loop {
                self.poll(&history);
                if pruned.elapsed() >= PRUNE_EVERY {
                    pruned = Instant::now();
                    if let Err(e) = history.prune(unix_now()) {
                        eprintln!(
                            "sccache-dash: cannot prune {}: {e}",
                            self.cfg.history.display()
                        );
                    }
                }
                match &wake {
                    Some(receiver) => {
                        let _ = receiver.recv_timeout(POLL);
                    }
                    None => thread::sleep(POLL),
                }
            }
        });
    }
}

/// Where a range's view is kept.
fn index(range: Range) -> usize {
    RANGES.iter().position(|r| *r == range).unwrap_or(1)
}

/// Runs sccache and returns what it printed; `Err` says why when it is missing, fails or hangs.
fn run(sccache: &OsStr, args: &[&str]) -> Result<String, String> {
    let mut child = Command::new(sccache)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| match e.kind() {
            ErrorKind::NotFound => format!(
                "`{} {}`: command not found",
                sccache.to_string_lossy(),
                args.join(" ")
            ),
            _ => format!("`{} {}`: {e}", sccache.to_string_lossy(), args.join(" ")),
        })?;
    let named = format!("`{} {}`", sccache.to_string_lossy(), args.join(" "));
    match child.wait_timeout(COMMAND_TIMEOUT) {
        Ok(Some(status)) if status.success() => {}
        Ok(Some(status)) => return Err(format!("{named} exited with {status}")),
        Ok(None) => {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!(
                "{named} did not answer within {} seconds",
                COMMAND_TIMEOUT.as_secs()
            ));
        }
        Err(e) => return Err(format!("{named}: {e}")),
    }
    let mut text = String::new();
    if let Some(mut out) = child.stdout.take() {
        out.read_to_string(&mut text)
            .map_err(|e| format!("{named}: {e}"))?;
    }
    Ok(text)
}
