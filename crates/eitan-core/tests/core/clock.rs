use chrono::NaiveDate;
use eitan_core::clock::{Clock, study_date};

use crate::support::TestClock;

fn study_date_at(time: &str, day_start_hour: u8) -> NaiveDate {
    study_date(TestClock::at(time).now(), day_start_hour)
}

#[test]
fn just_before_the_boundary_belongs_to_the_previous_day() {
    assert_eq!(
        study_date_at("2026-01-10T03:59:59+09:00", 4),
        NaiveDate::from_ymd_opt(2026, 1, 9).unwrap()
    );
}

#[test]
fn the_boundary_starts_the_new_day() {
    assert_eq!(
        study_date_at("2026-01-10T04:00:00+09:00", 4),
        NaiveDate::from_ymd_opt(2026, 1, 10).unwrap()
    );
}

#[test]
fn midnight_boundary_follows_the_calendar() {
    assert_eq!(
        study_date_at("2026-01-10T00:00:00+09:00", 0),
        NaiveDate::from_ymd_opt(2026, 1, 10).unwrap()
    );
}
