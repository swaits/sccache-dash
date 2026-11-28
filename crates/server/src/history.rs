//! The saved history: one compact JSON line per reading, oldest first.

use std::fs::OpenOptions;
use std::io::{self, Write};
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::stats::Counters;

/// Readings older than this are deleted.
pub const KEEP_DAYS: i64 = 30;

/// sccache's counters at one moment.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Reading {
    /// Unix seconds.
    pub t: i64,
    #[serde(default)]
    pub c: Counters,
}

/// The saved readings; a line that cannot be read is skipped, not fatal.
pub fn load(path: &Path) -> Vec<Reading> {
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter_map(read_line)
        .collect()
}

/// One saved line. A counter the line does not have (it was written by another version of this
/// program) reads as zero rather than making the whole line unreadable.
fn read_line(line: &str) -> Option<Reading> {
    let mut value: Value = serde_json::from_str(line).ok()?;
    let defaults = serde_json::to_value(Counters::default()).ok()?;
    if let Some(counters) = value.get_mut("c") {
        fill_in(counters, &defaults);
    }
    serde_json::from_value(value).ok()
}

/// Adds the keys of `defaults` that `value` lacks, recursively.
fn fill_in(value: &mut Value, defaults: &Value) {
    let (Some(value), Some(defaults)) = (value.as_object_mut(), defaults.as_object()) else {
        return;
    };
    for (key, default) in defaults {
        match value.get_mut(key) {
            None => {
                value.insert(key.clone(), default.clone());
            }
            Some(found) => fill_in(found, default),
        }
    }
}

/// Adds one line to the end.
pub fn append(path: &Path, reading: &Reading) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut line = serde_json::to_string(reading)?;
    line.push('\n');
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?
        .write_all(line.as_bytes())
}

/// Deletes the readings older than [`KEEP_DAYS`], rewriting the file, and says how many went.
pub fn prune(readings: &mut Vec<Reading>, path: &Path, now: i64) -> io::Result<usize> {
    let cutoff = now - KEEP_DAYS * 86_400;
    let keep = readings.iter().filter(|r| r.t >= cutoff).count();
    let removed = readings.len() - keep;
    if removed == 0 {
        return Ok(0);
    }
    readings.drain(..removed);
    let mut text = String::new();
    for r in readings.iter() {
        text.push_str(&serde_json::to_string(r)?);
        text.push('\n');
    }
    let tmp = path.with_extension("jsonl.tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, path)?;
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reading(t: i64, requests: u64) -> Reading {
        Reading {
            t,
            c: Counters {
                totals: sccache_dash_api::Totals {
                    requests,
                    ..Default::default()
                },
                ..Counters::default()
            },
        }
    }

    #[test]
    fn old_lines_are_deleted_at_startup() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("history.jsonl");
        let (day, now) = (86_400, 1_764_000_000);
        for (t, n) in [
            (now - 31 * day, 1),
            (now - 30 * day + 3600, 2),
            (now - 3600, 3),
            (now, 4),
        ] {
            append(&path, &reading(t, n)).unwrap();
        }

        let mut readings = load(&path);
        assert_eq!(readings.len(), 4);
        assert_eq!(prune(&mut readings, &path, now).unwrap(), 1);
        assert_eq!(
            readings,
            vec![
                reading(now - 30 * day + 3600, 2),
                reading(now - 3600, 3),
                reading(now, 4)
            ]
        );
        let text = std::fs::read_to_string(&path).unwrap();
        let lines: Vec<_> = text.lines().collect();
        assert_eq!(lines.len(), 3, "the file itself was rewritten");
        assert!(lines[0].contains("\"requests\":2"));
        assert!(
            !path.with_extension("jsonl.tmp").exists(),
            "the temporary file is gone"
        );

        assert_eq!(
            prune(&mut readings, &path, now).unwrap(),
            0,
            "nothing more to delete"
        );
    }

    #[test]
    fn a_missing_or_damaged_file_is_not_fatal() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested").join("history.jsonl");
        assert!(load(&path).is_empty(), "no file yet");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            &path,
            "{\"t\":1,\"c\":{\"totals\":{\"requests\":7}}}\nnot json\n{\"t\":2}\n",
        )
        .unwrap();
        let readings = load(&path);
        assert_eq!(readings.len(), 2, "the unreadable line is skipped");
        assert_eq!(readings[0].c.totals.requests, 7);
        assert_eq!(
            readings[1],
            Reading {
                t: 2,
                c: Counters::default()
            },
            "missing counters read as zero"
        );
        assert_eq!(
            prune(&mut readings.clone(), &path, 1_764_000_000).unwrap(),
            2,
            "both are older than 30 days"
        );
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "",
            "and the file is emptied"
        );
    }
}
