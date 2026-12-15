use chrono::{DateTime, Duration, FixedOffset, NaiveTime};
use eitan_core::{
    popup::{PopupContext, should_show},
    settings::{QuietHours, Settings},
};

fn at(time: &str) -> DateTime<FixedOffset> {
    DateTime::parse_from_rfc3339(&format!("2026-01-10T{time}:00+09:00")).unwrap()
}

/// Every condition is met.
fn ok() -> PopupContext {
    PopupContext {
        now: at("12:00"),
        card_available: true,
        last_closed_at: None,
        snoozed_until: None,
        accepts_notifications: true,
        quiz_open: false,
    }
}

fn show(ctx: PopupContext) -> bool {
    should_show(&ctx, &Settings::default())
}

#[test]
fn shows_when_every_condition_is_met() {
    assert!(show(ok()));
}

#[test]
fn needs_an_available_card() {
    assert!(!show(PopupContext {
        card_available: false,
        ..ok()
    }));
}

#[test]
fn waits_for_the_interval_after_the_last_popup() {
    let closed = |minutes| PopupContext {
        last_closed_at: Some(ok().now - Duration::minutes(minutes)),
        ..ok()
    };
    assert!(!show(closed(29)));
    assert!(show(closed(30)));
}

#[test]
fn stays_hidden_while_snoozed() {
    let snoozed = |time| PopupContext {
        snoozed_until: Some(at(time)),
        ..ok()
    };
    assert!(!show(snoozed("12:01")));
    assert!(show(snoozed("12:00")));
}

#[test]
fn stays_hidden_during_quiet_hours() {
    let show_at = |time, start, end| {
        let hour = |h| NaiveTime::from_hms_opt(h, 0, 0).unwrap();
        let settings = Settings {
            quiet_hours: Some(QuietHours {
                start: hour(start),
                end: hour(end),
            }),
            ..Settings::default()
        };
        should_show(
            &PopupContext {
                now: at(time),
                ..ok()
            },
            &settings,
        )
    };
    // Across midnight.
    assert!(show_at("22:59", 23, 7));
    assert!(!show_at("23:00", 23, 7));
    assert!(!show_at("06:59", 23, 7));
    assert!(show_at("07:00", 23, 7));
    // Within one day.
    assert!(!show_at("13:00", 13, 15));
    assert!(show_at("15:00", 13, 15));
    assert!(show_at("12:59", 13, 15));
}

#[test]
fn stays_hidden_during_fullscreen_or_presentation() {
    assert!(!show(PopupContext {
        accepts_notifications: false,
        ..ok()
    }));
}

#[test]
fn stays_hidden_while_a_quiz_is_open() {
    assert!(!show(PopupContext {
        quiz_open: true,
        ..ok()
    }));
}
