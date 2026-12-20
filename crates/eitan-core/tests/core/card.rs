use chrono::NaiveDate;
use eitan_core::{
    Error,
    card::{self, AddOutcome, CardFilter, CardKind, CardUpdate, NewCard},
    srs::Rating,
    tag,
};

use crate::support::{TestClock, add, answer, count, setup, word};

fn full_card() -> NewCard {
    NewCard {
        context: Some("Fame is ephemeral.".into()),
        cloze_target: Some("ephemeral".into()),
        note: Some("形容詞".into()),
        tags: vec!["Elden Ring".into(), "本".into()],
        distractors_ja: vec!["永遠の".into(), "巨大な".into()],
        distractors_en: vec!["eternal".into()],
        ..word("ephemeral", "はかない")
    }
}

fn english(cards: &[card::Card]) -> Vec<&str> {
    cards.iter().map(|c| c.english.as_str()).collect()
}

#[test]
fn added_card_is_read_back_in_full() {
    let (mut conn, clock) = setup();
    let added = add(&mut conn, &clock, &full_card());
    let read = card::get(&conn, added.id).unwrap();
    assert_eq!(read, added);
    assert_eq!(read.kind, CardKind::Word);
    assert_eq!(read.japanese, "はかない");
    assert_eq!(read.context.as_deref(), Some("Fame is ephemeral."));
    assert_eq!(read.tags, ["Elden Ring", "本"]);
    assert_eq!(read.distractors_ja, ["永遠の", "巨大な"]);
    assert_eq!(read.distractors_en, ["eternal"]);
    assert_eq!(read.created_at, "2026-01-10T03:00:00Z");
}

#[test]
fn first_due_date_is_the_day_after_the_study_date() {
    let (mut conn, _) = setup();
    // 03:00 still belongs to the 9th.
    let clock = TestClock::at("2026-01-10T03:00:00+09:00");
    let added = add(&mut conn, &clock, &word("a", "あ"));
    assert_eq!(
        added.due_date,
        NaiveDate::from_ymd_opt(2026, 1, 10).unwrap()
    );
}

#[test]
fn duplicate_is_detected_ignoring_case_and_whitespace() {
    let (mut conn, clock) = setup();
    let first = add(&mut conn, &clock, &word("Give  up", "諦める"));
    let outcome = card::add(&mut conn, &clock, &word("  give up ", "別の訳")).unwrap();
    assert_eq!(outcome, AddOutcome::Duplicate(first));
    assert_eq!(count(&conn, "cards"), 1);
    assert_eq!(count(&conn, "srs_state"), 1);
}

#[test]
fn blank_english_or_japanese_is_rejected() {
    let (mut conn, clock) = setup();
    for bad in [word("  ", "訳"), word("word", " \t")] {
        assert!(matches!(
            card::add(&mut conn, &clock, &bad),
            Err(Error::Invalid(_))
        ));
    }
    assert_eq!(count(&conn, "cards"), 0);
}

#[test]
fn text_is_trimmed_and_blank_optional_fields_become_none() {
    let (mut conn, clock) = setup();
    let added = add(
        &mut conn,
        &clock,
        &NewCard {
            note: Some("  ".into()),
            tags: vec![" 本 ".into(), "".into()],
            distractors_ja: vec![" x ".into(), "x".into(), "".into()],
            ..word(" ephemeral ", " はかない ")
        },
    );
    assert_eq!(
        (added.english.as_str(), added.japanese.as_str()),
        ("ephemeral", "はかない")
    );
    assert_eq!(added.note, None);
    assert_eq!(added.tags, ["本"]);
    assert_eq!(added.distractors_ja, ["x"]);
}

#[test]
fn tags_are_shared_between_cards_ignoring_case() {
    let (mut conn, clock) = setup();
    for (name, tag) in [("a", "Elden Ring"), ("b", "elden ring")] {
        add(
            &mut conn,
            &clock,
            &NewCard {
                tags: vec![tag.into()],
                ..word(name, name)
            },
        );
    }
    let names: Vec<_> = tag::list(&conn)
        .unwrap()
        .into_iter()
        .map(|t| t.name)
        .collect();
    assert_eq!(names, ["Elden Ring"]);
}

#[test]
fn update_changes_only_the_given_fields() {
    let (mut conn, clock) = setup();
    let before = add(&mut conn, &clock, &full_card());
    clock.advance(chrono::Duration::hours(1));
    let after = card::update(
        &mut conn,
        &clock,
        before.id,
        &CardUpdate {
            japanese: Some("つかの間の".into()),
            note: Some("".into()),
            tags: Some(vec!["新しい本".into()]),
            distractors_ja: Some(vec!["重い".into()]),
            suspended: Some(true),
            ..CardUpdate::default()
        },
    )
    .unwrap();
    assert_eq!(
        after,
        card::Card {
            japanese: "つかの間の".into(),
            note: None,
            tags: vec!["新しい本".into()],
            distractors_ja: vec!["重い".into()],
            suspended: true,
            updated_at: "2026-01-10T04:00:00Z".into(),
            ..before
        }
    );
    assert_eq!(card::get(&conn, after.id).unwrap(), after);
}

#[test]
fn update_can_add_tags_and_distractors_without_repeating_any() {
    let (mut conn, clock) = setup();
    let before = add(&mut conn, &clock, &full_card());
    let after = card::update(
        &mut conn,
        &clock,
        before.id,
        &CardUpdate {
            add_tags: vec!["elden ring".into(), " ゲーム ".into()],
            add_distractors_ja: vec!["巨大な".into(), "重い".into()],
            add_distractors_en: vec!["Eternal".into(), "ethereal".into()],
            ..CardUpdate::default()
        },
    )
    .unwrap();
    assert_eq!(after.tags, ["Elden Ring", "ゲーム", "本"]);
    assert_eq!(after.distractors_ja, ["永遠の", "巨大な", "重い"]);
    assert_eq!(after.distractors_en, ["eternal", "ethereal"]);
}

#[test]
fn added_tags_go_after_replaced_ones() {
    let (mut conn, clock) = setup();
    let id = add(&mut conn, &clock, &full_card()).id;
    let after = card::update(
        &mut conn,
        &clock,
        id,
        &CardUpdate {
            tags: Some(vec!["A".into()]),
            add_tags: vec!["B".into()],
            distractors_ja: Some(vec![]),
            add_distractors_ja: vec!["軽い".into()],
            ..CardUpdate::default()
        },
    )
    .unwrap();
    assert_eq!(after.tags, ["A", "B"]);
    assert_eq!(after.distractors_ja, ["軽い"]);
}

#[test]
fn update_can_change_the_case_of_its_own_english() {
    let (mut conn, clock) = setup();
    let id = add(&mut conn, &clock, &word("polish", "磨く")).id;
    let update = CardUpdate {
        english: Some("Polish".into()),
        ..CardUpdate::default()
    };
    assert_eq!(
        card::update(&mut conn, &clock, id, &update)
            .unwrap()
            .english,
        "Polish"
    );
}

#[test]
fn update_to_an_existing_english_is_rejected_without_changes() {
    let (mut conn, clock) = setup();
    let first = add(&mut conn, &clock, &word("a", "あ"));
    let second = add(&mut conn, &clock, &word("b", "い"));
    let update = CardUpdate {
        english: Some("A".into()),
        tags: Some(vec!["t".into()]),
        ..CardUpdate::default()
    };
    let result = card::update(&mut conn, &clock, second.id, &update);
    assert!(
        matches!(result, Err(Error::DuplicateEnglish { existing_id }) if existing_id == first.id)
    );
    assert_eq!(card::get(&conn, second.id).unwrap(), second);
}

#[test]
fn deleting_a_card_removes_everything_attached_to_it() {
    let (mut conn, clock) = setup();
    let id = add(&mut conn, &clock, &full_card()).id;
    answer(&mut conn, &clock, id, Rating::Good);
    card::delete(&mut conn, id).unwrap();
    for table in [
        "cards",
        "card_tags",
        "distractors",
        "srs_state",
        "review_logs",
    ] {
        assert_eq!(count(&conn, table), 0, "{table}");
    }
}

#[test]
fn missing_card_is_reported() {
    let (mut conn, clock) = setup();
    assert!(matches!(card::get(&conn, 1), Err(Error::CardNotFound(1))));
    assert!(matches!(
        card::delete(&mut conn, 1),
        Err(Error::CardNotFound(1))
    ));
    assert!(matches!(
        card::update(&mut conn, &clock, 1, &CardUpdate::default()),
        Err(Error::CardNotFound(1))
    ));
}

#[test]
fn list_filters_by_text_and_tag() {
    let (mut conn, clock) = setup();
    add(&mut conn, &clock, &full_card());
    add(&mut conn, &clock, &word("100% sure", "確信して"));
    add(
        &mut conn,
        &clock,
        &NewCard {
            tags: vec!["本".into()],
            ..word("surely", "確かに")
        },
    );
    let list = |query: Option<&str>, tag: Option<&str>, limit: Option<u32>| {
        card::list(
            &conn,
            &CardFilter {
                query: query.map(Into::into),
                tag: tag.map(Into::into),
                limit,
            },
        )
        .unwrap()
    };

    assert_eq!(
        english(&list(None, None, None)),
        ["surely", "100% sure", "ephemeral"]
    );
    assert_eq!(
        english(&list(Some("SURE"), None, None)),
        ["surely", "100% sure"]
    );
    assert_eq!(english(&list(Some("かない"), None, None)), ["ephemeral"]);
    assert_eq!(english(&list(Some("0%"), None, None)), ["100% sure"]);
    assert_eq!(english(&list(Some("%"), None, None)), ["100% sure"]);
    assert_eq!(
        english(&list(None, Some("elden ring"), None)),
        ["ephemeral"]
    );
    assert_eq!(english(&list(Some("sure"), Some("本"), None)), ["surely"]);
    assert_eq!(english(&list(None, None, Some(1))), ["surely"]);
}

#[test]
fn accuracy_counts_only_the_first_answer_of_each_day() {
    let (mut conn, clock) = setup();
    let id = add(&mut conn, &clock, &word("a", "あ")).id;
    let counts = |conn: &_| {
        let card = card::get(conn, id).unwrap();
        (card.review_count, card.correct_count)
    };
    assert_eq!(counts(&conn), (0, 0));
    answer(&mut conn, &clock, id, Rating::Again);
    answer(&mut conn, &clock, id, Rating::Good);
    assert_eq!(counts(&conn), (1, 0));
    clock.advance(chrono::Duration::days(1));
    answer(&mut conn, &clock, id, Rating::Easy);
    assert_eq!(counts(&conn), (2, 1));
}

fn cloze_of(new: NewCard) -> Option<String> {
    let (mut conn, clock) = setup();
    add(&mut conn, &clock, &new).cloze_target
}

#[test]
fn cloze_target_of_a_word_defaults_to_its_spelling_in_the_context() {
    let in_context = |english: &str, context: &str| NewCard {
        context: Some(context.into()),
        ..word(english, "訳")
    };
    assert_eq!(
        cloze_of(in_context("ephemeral", "Ephemeral fame.")).as_deref(),
        Some("Ephemeral")
    );
    // Inflected, or only part of another word: there is nothing safe to blank out.
    assert_eq!(cloze_of(in_context("go", "She went home.")), None);
    assert_eq!(cloze_of(in_context("art", "We start now.")), None);
    assert_eq!(
        cloze_of(in_context("art", "Start with art.")).as_deref(),
        Some("art")
    );
    // Lowercasing this context changes its byte length.
    assert_eq!(
        cloze_of(in_context("art", "İİ Art")).as_deref(),
        Some("Art")
    );
}

#[test]
fn cloze_target_is_not_guessed_for_sentences_or_when_given() {
    let context = Some("Fame is ephemeral.".to_string());
    let sentence = NewCard {
        kind: CardKind::Sentence,
        context: context.clone(),
        ..word("ephemeral", "訳")
    };
    assert_eq!(cloze_of(sentence), None);
    let given = NewCard {
        context,
        cloze_target: Some("Fame".into()),
        ..word("ephemeral", "訳")
    };
    assert_eq!(cloze_of(given).as_deref(), Some("Fame"));
}

#[test]
fn changing_the_context_refreshes_a_cloze_target_that_no_longer_fits() {
    let (mut conn, clock) = setup();
    let id = add(&mut conn, &clock, &full_card()).id;
    let mut set_context = |context: &str| {
        let update = CardUpdate {
            context: Some(context.into()),
            ..CardUpdate::default()
        };
        card::update(&mut conn, &clock, id, &update)
            .unwrap()
            .cloze_target
    };
    assert_eq!(set_context("So ephemeral!").as_deref(), Some("ephemeral"));
    assert_eq!(
        set_context("Ephemeral things").as_deref(),
        Some("Ephemeral")
    );
    assert_eq!(set_context("Nothing here"), None);
}
