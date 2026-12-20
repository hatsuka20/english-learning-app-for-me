use chrono::NaiveTime;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::{Error, Result, db, srs::SchedulerConfig};

/// Stored as one row per field. Missing rows fall back to the defaults.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub desired_retention: f64,
    pub max_interval_days: u32,
    pub daily_limit: u32,
    /// Local hour at which a study day starts.
    pub day_start_hour: u8,
    pub choice_count: u8,
    pub quiz_types: QuizTypes,
    pub popup_interval_min: u32,
    /// How many cards one popup asks at most.
    pub session_size: u32,
    pub quiet_hours: Option<QuietHours>,
    /// Show no popup while a full-screen app, a game or a presentation is running.
    pub pause_in_fullscreen: bool,
    /// Whether the app has turned on autostart once. The operating system holds the current
    /// state, so that a choice made in the Task Manager is respected.
    pub autostart_configured: bool,
    /// Opens the add form with the copied text, such as "Ctrl+Alt+E". Empty turns it off. The app
    /// checks the syntax, which depends on the platform.
    pub shortcut: String,
    /// Moves the clock forward for manual testing. Only debug builds of the app apply it.
    pub debug_day_offset: u32,
}

/// Which quiz types may be asked. At least one is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuizTypes {
    pub en_to_ja: bool,
    pub ja_to_en: bool,
    pub cloze: bool,
}

impl Default for QuizTypes {
    fn default() -> Self {
        Self {
            en_to_ja: true,
            ja_to_en: true,
            cloze: true,
        }
    }
}

/// Half-open local time range `[start, end)`. It may cross midnight.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuietHours {
    pub start: NaiveTime,
    pub end: NaiveTime,
}

impl QuietHours {
    pub fn contains(&self, time: NaiveTime) -> bool {
        if self.start <= self.end {
            self.start <= time && time < self.end
        } else {
            self.start <= time || time < self.end
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            desired_retention: 0.90,
            max_interval_days: 365,
            daily_limit: 50,
            day_start_hour: 4,
            choice_count: 4,
            quiz_types: QuizTypes::default(),
            popup_interval_min: 30,
            session_size: 5,
            quiet_hours: None,
            pause_in_fullscreen: true,
            autostart_configured: false,
            shortcut: "Ctrl+Alt+E".into(),
            debug_day_offset: 0,
        }
    }
}

impl Settings {
    pub fn validate(&self) -> Result<()> {
        let checks = [
            (
                "desired_retention",
                (0.80..=0.95).contains(&self.desired_retention),
            ),
            (
                "max_interval_days",
                (30..=3650).contains(&self.max_interval_days),
            ),
            ("daily_limit", (1..=500).contains(&self.daily_limit)),
            ("day_start_hour", self.day_start_hour <= 23),
            ("choice_count", matches!(self.choice_count, 4 | 6)),
            (
                "quiz_types",
                self.quiz_types.en_to_ja || self.quiz_types.ja_to_en || self.quiz_types.cloze,
            ),
            (
                "popup_interval_min",
                (1..=1440).contains(&self.popup_interval_min),
            ),
            ("session_size", (1..=50).contains(&self.session_size)),
            ("shortcut", self.shortcut.len() <= 40),
            ("debug_day_offset", self.debug_day_offset <= 3650),
        ];
        match checks.iter().find(|(_, valid)| !valid) {
            Some((name, _)) => Err(Error::Invalid(format!("{name} is out of range"))),
            None => Ok(()),
        }
    }

    pub(crate) fn scheduler(&self) -> SchedulerConfig {
        SchedulerConfig {
            desired_retention: self.desired_retention as f32,
            max_interval_days: self.max_interval_days,
        }
    }
}

pub fn load(conn: &Connection) -> Result<Settings> {
    let mut stmt = conn.prepare_cached("SELECT key, value FROM settings")?;
    let rows = stmt.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;
    let mut values = Map::new();
    for row in rows {
        let (key, value) = row?;
        values.insert(key, serde_json::from_str(&value)?);
    }
    Ok(serde_json::from_value(Value::Object(values))?)
}

pub fn save(conn: &mut Connection, settings: &Settings) -> Result<()> {
    settings.validate()?;
    let Value::Object(values) = serde_json::to_value(settings)? else {
        unreachable!("a struct with named fields serializes to an object");
    };
    let tx = db::write_tx(conn)?;
    for (key, value) in values {
        tx.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            (key, value.to_string()),
        )?;
    }
    tx.commit()?;
    Ok(())
}
