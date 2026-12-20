use chrono::Duration;
use eitan_core::{srs::Rating, stats};

use crate::support::{add, answer, setup, word};

#[test]
fn empty_database_has_no_accuracy() {
    let (conn, clock) = setup();
    let stats = stats::get(&conn, &clock).unwrap();
    assert_eq!(stats.total_cards, 0);
    assert_eq!(stats.remaining_today, 0);
    assert_eq!(stats.reviews_last_7_days, 0);
    assert_eq!(stats.accuracy_last_7_days, None);
}

#[test]
fn accuracy_covers_the_last_seven_study_days_and_first_answers_only() {
    let (mut conn, clock) = setup();
    let ids: Vec<i64> = ["a", "b", "c", "d"]
        .iter()
        .map(|english| add(&mut conn, &clock, &word(english, "訳")).id)
        .collect();
    // Eight days ago: outside the window.
    answer(&mut conn, &clock, ids[0], Rating::Again);
    clock.advance(Duration::days(1));
    // Seven days ago, counting today: inside.
    answer(&mut conn, &clock, ids[1], Rating::Good);
    clock.advance(Duration::days(6));
    answer(&mut conn, &clock, ids[2], Rating::Again);
    // A second answer on the same day is not counted.
    answer(&mut conn, &clock, ids[2], Rating::Good);
    answer(&mut conn, &clock, ids[3], Rating::Easy);

    let stats = stats::get(&conn, &clock).unwrap();
    assert_eq!(stats.total_cards, 4);
    assert_eq!(stats.reviews_last_7_days, 3);
    assert_eq!(stats.accuracy_last_7_days, Some(2.0 / 3.0));
}

#[test]
fn remaining_today_matches_the_queue() {
    let (mut conn, clock) = setup();
    add(&mut conn, &clock, &word("a", "あ"));
    add(&mut conn, &clock, &word("b", "い"));
    assert_eq!(stats::get(&conn, &clock).unwrap().remaining_today, 0);
    clock.advance(Duration::days(1));
    assert_eq!(stats::get(&conn, &clock).unwrap().remaining_today, 2);
}
