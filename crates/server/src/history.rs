//! The saved history in one SQLite file. Each row holds what changed since the row before it,
//! so that a range total is one indexed `SELECT SUM(...)` and the chart one `GROUP BY`. Rows come
//! at most one a minute and only when sccache's counters changed; a stretch without rows is a gap.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use rusqlite::{params, params_from_iter, Connection, OptionalExtension};
use sccache_dash_api::Totals;
use sccache_dash_stats::Observation;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::stats::{Counters, COMPILE};

/// Rows older than this are deleted.
pub const KEEP_DAYS: i64 = 30;
/// Never more than one saved row per minute.
pub const MIN_ROW_SECS: i64 = 60;

const NANOS: f64 = 1e9;

/// The counters of a reading, each visited once: every query goes through this list.
macro_rules! each {
    ($m:ident!($($a:tt)*)) => {
        $m!(requests, executed, hits, misses, not_cacheable, unsupported_compiler, not_compile,
            timeouts, read_errors, write_errors, other_errors, compile_fails, forced_recaches,
            cache_writes; $($a)*)
    };
}
macro_rules! names {
    ($($c:ident),* ;) => { concat!($(",", stringify!($c)),*) };
}
macro_rules! defs {
    ($($c:ident),* ;) => { concat!($(",", stringify!($c), " INTEGER NOT NULL DEFAULT 0"),*) };
}
macro_rules! sums {
    ($($c:ident),* ;) => { concat!($(", SUM(", stringify!($c), ") AS ", stringify!($c)),*) };
}
macro_rules! totals_of {
    ($($c:ident),* ; $row:expr) => { Totals { $( $c: $row.get::<_, i64>(stringify!($c))?.max(0) as u64, )* } };
}
macro_rules! push {
    ($($c:ident),* ; $t:expr, $v:expr) => { $( $v.push(Box::new($t.$c as i64) as Box<dyn rusqlite::ToSql>); )* };
}

const NAMES: &str = each!(names!());
const DEFS: &str = each!(defs!());
const SUMS: &str = each!(sums!());

const OTHER_TABLES: &str = "
CREATE TABLE IF NOT EXISTS reading_languages (t INTEGER NOT NULL, language TEXT NOT NULL, hits INTEGER NOT NULL, misses INTEGER NOT NULL, errors INTEGER NOT NULL, PRIMARY KEY (t, language)) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS not_cached (t INTEGER NOT NULL, reason TEXT NOT NULL, count INTEGER NOT NULL, PRIMARY KEY (t, reason)) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS build_obs (t INTEGER NOT NULL, language TEXT NOT NULL, compiles INTEGER NOT NULL, seconds REAL NOT NULL, PRIMARY KEY (t, language)) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS build_obs_language ON build_obs (language);
CREATE TABLE IF NOT EXISTS state (key TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;";

/// One point of the histogram of build times: the builds of one language that finished between
/// two polls ten seconds apart.
#[derive(Clone, Debug, PartialEq)]
pub struct BuildObs {
    pub t: i64,
    pub language: String,
    pub compiles: u64,
    pub seconds: f64,
}

/// What is remembered between polls, so that differences survive a restart of sccache-dash.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Tracker {
    /// The running totals at the previous poll.
    pub last_poll: Option<Counters>,
    /// The running totals when the last row was saved.
    pub row_base: Option<Counters>,
    /// When the last row was saved.
    pub row_at: i64,
}

/// What the live reading adds since the last saved row.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub t: i64,
    /// sccache's counters went back to zero before this row.
    pub reset: bool,
    pub delta: Counters,
}

/// One bucket of the chart as SQLite adds it up; `b` is the bucket's number.
#[derive(Clone, Debug, PartialEq)]
pub struct BucketRow {
    pub b: i64,
    pub reset: bool,
    /// When the first and the last row in the bucket are dated.
    pub first: i64,
    pub last: i64,
    pub hits: u64,
    pub misses: u64,
    pub other: u64,
    pub errors: u64,
}

/// One language's hits and misses in one bucket of the chart.
#[derive(Clone, Debug, PartialEq)]
pub struct BucketLangs {
    pub b: i64,
    pub language: String,
    pub hits: u64,
    pub misses: u64,
}

pub struct History {
    conn: Connection,
    /// How many rows queries have handed out since the last look: a count of the work done.
    fetched: Cell<usize>,
}

impl History {
    /// Opens (or creates) the file in WAL mode. The connection belongs to the task that polls.
    pub fn open(path: &Path) -> Result<History, String> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        Self::init(Connection::open(path).map_err(|e| format!("{}: {e}", path.display()))?)
            .map_err(|e| e.to_string())
    }

    /// An empty history that is never written to disk, for tests.
    pub fn memory() -> rusqlite::Result<History> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> rusqlite::Result<History> {
        let _: String = conn.query_row("PRAGMA journal_mode = WAL", [], |row| row.get(0))?;
        conn.busy_timeout(Duration::from_secs(5))?;
        conn.execute_batch(&format!(
            "CREATE TABLE IF NOT EXISTS readings (t INTEGER PRIMARY KEY, reset INTEGER NOT NULL DEFAULT 0{DEFS}, \
             compilations INTEGER NOT NULL DEFAULT 0, hit_read REAL NOT NULL DEFAULT 0, \
             cache_write REAL NOT NULL DEFAULT 0, compile REAL NOT NULL DEFAULT 0);\n{OTHER_TABLES}"
        ))?;
        Ok(History {
            conn,
            fetched: Cell::new(0),
        })
    }

    /// How many rows queries handed out since the last look.
    pub fn take_fetched(&self) -> usize {
        self.fetched.replace(0)
    }

    fn count(&self, rows: usize) {
        self.fetched.set(self.fetched.get() + rows);
    }

    /// Deletes the rows older than [`KEEP_DAYS`], and says how many went.
    pub fn prune(&self, now: i64) -> rusqlite::Result<usize> {
        let cutoff = now - KEEP_DAYS * 86_400;
        let mut gone = 0;
        for table in ["readings", "reading_languages", "not_cached", "build_obs"] {
            gone += self
                .conn
                .execute(&format!("DELETE FROM {table} WHERE t < ?1"), [cutoff])?;
        }
        Ok(gone)
    }

    fn state<T: DeserializeOwned>(&self, key: &str) -> Option<T> {
        let text: Option<String> = self
            .conn
            .query_row("SELECT value FROM state WHERE key = ?1", [key], |row| {
                row.get(0)
            })
            .optional()
            .ok()?;
        text.and_then(|text| serde_json::from_str(&text).ok())
    }

    fn set_state<T: Serialize>(&self, key: &str, value: &T) -> rusqlite::Result<()> {
        let value = serde_json::to_string(value)
            .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
        self.conn.execute(
            "INSERT INTO state (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    /// What the previous run of sccache-dash remembered, so that it carries on where it stopped.
    pub fn tracker(&self) -> Tracker {
        self.state("tracker").unwrap_or_default()
    }

    /// Records what a poll saw at `now`: a build-time observation when one language's builds
    /// finished since the previous poll, a row when one is due and something changed, and the
    /// totals for next time.
    pub fn record(&self, tracker: &mut Tracker, c: &Counters, now: i64) -> rusqlite::Result<()> {
        if let Some(previous) = &tracker.last_poll {
            let (since, _) = c.since(previous);
            if let Some((language, _)) = since.one_missed_language() {
                self.conn.execute(
                    "INSERT OR REPLACE INTO build_obs (t, language, compiles, seconds) VALUES (?1, ?2, ?3, ?4)",
                    params![now, language, since.compilations as i64, since.ns[COMPILE] as f64 / NANOS],
                )?;
            }
        }
        // The first reading ever is a baseline. After it: a row a minute at most, and only when something changed.
        match &tracker.row_base {
            None => {
                tracker.row_base = Some(c.clone());
                tracker.row_at = now;
            }
            Some(base) => {
                let (diff, reset) = c.since(base);
                if (diff != Counters::default() || reset) && now - tracker.row_at >= MIN_ROW_SECS {
                    self.save(now, &diff, reset)?;
                    tracker.row_base = Some(c.clone());
                    tracker.row_at = now;
                }
            }
        }
        tracker.last_poll = Some(c.clone());
        self.set_state("tracker", tracker)
    }

    /// Writes what changed since the row before.
    fn save(&self, t: i64, diff: &Counters, reset: bool) -> rusqlite::Result<()> {
        let mut values: Vec<Box<dyn rusqlite::ToSql>> = vec![Box::new(t), Box::new(reset)];
        each!(push!(diff.totals, values));
        values.push(Box::new(diff.compilations as i64));
        for n in diff.ns {
            values.push(Box::new(n as f64 / NANOS));
        }
        let marks = vec!["?"; NAMES.matches(',').count()].join(", ");
        let sql = format!(
            "INSERT INTO readings (t, reset{NAMES}, compilations, hit_read, cache_write, compile) VALUES (?, ?, {marks}, ?, ?, ?, ?)"
        );
        self.conn
            .execute(&sql, params_from_iter(values.iter().map(|v| v.as_ref())))?;
        let mut langs = self
            .conn
            .prepare("INSERT INTO reading_languages (t, language, hits, misses, errors) VALUES (?1, ?2, ?3, ?4, ?5)")?;
        for (name, v) in &diff.langs {
            langs.execute(params![t, name, v[0] as i64, v[1] as i64, v[2] as i64])?;
        }
        let mut reasons = self
            .conn
            .prepare("INSERT INTO not_cached (t, reason, count) VALUES (?1, ?2, ?3)")?;
        for (reason, count) in &diff.not_cached {
            reasons.execute(params![t, reason, *count as i64])?;
        }
        Ok(())
    }

    /// The counters summed over the rows from `from` (inclusive) to `to` (exclusive): one indexed
    /// query. `None` when there is no row in that time. Languages and reasons are not part of it.
    pub fn sums(&self, from: i64, to: i64) -> rusqlite::Result<Option<Counters>> {
        let sql = format!(
            "SELECT COUNT(*){SUMS}, SUM(compilations) AS compilations, SUM(hit_read) AS hit_read, \
             SUM(cache_write) AS cache_write, SUM(compile) AS compile FROM readings WHERE t >= ?1 AND t < ?2"
        );
        self.count(1);
        self.conn.query_row(&sql, params![from, to], |row| {
            let rows: i64 = row.get(0)?;
            let nanos = |name: &str| -> rusqlite::Result<u64> {
                Ok((row.get::<_, f64>(name)? * NANOS).round().max(0.0) as u64)
            };
            Ok(if rows > 0 {
                Some(Counters {
                    totals: each!(totals_of!(row)),
                    compilations: row.get::<_, i64>("compilations")?.max(0) as u64,
                    ns: [nanos("hit_read")?, nanos("cache_write")?, nanos("compile")?],
                    ..Counters::default()
                })
            } else {
                None
            })
        })
    }

    /// The rows from `from` (inclusive) to `to` (exclusive), oldest first, each with what had
    /// changed since the row before.
    pub fn rows(&self, from: i64, to: i64) -> rusqlite::Result<Vec<Row>> {
        let sql = format!(
            "SELECT t, reset{NAMES}, compilations, hit_read, cache_write, compile FROM readings WHERE t >= ?1 AND t < ?2 ORDER BY t"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(params![from, to], |row| {
            let nanos = |name: &str| -> rusqlite::Result<u64> {
                Ok((row.get::<_, f64>(name)? * NANOS).round().max(0.0) as u64)
            };
            Ok(Row {
                t: row.get("t")?,
                reset: row.get::<_, i64>("reset")? != 0,
                delta: Counters {
                    totals: each!(totals_of!(row)),
                    compilations: row.get::<_, i64>("compilations")?.max(0) as u64,
                    ns: [nanos("hit_read")?, nanos("cache_write")?, nanos("compile")?],
                    ..Counters::default()
                },
            })
        })?;
        let rows = rows.collect::<rusqlite::Result<Vec<_>>>()?;
        self.count(rows.len());
        Ok(rows)
    }

    /// The chart's counts, one row per bucket: bucket `b` holds the rows dated from
    /// `from + b * len` on, for `t` below `to`.
    pub fn bucket_rows(&self, from: i64, len: i64, to: i64) -> rusqlite::Result<Vec<BucketRow>> {
        let sql = "SELECT (t - ?1) / ?2 AS b, MAX(reset) != 0 AS reset, MIN(t) AS first, MAX(t) AS last, \
                     SUM(hits) AS hits, SUM(misses) AS misses, \
                     SUM(not_cacheable) + SUM(unsupported_compiler) + SUM(not_compile) AS other, \
                     SUM(read_errors) + SUM(write_errors) + SUM(other_errors) AS errors \
                     FROM readings WHERE t >= ?1 AND t < ?3 GROUP BY b";
        let mut stmt = self.conn.prepare(sql)?;
        let rows = stmt.query_map(params![from, len, to], |row| {
            Ok(BucketRow {
                b: row.get("b")?,
                reset: row.get::<_, i64>("reset")? != 0,
                first: row.get("first")?,
                last: row.get("last")?,
                hits: row.get::<_, i64>("hits")?.max(0) as u64,
                misses: row.get::<_, i64>("misses")?.max(0) as u64,
                other: row.get::<_, i64>("other")?.max(0) as u64,
                errors: row.get::<_, i64>("errors")?.max(0) as u64,
            })
        })?;
        let rows = rows.collect::<rusqlite::Result<Vec<_>>>()?;
        self.count(rows.len());
        Ok(rows)
    }

    /// Each language's hits and misses per bucket of the chart.
    pub fn bucket_languages(
        &self,
        from: i64,
        len: i64,
        to: i64,
    ) -> rusqlite::Result<Vec<BucketLangs>> {
        let mut stmt = self.conn.prepare(
            "SELECT (t - ?1) / ?2 AS b, language, SUM(hits) AS hits, SUM(misses) AS misses \
             FROM reading_languages WHERE t >= ?1 AND t < ?3 GROUP BY b, language",
        )?;
        let rows = stmt.query_map(params![from, len, to], |row| {
            Ok(BucketLangs {
                b: row.get("b")?,
                language: row.get(1)?,
                hits: row.get::<_, i64>(2)?.max(0) as u64,
                misses: row.get::<_, i64>(3)?.max(0) as u64,
            })
        })?;
        let rows = rows.collect::<rusqlite::Result<Vec<_>>>()?;
        self.count(rows.len());
        Ok(rows)
    }

    /// (language, [hits, misses, errors]) summed over the rows from `from` to `to`.
    pub fn languages(&self, from: i64, to: i64) -> rusqlite::Result<Vec<(String, [u64; 3])>> {
        let mut stmt = self.conn.prepare(
            "SELECT language, SUM(hits), SUM(misses), SUM(errors) FROM reading_languages WHERE t >= ?1 AND t < ?2 GROUP BY language ORDER BY language",
        )?;
        let out = stmt.query_map(params![from, to], |row| {
            Ok((
                row.get(0)?,
                [
                    row.get::<_, i64>(1)?.max(0) as u64,
                    row.get::<_, i64>(2)?.max(0) as u64,
                    row.get::<_, i64>(3)?.max(0) as u64,
                ],
            ))
        })?;
        let out = out.collect::<rusqlite::Result<Vec<_>>>()?;
        self.count(out.len());
        Ok(out)
    }

    /// (reason, count) summed over the rows from `from` to `to`.
    pub fn reasons(&self, from: i64, to: i64) -> rusqlite::Result<Vec<(String, u64)>> {
        let mut stmt = self.conn.prepare(
            "SELECT reason, SUM(count) FROM not_cached WHERE t >= ?1 AND t < ?2 GROUP BY reason ORDER BY reason",
        )?;
        let out = stmt.query_map(params![from, to], |row| {
            Ok((row.get(0)?, row.get::<_, i64>(1)?.max(0) as u64))
        })?;
        let out = out.collect::<rusqlite::Result<Vec<_>>>()?;
        self.count(out.len());
        Ok(out)
    }

    /// When the counters were last seen to be zeroed; `None` when they never were.
    pub fn last_reset(&self) -> rusqlite::Result<Option<i64>> {
        self.count(1);
        self.conn
            .query_row("SELECT MAX(t) FROM readings WHERE reset != 0", [], |row| {
                row.get(0)
            })
    }

    /// The oldest row there is.
    pub fn first_row(&self) -> rusqlite::Result<Option<i64>> {
        self.count(1);
        self.conn
            .query_row("SELECT MIN(t) FROM readings", [], |row| row.get(0))
    }

    /// How many rows there are, all told.
    pub fn row_count(&self) -> rusqlite::Result<usize> {
        Ok(self
            .conn
            .query_row("SELECT COUNT(*) FROM readings", [], |row| {
                row.get::<_, i64>(0)
            })? as usize)
    }

    /// `requests` summed over the rows from `from` on.
    pub fn requests_since(&self, from: i64) -> rusqlite::Result<u64> {
        self.count(1);
        let sum: i64 = self.conn.query_row(
            "SELECT COALESCE(SUM(requests), 0) FROM readings WHERE t >= ?1",
            [from],
            |row| row.get(0),
        )?;
        Ok(sum.max(0) as u64)
    }

    /// How many build observations there are and when the newest one is dated: one row, to tell
    /// whether they changed.
    pub fn build_obs_stamp(&self) -> rusqlite::Result<(i64, i64)> {
        self.count(1);
        self.conn.query_row(
            "SELECT COUNT(*), COALESCE(MAX(t), 0) FROM build_obs",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
    }

    /// The build observations dated after `after`: (language, what was seen).
    pub fn build_obs_after(&self, after: i64) -> rusqlite::Result<Vec<(String, Observation)>> {
        let mut stmt = self
            .conn
            .prepare("SELECT language, compiles, seconds FROM build_obs WHERE t > ?1 ORDER BY t")?;
        let out = stmt.query_map([after], |row| {
            Ok((
                row.get(0)?,
                Observation {
                    compiles: row.get::<_, i64>(1)?.max(0) as u64,
                    seconds: row.get(2)?,
                },
            ))
        })?;
        let out = out.collect::<rusqlite::Result<Vec<_>>>()?;
        self.count(out.len());
        Ok(out)
    }

    /// The build-time observations, per language and oldest first: the raw data of the histogram.
    pub fn build_observations(&self) -> rusqlite::Result<BTreeMap<String, Vec<BuildObs>>> {
        let mut stmt = self
            .conn
            .prepare("SELECT t, language, compiles, seconds FROM build_obs ORDER BY language, t")?;
        let out = stmt.query_map([], |row| {
            Ok(BuildObs {
                t: row.get(0)?,
                language: row.get(1)?,
                compiles: row.get::<_, i64>(2)?.max(0) as u64,
                seconds: row.get(3)?,
            })
        })?;
        let mut by_language: BTreeMap<String, Vec<BuildObs>> = BTreeMap::new();
        for obs in out {
            let obs = obs?;
            by_language
                .entry(obs.language.clone())
                .or_default()
                .push(obs);
        }
        self.count(by_language.values().map(Vec::len).sum());
        Ok(by_language)
    }
}
