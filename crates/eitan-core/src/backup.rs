//! A copy of the database once a day, of which the newest few are kept.

use std::{
    fs,
    path::{Path, PathBuf},
};

use chrono::NaiveDate;
use rusqlite::Connection;

use crate::{Error, Result, clock::Clock};

/// How many daily copies stay.
pub const KEEP: usize = 7;

const PREFIX: &str = "eitan-";
const SUFFIX: &str = ".db";

/// Copies the database into `dir` unless today's copy exists. Returns the new file. "Today"
/// follows the local calendar, not the study day.
pub fn daily(conn: &Connection, dir: &Path, clock: &dyn Clock) -> Result<Option<PathBuf>> {
    let today = clock.now().date_naive();
    let path = dir.join(file_name(today));
    if path.exists() {
        return Ok(None);
    }
    fs::create_dir_all(dir)?;
    // A half-written copy must never look like a finished one.
    let partial = path.with_extension("db.partial");
    if partial.exists() {
        fs::remove_file(&partial)?;
    }
    let target = partial
        .to_str()
        .ok_or_else(|| Error::Invalid(format!("unusable backup path {}", partial.display())))?;
    // Unlike a file copy, this is consistent even while the app writes through another connection.
    conn.execute("VACUUM INTO ?1", [target])?;
    fs::rename(&partial, &path)?;
    prune(dir)?;
    Ok(Some(path))
}

fn file_name(date: NaiveDate) -> String {
    format!("{PREFIX}{date}{SUFFIX}")
}

/// Removes all but the newest [`KEEP`] copies. Other files are left alone.
fn prune(dir: &Path) -> Result<()> {
    let mut copies: Vec<(NaiveDate, PathBuf)> = vec![];
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name();
        let date = name
            .to_str()
            .and_then(|name| name.strip_prefix(PREFIX)?.strip_suffix(SUFFIX))
            .and_then(|date| NaiveDate::parse_from_str(date, "%Y-%m-%d").ok());
        if let Some(date) = date {
            copies.push((date, entry.path()));
        }
    }
    copies.sort_by_key(|(date, _)| std::cmp::Reverse(*date));
    for (_, path) in copies.into_iter().skip(KEEP) {
        fs::remove_file(path)?;
    }
    Ok(())
}
