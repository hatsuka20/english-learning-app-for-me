use std::path::PathBuf;

use eitan_core::{Error, card, db};

use crate::support::{TestClock, count, word};

fn version(conn: &eitan_core::Connection) -> i64 {
    conn.query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap()
}

#[test]
fn migrates_an_empty_database_and_creates_missing_directories() {
    let dir = tempfile::tempdir().unwrap();
    let conn = db::open(&dir.path().join("nested/eitan.db")).unwrap();
    assert_eq!(version(&conn), 1);
    for table in [
        "cards",
        "tags",
        "card_tags",
        "distractors",
        "srs_state",
        "review_logs",
        "settings",
    ] {
        assert_eq!(count(&conn, table), 0, "{table}");
    }
}

#[test]
fn reopening_keeps_schema_and_data() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("eitan.db");
    let clock = TestClock::at("2026-01-10T12:00:00+09:00");
    let mut conn = db::open(&path).unwrap();
    card::add(&mut conn, &clock, &word("ephemeral", "はかない")).unwrap();
    drop(conn);

    let conn = db::open(&path).unwrap();
    assert_eq!(version(&conn), 1);
    assert_eq!(count(&conn, "cards"), 1);
}

#[test]
fn refuses_a_database_from_a_newer_version() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("eitan.db");
    db::open(&path)
        .unwrap()
        .pragma_update(None, "user_version", 99)
        .unwrap();
    assert!(matches!(db::open(&path), Err(Error::NewerDatabase(99))));
}

#[test]
fn sets_the_connection_pragmas() {
    let dir = tempfile::tempdir().unwrap();
    let conn = db::open(&dir.path().join("eitan.db")).unwrap();
    let text: String = conn
        .query_row("PRAGMA journal_mode", [], |r| r.get(0))
        .unwrap();
    let timeout: i64 = conn
        .query_row("PRAGMA busy_timeout", [], |r| r.get(0))
        .unwrap();
    let foreign_keys: i64 = conn
        .query_row("PRAGMA foreign_keys", [], |r| r.get(0))
        .unwrap();
    assert_eq!((text.as_str(), timeout, foreign_keys), ("wal", 5000, 1));
}

#[test]
fn two_connections_can_open_and_write_at_the_same_time() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("eitan.db");
    let barrier = std::sync::Barrier::new(2);
    std::thread::scope(|scope| {
        for writer in ["app", "mcp"] {
            let (path, barrier) = (&path, &barrier);
            scope.spawn(move || {
                let clock = TestClock::at("2026-01-10T12:00:00+09:00");
                barrier.wait();
                let mut conn = db::open(path).unwrap();
                for i in 0..50 {
                    card::add(&mut conn, &clock, &word(&format!("{writer} {i}"), "訳")).unwrap();
                }
            });
        }
    });
    assert_eq!(count(&db::open(&path).unwrap(), "cards"), 100);
}

#[test]
fn path_priority_is_argument_then_environment_then_home() {
    let path = |s: &str| Some(PathBuf::from(s));
    let resolve = db::resolve_db_path;
    assert_eq!(
        resolve(path("/arg"), path("/env"), path("/home")),
        path("/arg")
    );
    assert_eq!(resolve(None, path("/env"), path("/home")), path("/env"));
    assert_eq!(
        resolve(None, None, path("/home")),
        Some(PathBuf::from("/home").join(".eitan").join("eitan.db"))
    );
    assert_eq!(resolve(None, None, None), None);
}
