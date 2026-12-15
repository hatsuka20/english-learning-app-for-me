use chrono::{Duration, NaiveDate};
use eitan_core::{
    Connection, Error,
    card::{self, CardUpdate},
    queue::{self, DueSummary},
    quiz::QuizType,
    settings::{self, Settings},
    srs::Rating,
};

use crate::support::{TestClock, add, answer, count, rng, setup, word};

fn next(conn: &Connection, clock: &TestClock) -> Option<i64> {
    queue::next_card(conn, clock, &mut rng(1)).unwrap()
}

fn remaining(conn: &Connection, clock: &TestClock) -> u32 {
    queue::due_summary(conn, clock).unwrap().remaining_today
}

fn add_words(conn: &mut Connection, clock: &TestClock, n: usize) -> Vec<i64> {
    (0..n)
        .map(|i| add(conn, clock, &word(&format!("word {i}"), &format!("訳 {i}"))).id)
        .collect()
}

fn srs_row(conn: &Connection, id: i64) -> (f64, f64, f64, String, String, i64, i64) {
    conn.query_row(
        "SELECT stability, difficulty, stability_fast, due_date, last_review_date, reps, lapses
         FROM srs_state WHERE card_id = ?1",
        [id],
        |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
            ))
        },
    )
    .unwrap()
}

#[test]
fn a_card_appears_on_its_due_date() {
    let (mut conn, clock) = setup();
    let id = add_words(&mut conn, &clock, 1)[0];
    assert_eq!((next(&conn, &clock), remaining(&conn, &clock)), (None, 0));
    clock.advance(Duration::days(1));
    assert_eq!(
        (next(&conn, &clock), remaining(&conn, &clock)),
        (Some(id), 1)
    );
}

#[test]
fn suspended_cards_are_excluded_even_while_waiting_for_a_retry() {
    let (mut conn, clock) = setup();
    let id = add_words(&mut conn, &clock, 1)[0];
    clock.advance(Duration::days(1));
    let suspend = |conn: &mut Connection, on| {
        let update = CardUpdate {
            suspended: Some(on),
            ..CardUpdate::default()
        };
        card::update(conn, &clock, id, &update).unwrap();
    };
    suspend(&mut conn, true);
    assert_eq!((next(&conn, &clock), remaining(&conn, &clock)), (None, 0));

    suspend(&mut conn, false);
    answer(&mut conn, &clock, id, Rating::Again);
    suspend(&mut conn, true);
    clock.advance(Duration::minutes(10));
    assert_eq!((next(&conn, &clock), remaining(&conn, &clock)), (None, 0));
}

#[test]
fn older_due_dates_come_first() {
    let (mut conn, clock) = setup();
    let old = add(&mut conn, &clock, &word("old", "古い")).id;
    clock.advance(Duration::days(1));
    add(&mut conn, &clock, &word("new 1", "新しい 1"));
    add(&mut conn, &clock, &word("new 2", "新しい 2"));
    clock.advance(Duration::days(5));
    for seed in 0..20 {
        assert_eq!(
            queue::next_card(&conn, &clock, &mut rng(seed)).unwrap(),
            Some(old)
        );
    }
}

#[test]
fn cards_due_on_the_same_day_are_picked_at_random() {
    let (mut conn, clock) = setup();
    let ids = add_words(&mut conn, &clock, 3);
    clock.advance(Duration::days(1));
    let mut seen: Vec<_> = (0..50)
        .filter_map(|seed| queue::next_card(&conn, &clock, &mut rng(seed)).unwrap())
        .collect();
    seen.sort_unstable();
    seen.dedup();
    assert_eq!(seen, ids);
}

#[test]
fn daily_limit_caps_new_cards_and_the_rest_moves_to_the_next_day() {
    let (mut conn, clock) = setup();
    settings::save(
        &mut conn,
        &Settings {
            daily_limit: 2,
            ..Settings::default()
        },
    )
    .unwrap();
    add_words(&mut conn, &clock, 5);
    clock.advance(Duration::days(1));
    assert_eq!(remaining(&conn, &clock), 2);
    for left in [1, 0] {
        let id = next(&conn, &clock).unwrap();
        answer(&mut conn, &clock, id, Rating::Easy);
        assert_eq!(remaining(&conn, &clock), left);
    }
    assert_eq!(next(&conn, &clock), None);
    clock.advance(Duration::days(1));
    assert_eq!(remaining(&conn, &clock), 2);
}

#[test]
fn a_wrong_answer_comes_back_after_ten_minutes_even_at_the_daily_limit() {
    let (mut conn, clock) = setup();
    settings::save(
        &mut conn,
        &Settings {
            daily_limit: 1,
            ..Settings::default()
        },
    )
    .unwrap();
    let id = add_words(&mut conn, &clock, 1)[0];
    clock.advance(Duration::days(1));
    answer(&mut conn, &clock, id, Rating::Again);
    assert_eq!(remaining(&conn, &clock), 1);
    clock.advance(Duration::seconds(599));
    assert_eq!(next(&conn, &clock), None);
    clock.advance(Duration::seconds(1));
    assert_eq!(next(&conn, &clock), Some(id));
}

#[test]
fn retries_do_not_use_up_the_daily_limit() {
    let (mut conn, clock) = setup();
    settings::save(
        &mut conn,
        &Settings {
            daily_limit: 2,
            ..Settings::default()
        },
    )
    .unwrap();
    let ids = add_words(&mut conn, &clock, 2);
    clock.advance(Duration::days(1));
    answer(&mut conn, &clock, ids[0], Rating::Again);
    answer(&mut conn, &clock, ids[0], Rating::Good);
    assert_eq!(
        (next(&conn, &clock), remaining(&conn, &clock)),
        (Some(ids[1]), 1)
    );
}

#[test]
fn retries_are_logged_without_changing_the_schedule() {
    let (mut conn, clock) = setup();
    let id = add_words(&mut conn, &clock, 1)[0];
    clock.advance(Duration::days(1));
    assert!(answer(&mut conn, &clock, id, Rating::Again).counted);
    let scheduled = srs_row(&conn, id);

    // Wrong again: waits another ten minutes.
    clock.advance(Duration::minutes(10));
    assert!(!answer(&mut conn, &clock, id, Rating::Again).counted);
    assert_eq!(next(&conn, &clock), None);

    // Correct: leaves today's queue.
    clock.advance(Duration::minutes(10));
    assert_eq!(next(&conn, &clock), Some(id));
    let outcome = answer(&mut conn, &clock, id, Rating::Good);
    assert!(!outcome.counted);
    assert_eq!(outcome.due_date.to_string(), scheduled.3);
    clock.advance(Duration::minutes(10));
    assert_eq!((next(&conn, &clock), remaining(&conn, &clock)), (None, 0));

    assert_eq!(srs_row(&conn, id), scheduled);
    let counted: i64 = conn
        .query_row("SELECT sum(counted) FROM review_logs", [], |r| r.get(0))
        .unwrap();
    assert_eq!((count(&conn, "review_logs"), counted), (3, 1));
}

#[test]
fn an_unfinished_retry_does_not_carry_over_to_the_next_day() {
    let (mut conn, clock) = setup();
    let id = add_words(&mut conn, &clock, 1)[0];
    clock.advance(Duration::days(1));
    let outcome = answer(&mut conn, &clock, id, Rating::Again);
    clock.advance(Duration::days(1));
    let today = NaiveDate::from_ymd_opt(2026, 1, 12).unwrap();
    assert_eq!(next(&conn, &clock).is_some(), outcome.due_date <= today);
    assert_eq!(
        remaining(&conn, &clock),
        u32::from(outcome.due_date <= today)
    );
}

#[test]
fn a_counted_answer_updates_state_and_log() {
    let (mut conn, clock) = setup();
    let id = add_words(&mut conn, &clock, 1)[0];
    clock.advance(Duration::days(1));
    let outcome = answer(&mut conn, &clock, id, Rating::Good);
    let today = NaiveDate::from_ymd_opt(2026, 1, 11).unwrap();
    let interval = outcome.interval_days.unwrap();
    assert!(interval >= 1);
    assert_eq!(outcome.due_date, today + Duration::days(interval.into()));

    let row = srs_row(&conn, id);
    assert!(row.0 > 0.0 && row.1 > 0.0 && row.2 > 0.0);
    assert_eq!(row.3, outcome.due_date.to_string());
    assert_eq!((row.4.as_str(), row.5, row.6), ("2026-01-11", 1, 0));

    let log: (String, String, String, i64, i64, i64, i64, i64) = conn
        .query_row(
            "SELECT reviewed_at, study_date, quiz_type, rating, correct, counted, elapsed_ms,
                    interval_days FROM review_logs",
            [],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                ))
            },
        )
        .unwrap();
    assert_eq!(
        log,
        (
            "2026-01-11T03:00:00Z".into(),
            "2026-01-11".into(),
            "en_to_ja".into(),
            3,
            1,
            1,
            1500,
            interval.into()
        )
    );
}

#[test]
fn forgetting_a_learned_card_counts_as_a_lapse_and_shortens_the_interval() {
    let (mut conn, clock) = setup();
    let id = add_words(&mut conn, &clock, 1)[0];
    clock.advance(Duration::days(1));
    let mut intervals = vec![];
    for _ in 0..4 {
        let days = answer(&mut conn, &clock, id, Rating::Good)
            .interval_days
            .unwrap();
        clock.advance(Duration::days(days.into()));
        intervals.push(days);
    }
    assert!(intervals.is_sorted_by(|a, b| a < b), "{intervals:?}");
    let after = answer(&mut conn, &clock, id, Rating::Again)
        .interval_days
        .unwrap();
    assert!(after < intervals[3]);
    let row = srs_row(&conn, id);
    assert_eq!((row.5, row.6), (5, 1));
}

#[test]
fn overdue_days_are_passed_to_the_scheduler() {
    let interval_after = |late: i64| {
        let (mut conn, clock) = setup();
        let id = add_words(&mut conn, &clock, 1)[0];
        clock.advance(Duration::days(1));
        let days = answer(&mut conn, &clock, id, Rating::Good)
            .interval_days
            .unwrap();
        clock.advance(Duration::days(i64::from(days) + late));
        answer(&mut conn, &clock, id, Rating::Good)
            .interval_days
            .unwrap()
    };
    assert!(interval_after(30) > interval_after(0));
}

#[test]
fn summary_counts_all_cards() {
    let (mut conn, clock) = setup();
    add_words(&mut conn, &clock, 3);
    assert_eq!(
        queue::due_summary(&conn, &clock).unwrap(),
        DueSummary {
            remaining_today: 0,
            total_cards: 3
        }
    );
}

#[test]
fn answering_a_missing_card_is_an_error() {
    let (mut conn, clock) = setup();
    let result = queue::submit_review(
        &mut conn,
        &clock,
        9,
        QuizType::SelfReport,
        Rating::Good,
        None,
    );
    assert!(matches!(result, Err(Error::CardNotFound(9))));
    assert_eq!(count(&conn, "review_logs"), 0);
}
