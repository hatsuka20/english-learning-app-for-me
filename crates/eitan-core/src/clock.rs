use chrono::{DateTime, FixedOffset, NaiveDate, SecondsFormat, TimeDelta, Utc};

pub trait Clock {
    /// The current time with the user's local offset.
    fn now(&self) -> DateTime<FixedOffset>;
}

/// The local date after subtracting the hour at which a study day starts.
pub fn study_date(now: DateTime<FixedOffset>, day_start_hour: u8) -> NaiveDate {
    (now.naive_local() - TimeDelta::hours(day_start_hour.into())).date()
}

/// The format of every timestamp in the database: RFC 3339 in UTC, so that text order is time order.
pub(crate) fn timestamp(now: DateTime<FixedOffset>) -> String {
    now.with_timezone(&Utc)
        .to_rfc3339_opts(SecondsFormat::Secs, true)
}
