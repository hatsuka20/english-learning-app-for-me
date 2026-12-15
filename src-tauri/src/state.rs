use std::{
    path::Path,
    sync::{Mutex, MutexGuard, PoisonError},
};

use chrono::{DateTime, FixedOffset, Local, TimeDelta};
use eitan_core::{Connection, Result, clock::Clock, db, settings};

pub struct AppState {
    conn: Mutex<Connection>,
    popup: Mutex<PopupTimes>,
}

/// Forgotten when the app exits.
#[derive(Debug, Default, Clone, Copy)]
pub struct PopupTimes {
    pub last_closed_at: Option<DateTime<FixedOffset>>,
    pub snoozed_until: Option<DateTime<FixedOffset>>,
}

impl AppState {
    pub fn open(path: &Path) -> Result<Self> {
        Ok(Self {
            conn: Mutex::new(db::open(path)?),
            popup: Mutex::default(),
        })
    }

    pub fn with_db<T>(
        &self,
        f: impl FnOnce(&mut Connection, &dyn Clock) -> Result<T>,
    ) -> Result<T> {
        // A panic cannot leave the database half-written: open transactions roll back.
        let mut conn = lock(&self.conn);
        let clock = SystemClock::new(&conn)?;
        f(&mut conn, &clock)
    }

    pub fn now(&self) -> Result<DateTime<FixedOffset>> {
        self.with_db(|_, clock| Ok(clock.now()))
    }

    pub fn popup(&self) -> MutexGuard<'_, PopupTimes> {
        lock(&self.popup)
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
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
