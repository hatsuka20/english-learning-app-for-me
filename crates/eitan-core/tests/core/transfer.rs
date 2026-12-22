use chrono::Duration;
use eitan_core::{
    Error,
    card::{self, CardFilter, CardKind, NewCard},
    db,
    srs::Rating,
    tag, transfer,
};
use serde_json::Value;

use crate::support::{add, answer, count, setup, word};

/// Every scheduling and history column, keyed by the English text instead of the card id.
fn state(conn: &eitan_core::Connection) -> Vec<String> {
    let mut stmt = conn
        .prepare(
            "SELECT c.english, s.stability, s.difficulty, s.stability_fast, s.due_date,
                    s.last_review_date, s.reps, s.lapses, l.reviewed_at, l.study_date,
                    l.quiz_type, l.rating, l.correct, l.counted, l.elapsed_ms, l.interval_days
             FROM cards c JOIN srs_state s ON s.card_id = c.id
             LEFT JOIN review_logs l ON l.card_id = c.id
             ORDER BY c.english, l.reviewed_at, l.id",
        )
        .unwrap();
    stmt.query_map([], |row| {
        Ok((0..16)
            .map(|i| format!("{:?}", row.get::<_, rusqlite::types::Value>(i).unwrap()))
            .collect::<Vec<_>>()
            .join("|"))
    })
    .unwrap()
    .map(Result::unwrap)
    .collect()
}

/// The export without the time it was made, which is the only part that may differ.
fn content(json: &str) -> Value {
    let mut value: Value = serde_json::from_str(json).unwrap();
    value.as_object_mut().unwrap().remove("exported_at");
    value
}

fn sample(conn: &mut eitan_core::Connection, clock: &crate::support::TestClock) {
    let ephemeral = add(
        conn,
        clock,
        &NewCard {
            context: Some("Fame is ephemeral.".into()),
            note: Some("lasting の対義語".into()),
            tags: vec!["Elden Ring".into(), "形容詞".into()],
            distractors_ja: vec!["永遠の".into(), "巨大な".into()],
            distractors_en: vec!["eternal".into()],
            ..word("ephemeral", "はかない")
        },
    );
    let sentence = add(
        conn,
        clock,
        &NewCard {
            kind: CardKind::Sentence,
            cloze_target: Some("dwell".into()),
            tags: vec!["ハリー・ポッター 1巻".into()],
            ..word(
                "It does not do to dwell on dreams.",
                "夢にふけってはいけない。",
            )
        },
    );
    let suspended = add(conn, clock, &word("tarnished", "色あせた"));
    card::update(
        conn,
        clock,
        suspended.id,
        &card::CardUpdate {
            suspended: Some(true),
            ..Default::default()
        },
    )
    .unwrap();
    clock.advance(Duration::days(1));
    answer(conn, clock, ephemeral.id, Rating::Again);
    answer(conn, clock, ephemeral.id, Rating::Good);
    answer(conn, clock, sentence.id, Rating::Easy);
    clock.advance(Duration::days(3));
    answer(conn, clock, sentence.id, Rating::Good);
}

#[test]
fn importing_an_export_into_an_empty_database_restores_everything() {
    let (mut conn, clock) = setup();
    sample(&mut conn, &clock);
    let exported = transfer::export(&conn, &clock).unwrap();

    let mut restored = db::open_in_memory().unwrap();
    let summary = transfer::import(&mut restored, &exported).unwrap();
    assert_eq!((summary.added, summary.skipped), (3, 0));

    assert_eq!(
        content(&transfer::export(&restored, &clock).unwrap()),
        content(&exported)
    );
    assert_eq!(state(&restored), state(&conn));
    // The history really is there to compare: answered on the 11th, due again later.
    assert!(
        state(&conn)
            .iter()
            .any(|row| row.split('|').nth(5) == Some("Text(\"2026-01-11\")"))
    );
    for table in [
        "cards",
        "tags",
        "card_tags",
        "distractors",
        "srs_state",
        "review_logs",
    ] {
        assert_eq!(count(&restored, table), count(&conn, table), "{table}");
    }
    // Cards keep everything the screens show, apart from their ids.
    let strip = |cards: Vec<card::Card>| {
        cards
            .into_iter()
            .map(|card| card::Card { id: 0, ..card })
            .collect::<Vec<_>>()
    };
    let all = CardFilter::default();
    assert_eq!(
        format!("{:?}", strip(card::list(&restored, &all).unwrap())),
        format!("{:?}", strip(card::list(&conn, &all).unwrap()))
    );
}

#[test]
fn tags_without_cards_are_kept() {
    let (mut conn, clock) = setup();
    let card = add(
        &mut conn,
        &clock,
        &NewCard {
            tags: vec!["Unused".into()],
            ..word("a", "あ")
        },
    );
    card::delete(&mut conn, card.id).unwrap();
    let exported = transfer::export(&conn, &clock).unwrap();

    let mut restored = db::open_in_memory().unwrap();
    transfer::import(&mut restored, &exported).unwrap();
    let names: Vec<String> = tag::list(&restored)
        .unwrap()
        .into_iter()
        .map(|t| t.name)
        .collect();
    assert_eq!(names, ["Unused"]);
}

#[test]
fn import_skips_cards_that_already_exist_and_merges_tags() {
    let (mut conn, clock) = setup();
    sample(&mut conn, &clock);
    let exported = transfer::export(&conn, &clock).unwrap();

    let (mut other, clock) = setup();
    let kept = add(
        &mut other,
        &clock,
        &NewCard {
            tags: vec!["elden ring".into()],
            ..word("  Ephemeral ", "儚い")
        },
    );
    let summary = transfer::import(&mut other, &exported).unwrap();
    assert_eq!((summary.added, summary.skipped), (2, 1));
    // The existing card is left as it was.
    assert_eq!(card::get(&other, kept.id).unwrap().japanese, "儚い");
    assert_eq!(count(&other, "review_logs"), 2);
    // Tag names compare without case, so no second "Elden Ring" appears.
    assert_eq!(count(&other, "tags"), 3);
}

#[test]
fn a_broken_or_foreign_file_changes_nothing() {
    let (mut conn, clock) = setup();
    sample(&mut conn, &clock);
    let exported = transfer::export(&conn, &clock).unwrap();
    let before = content(&exported);

    let mut newer: Value = serde_json::from_str(&exported).unwrap();
    newer["version"] = 99.into();
    // An unknown value anywhere rejects the whole file.
    let mut half: Value = serde_json::from_str(&exported).unwrap();
    half["cards"][1]["kind"] = "poem".into();
    let mut empty_english: Value = serde_json::from_str(&exported).unwrap();
    empty_english["cards"][2]["english"] = " ".into();
    // Found while writing the first card, after the tags were written.
    let mut bad_rating: Value = serde_json::from_str(&exported).unwrap();
    bad_rating["cards"][0]["reviews"][0]["rating"] = 2.into();

    let mut target = db::open_in_memory().unwrap();
    for bad in [
        "not json".to_string(),
        r#"{"format": "anki", "version": 1, "cards": [], "tags": []}"#.to_string(),
        newer.to_string(),
        half.to_string(),
        empty_english.to_string(),
        bad_rating.to_string(),
    ] {
        let error = transfer::import(&mut target, &bad).unwrap_err();
        assert!(matches!(error, Error::Invalid(_)), "{bad:.40}: {error:?}");
        assert_eq!(count(&target, "cards"), 0);
        assert_eq!(count(&target, "tags"), 0);
    }
    // The source is untouched as well.
    assert_eq!(content(&transfer::export(&conn, &clock).unwrap()), before);
}
