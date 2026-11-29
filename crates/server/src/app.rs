//! What the service knows right now, and how it is kept up to date. One task polls sccache, and
//! it alone holds the history and makes the views; requests only read what it made.

use std::ffi::{OsStr, OsString};
use std::io::{ErrorKind, Read};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use sccache_dash_api::{Range, View};
use serde_json::Value;
use wait_timeout::ChildExt;

use crate::history::{History, Tracker};
use crate::stats::Snapshot;
use crate::view::{self, Builds};

/// How often sccache is asked for its counters.
pub const POLL: Duration = Duration::from_secs(10);
/// A sccache command that takes longer than this counts as failed.
const COMMAND_TIMEOUT: Duration = Duration::from_secs(20);
const PRUNE_EVERY: Duration = Duration::from_secs(86_400);
/// When starting sccache's server fails, it is not tried again sooner than this.
pub const START_EVERY: i64 = 60;
/// The port sccache's server listens on when `SCCACHE_SERVER_PORT` does not say.
const SCCACHE_PORT: u16 = 4226;

pub struct Config {
    /// The sccache command the service runs.
    pub sccache: OsString,
    /// The SQLite file the history is saved in.
    pub history: PathBuf,
    /// Whether to start sccache's server when none is listening. Off unless asked for: a
    /// server started from here has this program's environment, not the builds', so it can
    /// come up with another cache size or folder, and sccache trims the cache to the size
    /// it is started with.
    pub start_sccache: bool,
}

impl Config {
    /// `SCCACHE_DASH_SCCACHE` names the sccache command (`sccache` when unset);
    /// `SCCACHE_DASH_START_SCCACHE=1` lets it start sccache's server; the history
    /// lives in `$XDG_DATA_HOME/sccache-dash/history.db`.
    pub fn from_env() -> Result<Config, String> {
        let sccache = std::env::var_os("SCCACHE_DASH_SCCACHE").unwrap_or_else(|| "sccache".into());
        let dir = dirs::data_dir()
            .ok_or("cannot find the data directory ($XDG_DATA_HOME, or ~/.local/share)")?;
        Ok(Config {
            sccache,
            history: dir.join("sccache-dash").join("history.db"),
            start_sccache: std::env::var_os("SCCACHE_DASH_START_SCCACHE").is_some_and(|v| v == "1"),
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
    /// Why sccache counts as not running.
    pub error: Option<String>,
    /// What the previous poll and the last saved row saw.
    pub tracker: Tracker,
    /// One view per range of [`Range::ALL`], made after every poll.
    pub views: Vec<View>,
    /// How long making those views took at the last poll, and how many rows the database
    /// handed out for it: a count of the work, which does not depend on how busy the machine is.
    pub views_took: Duration,
    pub views_rows: usize,
    /// Whether a failure to save has already been reported.
    pub warned: bool,
    /// How many polls have had their timing reported: the first two.
    pub reported: u8,
}

/// Whether an sccache server is listening.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Probe {
    Running,
    NotRunning,
    /// It could not be told; nothing is started then.
    Unknown,
}

pub type Prober = Arc<dyn Fn() -> Probe + Send + Sync>;

pub struct App {
    pub cfg: Config,
    state: Mutex<State>,
    /// Wakes the polling task, as `/api/zero` needs: only that task holds the database.
    wake: (Sender<()>, Mutex<Option<Receiver<()>>>),
    probe: Prober,
}

impl App {
    pub fn new(cfg: Config) -> App {
        App::with_probe(cfg, Arc::new(server_listening))
    }

    /// With a stand-in for the check on sccache's server, as tests need.
    pub fn with_probe(cfg: Config, probe: Prober) -> App {
        let (send, receive) = channel();
        App {
            cfg,
            state: Mutex::new(State::default()),
            wake: (send, Mutex::new(Some(receive))),
            probe,
        }
    }

    pub fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The view made for `range` at the last poll. A request never touches the database.
    pub fn view(&self, range: Range) -> View {
        let state = self.lock();
        let index = Range::ALL.iter().position(|r| *r == range).unwrap_or(1);
        match state.views.get(index) {
            Some(view) => view.clone(),
            None => View {
                range: Some(range),
                ..View::default()
            },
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
            let mut task = match Task::open(&self.cfg.history, unix_now()) {
                Ok(task) => task,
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
                task.poll(&self, unix_now());
                if pruned.elapsed() >= PRUNE_EVERY {
                    pruned = Instant::now();
                    if let Err(e) = task.history.prune(unix_now()) {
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

/// The polling task's own things: the history, whose connection is not shared, and what it has
/// learned of build times.
pub struct Task {
    pub history: History,
    builds: Builds,
    /// When sccache's server was last tried to start, and why it is still not running.
    started_at: Option<i64>,
    start_error: Option<String>,
    /// Whether the totals the last run remembered have been put back into the shared state.
    resumed: bool,
}

impl Task {
    /// Opens the history file, deleting what is too old.
    pub fn open(path: &Path, now: i64) -> Result<Task, String> {
        let history = History::open(path)?;
        history
            .prune(now)
            .map_err(|e| format!("cannot prune {}: {e}", path.display()))?;
        Ok(Task::with(history))
    }

    /// An empty history that is never written to disk, for tests.
    pub fn memory() -> Task {
        Task::with(History::memory().expect("an in-memory database"))
    }

    fn with(history: History) -> Task {
        Task {
            history,
            builds: Builds::new(),
            started_at: None,
            start_error: None,
            resumed: false,
        }
    }

    /// Asks sccache for its counters and version, starting its server if none is listening,
    /// records what changed, and makes the views.
    pub fn poll(&mut self, app: &App, now: i64) {
        let version = run(&app.cfg.sccache, &["--version"]).ok().and_then(|text| {
            text.split_whitespace()
                .find(|w| w.starts_with(|c: char| c.is_ascii_digit()))
                .map(str::to_owned)
        });
        let mut read = read_stats(&app.cfg.sccache);
        // Without a server, `--show-stats` answers with empty counters rather than starting one.
        let probe = (app.probe)();
        match (probe, read.is_ok()) {
            (Probe::NotRunning, true) => match self.start_server(app, now) {
                Ok(()) => read = read_stats(&app.cfg.sccache),
                Err(e) => self.start_error = Some(e),
            },
            (Probe::Running | Probe::Unknown, _) => self.start_error = None,
            (Probe::NotRunning, false) => {}
        }
        let mut state = app.lock();
        if !self.resumed {
            // Carry on where the last run stopped: its running totals are the base that the work
            // not yet in a row is counted from, so a restart neither drops it nor counts it twice.
            self.resumed = true;
            state.tracker = self.history.tracker();
        }
        state.client_version = version;
        match read {
            Ok((text, snapshot)) => {
                state.error = self.start_error.clone();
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
        if let Some(counters) = state.live.as_ref().map(|l| l.snapshot.counters.clone()) {
            match self.history.record(&mut state.tracker, &counters, now) {
                Ok(()) => {}
                Err(e) if !state.warned => {
                    state.warned = true;
                    eprintln!(
                        "sccache-dash: cannot save history to {}: {e}",
                        app.cfg.history.display()
                    );
                }
                Err(_) => {}
            }
        }
        let started = Instant::now();
        self.history.take_fetched();
        self.builds.refresh(&self.history, now);
        state.views = view::all(&self.history, &self.builds, &state, now);
        state.views_took = started.elapsed();
        state.views_rows = self.history.take_fetched();
        // Reported for the first two polls: the first reads the build observations and draws the
        // bootstrap, the second shows what every later poll costs.
        if state.reported < 2 {
            state.reported += 1;
            eprintln!(
                "sccache-dash: {} rows of history in {}; the five views take {:.2} ms and {} rows per poll",
                self.history.row_count().unwrap_or(0),
                app.cfg.history.display(),
                state.views_took.as_secs_f64() * 1e3,
                state.views_rows
            );
        }
    }

    /// Starts sccache's server when none is listening and that was asked for, at most once a minute. `Err` says why
    /// there is none, including when an earlier attempt is still being waited out.
    fn start_server(&mut self, app: &App, now: i64) -> Result<(), String> {
        if !app.cfg.start_sccache {
            return Err("no sccache server is running; your next build starts it".to_owned());
        }
        if let Some(when) = self.started_at {
            if now - when < START_EVERY {
                return Err(self
                    .start_error
                    .clone()
                    .unwrap_or_else(|| "no sccache server is running".to_owned()));
            }
        }
        self.started_at = Some(now);
        run(&app.cfg.sccache, &["--start-server"])
            .map(|_| ())
            .map_err(|e| {
                format!("no sccache server is running and `sccache --start-server` failed: {e}")
            })
    }
}

fn read_stats(sccache: &OsStr) -> Result<(String, Snapshot), String> {
    run(sccache, &["--show-stats", "--stats-format", "json"])
        .and_then(|text| crate::stats::parse(&text).map(|snapshot| (text, snapshot)))
}

/// Whether an sccache server is listening, found the way its client finds it (`get_addr` in
/// sccache 0.18): `SCCACHE_SERVER_UDS` names its socket, otherwise it is on 127.0.0.1 at the
/// port `SCCACHE_SERVER_PORT` gives, 4226 by default. Only a connection is made and closed
/// again: no request is sent, so nothing is started, read or reset.
pub fn server_listening() -> Probe {
    if let Some(path) = std::env::var_os("SCCACHE_SERVER_UDS").filter(|p| !p.is_empty()) {
        return match std::os::unix::net::UnixStream::connect(path) {
            Ok(_) => Probe::Running,
            Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::ConnectionRefused) => {
                Probe::NotRunning
            }
            Err(_) => Probe::Unknown,
        };
    }
    let port = std::env::var("SCCACHE_SERVER_PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(SCCACHE_PORT);
    match TcpStream::connect_timeout(
        &SocketAddr::from(([127, 0, 0, 1], port)),
        Duration::from_millis(500),
    ) {
        Ok(_) => Probe::Running,
        Err(e) if e.kind() == ErrorKind::ConnectionRefused => Probe::NotRunning,
        Err(_) => Probe::Unknown,
    }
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
