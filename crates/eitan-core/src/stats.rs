use chrono::TimeDelta;
use rusqlite::Connection;
use serde::Serialize;

use crate::{Result, clock, clock::Clock, queue, settings};

/// Study days covered by the accuracy, today included.
const WINDOW_DAYS: i64 = 7;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Stats {
    pub total_cards: u32,
    pub remaining_today: u32,
    /// First answers of a card on a study day, as in the card list.
    pub reviews_last_7_days: u32,
    /// From 0 to 1. `None` without any review.
    pub accuracy_last_7_days: Option<f64>,
}

pub fn get(conn: &Connection, clock: &dyn Clock) -> Result<Stats> {
    let summary = queue::due_summary(conn, clock)?;
    let today = clock::study_date(clock.now(), settings::load(conn)?.day_start_hour);
    let since = today - TimeDelta::days(WINDOW_DAYS - 1);
    let (reviews, correct): (u32, u32) = conn.query_row(
        "SELECT count(*), coalesce(sum(correct), 0) FROM review_logs
         WHERE counted = 1 AND study_date >= ?1",
        [since],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    Ok(Stats {
        total_cards: summary.total_cards,
        remaining_today: summary.remaining_today,
        reviews_last_7_days: reviews,
        accuracy_last_7_days: (reviews > 0).then(|| f64::from(correct) / f64::from(reviews)),
    })
}
