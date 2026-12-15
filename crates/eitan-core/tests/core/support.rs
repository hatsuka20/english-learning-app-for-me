use std::cell::Cell;

use chrono::{DateTime, Duration, FixedOffset};
use eitan_core::{
    Connection,
    card::{self, AddOutcome, Card, CardKind, NewCard},
    clock::Clock,
    db,
    queue::{self, ReviewOutcome},
    quiz::QuizType,
    srs::Rating,
};
use rand_chacha::{ChaCha8Rng, rand_core::SeedableRng};

pub struct TestClock(Cell<DateTime<FixedOffset>>);

impl Clock for TestClock {
    fn now(&self) -> DateTime<FixedOffset> {
        self.0.get()
    }
}

impl TestClock {
    pub fn at(time: &str) -> Self {
        Self(Cell::new(DateTime::parse_from_rfc3339(time).unwrap()))
    }

    pub fn advance(&self, by: Duration) {
        self.0.set(self.0.get() + by);
    }
}

/// An empty database at noon (JST) on 2026-01-10.
pub fn setup() -> (Connection, TestClock) {
    (
        db::open_in_memory().unwrap(),
        TestClock::at("2026-01-10T12:00:00+09:00"),
    )
}

pub fn rng(seed: u64) -> ChaCha8Rng {
    ChaCha8Rng::seed_from_u64(seed)
}

pub fn word(english: &str, japanese: &str) -> NewCard {
    NewCard {
        kind: CardKind::Word,
        english: english.into(),
        japanese: japanese.into(),
        ..NewCard::default()
    }
}

pub fn add(conn: &mut Connection, clock: &TestClock, new: &NewCard) -> Card {
    match card::add(conn, clock, new).unwrap() {
        AddOutcome::Added(card) => card,
        AddOutcome::Duplicate(card) => panic!("unexpected duplicate: {card:?}"),
    }
}

pub fn answer(
    conn: &mut Connection,
    clock: &TestClock,
    card_id: i64,
    rating: Rating,
) -> ReviewOutcome {
    queue::submit_review(conn, clock, card_id, QuizType::EnToJa, rating, Some(1500)).unwrap()
}

pub fn count(conn: &Connection, table: &str) -> i64 {
    conn.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
        .unwrap()
}
