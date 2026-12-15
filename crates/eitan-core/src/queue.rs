use chrono::{DateTime, NaiveDate, TimeDelta, Utc};
use rand::{Rng, seq::IndexedRandom};
use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;

use crate::{
    Error, Result,
    clock::{self, Clock},
    db,
    quiz::QuizType,
    settings::{self, Settings},
    srs::{self, Rating, SrsState},
};

/// How long a wrongly answered card waits before it is asked again on the same day.
const RETRY_DELAY: TimeDelta = TimeDelta::minutes(10);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct DueSummary {
    pub remaining_today: u32,
    pub total_cards: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ReviewOutcome {
    /// Whether this answer updated the schedule. Only the first answer of a study day does.
    pub counted: bool,
    pub due_date: NaiveDate,
    pub interval_days: Option<u32>,
}

/// Picks the card to ask now, or `None` if nothing can be asked at the moment.
///
/// Cards waiting for a retry come first, so that they return close to [`RETRY_DELAY`]. Then come
/// due cards, oldest due date first and in random order within a date.
pub fn next_card<R: Rng + ?Sized>(
    conn: &Connection,
    clock: &dyn Clock,
    rng: &mut R,
) -> Result<Option<i64>> {
    let settings = settings::load(conn)?;
    let now = clock.now();
    let today = clock::study_date(now, settings.day_start_hour);

    let retry = retries(conn, today)?
        .into_iter()
        .find(|(_, answered_at)| *answered_at + RETRY_DELAY <= now);
    if let Some((card_id, _)) = retry {
        return Ok(Some(card_id));
    }
    if remaining_limit(conn, today, &settings)? == 0 {
        return Ok(None);
    }
    let mut stmt = conn.prepare_cached(
        "SELECT s.card_id FROM srs_state s JOIN cards c ON c.id = s.card_id
         WHERE c.suspended = 0 AND s.due_date = (
             SELECT min(s.due_date) FROM srs_state s JOIN cards c ON c.id = s.card_id
             WHERE c.suspended = 0 AND s.due_date <= ?1)
         ORDER BY s.card_id",
    )?;
    let oldest = stmt
        .query_map([today], |row| row.get(0))?
        .collect::<rusqlite::Result<Vec<i64>>>()?;
    Ok(oldest.choose(rng).copied())
}

pub fn due_summary(conn: &Connection, clock: &dyn Clock) -> Result<DueSummary> {
    let settings = settings::load(conn)?;
    let today = clock::study_date(clock.now(), settings.day_start_hour);
    let due: u32 = conn.query_row(
        "SELECT count(*) FROM srs_state s JOIN cards c ON c.id = s.card_id
         WHERE c.suspended = 0 AND s.due_date <= ?1",
        [today],
        |row| row.get(0),
    )?;
    let retries = retries(conn, today)?.len() as u32;
    Ok(DueSummary {
        remaining_today: due.min(remaining_limit(conn, today, &settings)?) + retries,
        total_cards: conn.query_row("SELECT count(*) FROM cards", [], |row| row.get(0))?,
    })
}

/// Records an answer. The first answer of a study day also reschedules the card; later answers
/// that day are only logged.
pub fn submit_review(
    conn: &mut Connection,
    clock: &dyn Clock,
    card_id: i64,
    quiz_type: QuizType,
    rating: Rating,
    elapsed_ms: Option<u32>,
) -> Result<ReviewOutcome> {
    let now = clock.now();
    let tx = db::write_tx(conn)?;
    let settings = settings::load(&tx)?;
    let today = clock::study_date(now, settings.day_start_hour);
    let (prev, last_review, mut due_date) = load_state(&tx, card_id)?;

    let already_counted: bool = tx.query_row(
        "SELECT EXISTS (SELECT 1 FROM review_logs
                        WHERE card_id = ?1 AND study_date = ?2 AND counted = 1)",
        (card_id, today),
        |row| row.get(0),
    )?;
    let correct = rating != Rating::Again;
    let mut interval_days = None;
    if !already_counted {
        let elapsed_days = last_review.map_or(0, |last| (today - last).num_days().max(0) as u32);
        let update = srs::schedule(prev, rating, elapsed_days, &settings.scheduler())?;
        due_date = today + TimeDelta::days(update.interval_days.into());
        interval_days = Some(update.interval_days);
        // Failing the very first answer is not forgetting.
        let lapsed = prev.is_some() && !correct;
        tx.execute(
            "UPDATE srs_state
             SET stability = ?2, difficulty = ?3, stability_fast = ?4, due_date = ?5,
                 last_review_date = ?6, reps = reps + 1, lapses = lapses + ?7
             WHERE card_id = ?1",
            (
                card_id,
                update.state.stability,
                update.state.difficulty,
                update.state.stability_fast,
                due_date,
                today,
                lapsed,
            ),
        )?;
    }
    tx.execute(
        "INSERT INTO review_logs (card_id, reviewed_at, study_date, quiz_type, rating, correct,
                                  counted, elapsed_ms, interval_days)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        (
            card_id,
            clock::timestamp(now),
            today,
            quiz_type,
            rating as i64,
            correct,
            !already_counted,
            elapsed_ms,
            interval_days,
        ),
    )?;
    tx.commit()?;
    Ok(ReviewOutcome {
        counted: !already_counted,
        due_date,
        interval_days,
    })
}

/// Cards whose latest answer today was wrong, with the time of that answer, oldest first.
fn retries(conn: &Connection, today: NaiveDate) -> Result<Vec<(i64, DateTime<Utc>)>> {
    let mut stmt = conn.prepare_cached(
        "SELECT l.card_id, l.reviewed_at FROM review_logs l JOIN cards c ON c.id = l.card_id
         WHERE l.study_date = ?1 AND l.correct = 0 AND c.suspended = 0
           AND l.id = (SELECT max(id) FROM review_logs WHERE card_id = l.card_id)
         ORDER BY l.id",
    )?;
    let rows = stmt.query_map([today], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// How many more cards may be started today. Retries do not count towards the limit.
fn remaining_limit(conn: &Connection, today: NaiveDate, settings: &Settings) -> Result<u32> {
    let answered: u32 = conn.query_row(
        "SELECT count(*) FROM review_logs WHERE study_date = ?1 AND counted = 1",
        [today],
        |row| row.get(0),
    )?;
    Ok(settings.daily_limit.saturating_sub(answered))
}

/// The memory state (`None` if never answered), the last counted review and the due date.
fn load_state(
    conn: &Connection,
    card_id: i64,
) -> Result<(Option<SrsState>, Option<NaiveDate>, NaiveDate)> {
    conn.query_row(
        "SELECT stability, difficulty, stability_fast, last_review_date, due_date
         FROM srs_state WHERE card_id = ?1",
        [card_id],
        |row| {
            let state = match (row.get(0)?, row.get(1)?, row.get(2)?) {
                (Some(stability), Some(difficulty), Some(stability_fast)) => Some(SrsState {
                    stability,
                    difficulty,
                    stability_fast,
                }),
                _ => None,
            };
            Ok((state, row.get(3)?, row.get(4)?))
        },
    )
    .optional()?
    .ok_or(Error::CardNotFound(card_id))
}
