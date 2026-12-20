use chrono::NaiveTime;
use eitan_core::{
    Error,
    settings::{self, QuietHours, QuizTypes, Settings},
};

use crate::support::setup;

#[test]
fn defaults_match_the_plan() {
    let (conn, _) = setup();
    let s = settings::load(&conn).unwrap();
    assert_eq!(s.desired_retention, 0.90);
    assert_eq!(s.max_interval_days, 365);
    assert_eq!(s.daily_limit, 50);
    assert_eq!(s.day_start_hour, 4);
    assert_eq!(s.choice_count, 4);
    assert_eq!(s.popup_interval_min, 30);
    assert_eq!(s.quiet_hours, None);
    assert_eq!(s.session_size, 5);
    assert!(s.pause_in_fullscreen);
    assert!(!s.autostart_configured);
    assert_eq!(
        s.quiz_types,
        QuizTypes {
            en_to_ja: true,
            ja_to_en: true,
            cloze: true
        }
    );
    assert_eq!(s.shortcut, "Ctrl+Alt+E");
    assert_eq!(s.debug_day_offset, 0);
}

#[test]
fn saved_settings_are_loaded_back() {
    let (mut conn, _) = setup();
    let changed = Settings {
        desired_retention: 0.85,
        daily_limit: 20,
        choice_count: 6,
        quiet_hours: Some(QuietHours {
            start: NaiveTime::from_hms_opt(23, 0, 0).unwrap(),
            end: NaiveTime::from_hms_opt(7, 0, 0).unwrap(),
        }),
        ..Settings::default()
    };
    settings::save(&mut conn, &changed).unwrap();
    assert_eq!(settings::load(&conn).unwrap(), changed);
}

#[test]
fn missing_keys_use_defaults_and_unknown_keys_are_ignored() {
    let (conn, _) = setup();
    conn.execute_batch(
        "INSERT INTO settings VALUES ('daily_limit', '7'), ('from_the_future', '\"x\"')",
    )
    .unwrap();
    assert_eq!(
        settings::load(&conn).unwrap(),
        Settings {
            daily_limit: 7,
            ..Settings::default()
        }
    );
}

#[test]
fn out_of_range_values_are_rejected_and_nothing_is_saved() {
    let (mut conn, _) = setup();
    let d = Settings::default;
    for bad in [
        Settings {
            desired_retention: 0.79,
            ..d()
        },
        Settings {
            desired_retention: 0.96,
            ..d()
        },
        Settings {
            desired_retention: f64::NAN,
            ..d()
        },
        Settings {
            max_interval_days: 29,
            ..d()
        },
        Settings {
            max_interval_days: 3651,
            ..d()
        },
        Settings {
            daily_limit: 0,
            ..d()
        },
        Settings {
            daily_limit: 501,
            ..d()
        },
        Settings {
            day_start_hour: 24,
            ..d()
        },
        Settings {
            choice_count: 5,
            ..d()
        },
        Settings {
            quiz_types: QuizTypes {
                en_to_ja: false,
                ja_to_en: false,
                cloze: false,
            },
            ..d()
        },
        Settings {
            shortcut: "Ctrl+Alt+".repeat(10),
            ..d()
        },
        Settings {
            session_size: 0,
            ..d()
        },
        Settings {
            session_size: 51,
            ..d()
        },
        Settings {
            popup_interval_min: 1441,
            ..d()
        },
        Settings {
            debug_day_offset: 3651,
            ..d()
        },
        Settings {
            popup_interval_min: 0,
            ..d()
        },
    ] {
        assert!(
            matches!(settings::save(&mut conn, &bad), Err(Error::Invalid(_))),
            "{bad:?}"
        );
    }
    assert_eq!(settings::load(&conn).unwrap(), d());
}
