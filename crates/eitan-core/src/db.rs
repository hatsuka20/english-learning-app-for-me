use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use rusqlite::{Connection, ErrorCode, Transaction, TransactionBehavior};

use crate::{Error, Result};

/// Applied in order. `PRAGMA user_version` holds how many have run. Never edit an existing file.
const MIGRATIONS: &[&str] = &[include_str!("../migrations/0001_init.sql")];

const BUSY_TIMEOUT: Duration = Duration::from_millis(5000);

/// The database path: the `--db` argument, then `EITAN_DB_PATH`, then `~/.eitan/eitan.db`.
pub fn default_db_path(arg: Option<PathBuf>) -> Result<PathBuf> {
    let env = std::env::var_os("EITAN_DB_PATH")
        .filter(|path| !path.is_empty())
        .map(PathBuf::from);
    resolve_db_path(arg, env, std::env::home_dir())
        .ok_or_else(|| Error::Invalid("the home directory is unknown".into()))
}

pub fn resolve_db_path(
    arg: Option<PathBuf>,
    env: Option<PathBuf>,
    home: Option<PathBuf>,
) -> Option<PathBuf> {
    arg.or(env)
        .or_else(|| home.map(|home| home.join(".eitan").join("eitan.db")))
}

/// Opens the database, creating and migrating it if necessary.
pub fn open(path: &Path) -> Result<Connection> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    prepare(Connection::open(path)?)
}

pub fn open_in_memory() -> Result<Connection> {
    prepare(Connection::open_in_memory()?)
}

fn prepare(mut conn: Connection) -> Result<Connection> {
    conn.busy_timeout(BUSY_TIMEOUT)?;
    enable_wal(&conn)?;
    conn.pragma_update(None, "foreign_keys", true)?;
    migrate(&mut conn)?;
    Ok(conn)
}

/// SQLite does not apply the busy timeout to the switch to WAL, so two processes opening a new
/// database at the same moment need an explicit retry.
fn enable_wal(conn: &Connection) -> Result<()> {
    const RETRY_INTERVAL: Duration = Duration::from_millis(20);
    let mut waited = Duration::ZERO;
    loop {
        match conn.pragma_update_and_check(None, "journal_mode", "WAL", |_| Ok(())) {
            Err(error)
                if error.sqlite_error_code() == Some(ErrorCode::DatabaseBusy)
                    && waited < BUSY_TIMEOUT =>
            {
                std::thread::sleep(RETRY_INTERVAL);
                waited += RETRY_INTERVAL;
            }
            result => return Ok(result?),
        }
    }
}

fn migrate(conn: &mut Connection) -> Result<()> {
    let latest = MIGRATIONS.len() as i64;
    if schema_version(conn)? == latest {
        return Ok(());
    }
    // Read the version again under the write lock: the other process may be migrating too.
    let tx = write_tx(conn)?;
    let current = schema_version(&tx)?;
    let pending = usize::try_from(current)
        .ok()
        .and_then(|done| MIGRATIONS.get(done..))
        .ok_or(Error::NewerDatabase(current))?;
    for sql in pending {
        tx.execute_batch(sql)?;
    }
    tx.pragma_update(None, "user_version", latest)?;
    tx.commit()?;
    Ok(())
}

fn schema_version(conn: &Connection) -> Result<i64> {
    Ok(conn.pragma_query_value(None, "user_version", |row| row.get(0))?)
}

/// Takes the write lock up front. A transaction that starts by reading can fail with
/// `SQLITE_BUSY` without waiting when the other process has written in the meantime.
pub(crate) fn write_tx(conn: &mut Connection) -> Result<Transaction<'_>> {
    Ok(conn.transaction_with_behavior(TransactionBehavior::Immediate)?)
}

/// Stores a fieldless enum as text.
macro_rules! sql_text_enum {
    ($type:ty { $($variant:ident => $text:literal),+ $(,)? }) => {
        impl rusqlite::types::ToSql for $type {
            fn to_sql(&self, assign: rusqlite::types::Assign<'_>) -> rusqlite::Result<()> {
                let text = match self { $(Self::$variant => $text),+ };
                rusqlite::types::ToSql::to_sql(text, assign)
            }
        }

        impl rusqlite::types::FromSql for $type {
            fn column_result(
                value: rusqlite::types::ValueRef<'_>,
            ) -> rusqlite::types::FromSqlResult<Self> {
                match value.as_str()? {
                    $($text => Ok(Self::$variant),)+
                    _ => Err(rusqlite::types::FromSqlError::InvalidType),
                }
            }
        }
    };
}
pub(crate) use sql_text_enum;
