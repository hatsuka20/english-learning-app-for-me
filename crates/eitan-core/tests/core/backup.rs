use std::{fs, path::Path};

use chrono::Duration;
use eitan_core::{backup, card, db};

use crate::support::{add, setup, word};

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn makes_one_readable_copy_per_day() {
    let dir = tempfile::tempdir().unwrap();
    let (mut conn, clock) = setup();
    add(&mut conn, &clock, &word("ephemeral", "はかない"));

    let made = backup::daily(&conn, dir.path(), &clock).unwrap().unwrap();
    assert_eq!(made, dir.path().join("eitan-2026-01-10.db"));
    let copy = db::open(&made).unwrap();
    assert_eq!(
        card::list(&copy, &Default::default()).unwrap()[0].english,
        "ephemeral"
    );
    // Closing it removes the WAL files that opening it added.
    drop(copy);

    // Later the same day: nothing new, and the first copy stays.
    add(&mut conn, &clock, &word("tarnished", "色あせた"));
    clock.advance(Duration::hours(11));
    assert_eq!(backup::daily(&conn, dir.path(), &clock).unwrap(), None);
    assert_eq!(names(dir.path()), ["eitan-2026-01-10.db"]);
}

#[test]
fn the_day_follows_the_local_calendar() {
    let dir = tempfile::tempdir().unwrap();
    let (conn, clock) = setup();
    // 00:30 JST on the 11th is still the 10th in UTC.
    clock.advance(Duration::minutes(12 * 60 + 30));
    backup::daily(&conn, dir.path(), &clock).unwrap();
    assert_eq!(names(dir.path()), ["eitan-2026-01-11.db"]);
}

#[test]
fn keeps_the_seven_newest_and_leaves_other_files_alone() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("notes.txt"), "mine").unwrap();
    fs::write(dir.path().join("eitan-export.json"), "{}").unwrap();
    let (conn, clock) = setup();
    for _ in 0..9 {
        backup::daily(&conn, dir.path(), &clock).unwrap().unwrap();
        clock.advance(Duration::days(1));
    }
    let mut expected: Vec<String> = (12..=18)
        .map(|day| format!("eitan-2026-01-{day}.db"))
        .collect();
    expected.extend(["eitan-export.json".into(), "notes.txt".into()]);
    expected.sort();
    assert_eq!(names(dir.path()), expected);
}

#[test]
fn creates_the_directory() {
    let dir = tempfile::tempdir().unwrap();
    let nested = dir.path().join("a").join("backup");
    let (conn, clock) = setup();
    backup::daily(&conn, &nested, &clock).unwrap();
    assert_eq!(names(&nested), ["eitan-2026-01-10.db"]);
}
