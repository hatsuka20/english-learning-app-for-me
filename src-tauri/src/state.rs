use std::{
    path::Path,
    sync::{Mutex, PoisonError},
};

use chrono::{DateTime, FixedOffset, Local, TimeDelta};
use eitan_core::{Connection, Result, clock::Clock, db, settings};

pub struct AppState {
    conn: Mutex<Connection>,
}

impl AppState {
    pub fn open(path: &Path) -> Result<Self> {
        Ok(Self {
            conn: Mutex::new(db::open(path)?),
        })
    }

    pub fn with_db<T>(
        &self,
        f: impl FnOnce(&mut Connection, &dyn Clock) -> Result<T>,
    ) -> Result<T> {
        // A panic cannot leave the database half-written: open transactions roll back.
        let mut conn = self.conn.lock().unwrap_or_else(PoisonError::into_inner);
        let clock = SystemClock::new(&conn)?;
        f(&mut conn, &clock)
    }
}

struct SystemClock {
    offset: TimeDelta,
}

impl SystemClock {
    fn new(conn: &Connection) -> Result<Self> {
        let days = if cfg!(debug_assertions) {
            settings::load(conn)?.debug_day_offset
        } else {
            0
        };
        Ok(Self {
            offset: TimeDelta::days(days.into()),
        })
    }
}

impl Clock for SystemClock {
    fn now(&self) -> DateTime<FixedOffset> {
        Local::now().fixed_offset() + self.offset
    }
}
