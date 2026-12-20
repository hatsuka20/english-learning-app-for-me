use std::collections::HashSet;

use chrono::Duration;
use eitan_core::{
    Connection,
    card::{CardKind, NewCard},
    quiz::{self, Quiz, QuizType},
    settings::{self, QuizTypes, Settings},
    srs::Rating,
};

use crate::support::{TestClock, add, answer, rng, setup, word};

fn build(conn: &Connection, id: i64, seed: u64) -> Quiz {
    quiz::build(conn, id, &mut rng(seed)).unwrap()
}

fn wrong_choices(quiz: &Quiz) -> HashSet<&str> {
    let correct = quiz.correct_index.unwrap();
    quiz.choices
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != correct)
        .map(|(_, c)| c.as_str())
        .collect()
}

fn only(conn: &mut Connection, quiz_type: QuizType) {
    let quiz_types = QuizTypes {
        en_to_ja: quiz_type == QuizType::EnToJa,
        ja_to_en: quiz_type == QuizType::JaToEn,
        cloze: quiz_type == QuizType::Cloze,
    };
    let settings = Settings {
        quiz_types,
        ..settings::load(conn).unwrap()
    };
    settings::save(conn, &settings).unwrap();
}

fn texts(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

/// A word card in a context, so that every quiz type can use it.
fn ephemeral() -> NewCard {
    NewCard {
        context: Some("Fame is ephemeral.".into()),
        ..word("ephemeral", "はかない")
    }
}

/// Six other word cards, enough for six choices of every type.
fn others(conn: &mut Connection, clock: &TestClock) {
    for i in 0..6 {
        add(conn, clock, &word(&format!("other{i}"), &format!("他{i}")));
    }
}

#[test]
fn offers_distinct_choices_with_exactly_one_correct_answer() {
    let (mut conn, clock) = setup();
    only(&mut conn, QuizType::EnToJa);
    let id = add(&mut conn, &clock, &word("target", "正解")).id;
    // Includes other cards with the same translation as the answer and as each other.
    for (i, ja) in ["正解", "誤答", "誤答", "別1", "別2", "別3"]
        .iter()
        .enumerate()
    {
        add(&mut conn, &clock, &word(&format!("w{i}"), ja));
    }
    for seed in 0..50 {
        let quiz = build(&conn, id, seed);
        assert_eq!(quiz.quiz_type, QuizType::EnToJa);
        assert_eq!(quiz.prompt, "target");
        assert_eq!(quiz.choices.len(), 4);
        assert_eq!(quiz.choices.iter().collect::<HashSet<_>>().len(), 4);
        assert_eq!(quiz.choices.iter().filter(|c| *c == "正解").count(), 1);
        assert_eq!(quiz.choices[quiz.correct_index.unwrap()], "正解");
    }
}

#[test]
fn choice_count_setting_is_used() {
    let (mut conn, clock) = setup();
    settings::save(
        &mut conn,
        &Settings {
            choice_count: 6,
            ..Settings::default()
        },
    )
    .unwrap();
    let ids: Vec<_> = (0..8)
        .map(|i| {
            add(
                &mut conn,
                &clock,
                &word(&format!("w{i}"), &format!("訳{i}")),
            )
            .id
        })
        .collect();
    assert_eq!(build(&conn, ids[0], 1).choices.len(), 6);
}

#[test]
fn own_distractors_come_before_other_cards() {
    let (mut conn, clock) = setup();
    only(&mut conn, QuizType::EnToJa);
    for i in 0..10 {
        add(
            &mut conn,
            &clock,
            &word(&format!("w{i}"), &format!("他{i}")),
        );
    }
    let new = |en: &str, distractors: &[&str]| NewCard {
        distractors_ja: distractors.iter().map(|s| s.to_string()).collect(),
        ..word(en, "正解")
    };
    let full = add(
        &mut conn,
        &clock,
        &new("full", &["正解", "固有1", "固有2", "固有3"]),
    )
    .id;
    let partial = add(&mut conn, &clock, &new("partial", &["固有1", "固有2"])).id;
    for seed in 0..20 {
        assert_eq!(
            wrong_choices(&build(&conn, full, seed)),
            HashSet::from(["固有1", "固有2", "固有3"])
        );
        let quiz = build(&conn, partial, seed);
        assert_eq!(quiz.choices.len(), 4);
        assert!(wrong_choices(&quiz).is_superset(&HashSet::from(["固有1", "固有2"])));
    }
}

#[test]
fn borrowing_prefers_the_same_kind_then_the_same_tag() {
    let (mut conn, clock) = setup();
    only(&mut conn, QuizType::EnToJa);
    let card = |en: &str, kind, tag: &str| NewCard {
        kind,
        tags: vec![tag.into()],
        ..word(en, &format!("{en}の訳"))
    };
    let id = add(&mut conn, &clock, &card("target", CardKind::Word, "本")).id;
    for i in 0..3 {
        add(
            &mut conn,
            &clock,
            &card(&format!("sentence{i}"), CardKind::Sentence, "本"),
        );
        add(
            &mut conn,
            &clock,
            &card(&format!("word{i}"), CardKind::Word, "他"),
        );
    }
    add(&mut conn, &clock, &card("best", CardKind::Word, "本"));
    for seed in 0..20 {
        let quiz = build(&conn, id, seed);
        let wrong = wrong_choices(&quiz);
        assert!(wrong.contains("bestの訳"), "{wrong:?}");
        assert!(
            wrong.iter().all(|c| !c.starts_with("sentence")),
            "{wrong:?}"
        );
    }
}

#[test]
fn offers_fewer_choices_when_candidates_run_short() {
    let (mut conn, clock) = setup();
    only(&mut conn, QuizType::EnToJa);
    let id = add(&mut conn, &clock, &word("a", "あ")).id;
    add(&mut conn, &clock, &word("b", "い"));
    let quiz = build(&conn, id, 1);
    assert_eq!((quiz.quiz_type, quiz.choices.len()), (QuizType::EnToJa, 2));
}

#[test]
fn falls_back_to_self_report_without_any_distractor() {
    let (mut conn, clock) = setup();
    only(&mut conn, QuizType::EnToJa);
    let id = add(&mut conn, &clock, &word("a", "あ")).id;
    add(&mut conn, &clock, &word("b", "あ"));
    let quiz = build(&conn, id, 1);
    assert_eq!(quiz.quiz_type, QuizType::SelfReport);
    assert!(quiz.choices.is_empty());
    assert_eq!(quiz.correct_index, None);
    assert_eq!(quiz.card.japanese, "あ");
}

#[test]
fn same_seed_gives_the_same_quiz_and_positions_vary_between_seeds() {
    let (mut conn, clock) = setup();
    let ids: Vec<_> = (0..10)
        .map(|i| {
            add(
                &mut conn,
                &clock,
                &word(&format!("w{i}"), &format!("訳{i}")),
            )
            .id
        })
        .collect();
    assert_eq!(build(&conn, ids[0], 7), build(&conn, ids[0], 7));
    let positions: HashSet<_> = (0..50)
        .map(|s| build(&conn, ids[0], s).correct_index)
        .collect();
    assert_eq!(positions.len(), 4);
}

#[test]
fn next_quiz_follows_the_queue() {
    let (mut conn, clock) = setup();
    let id = add(&mut conn, &clock, &word("a", "あ")).id;
    assert_eq!(quiz::next(&conn, &clock, &mut rng(1)).unwrap(), None);
    clock.advance(Duration::days(1));
    let quiz = quiz::next(&conn, &clock, &mut rng(1)).unwrap().unwrap();
    assert_eq!(quiz.card.id, id);
}

#[test]
fn every_type_has_exactly_one_correct_answer() {
    let (mut conn, clock) = setup();
    // Repeats the answer in its own distractors and in other cards.
    let id = add(
        &mut conn,
        &clock,
        &NewCard {
            distractors_ja: texts(&["はかない"]),
            distractors_en: texts(&["Ephemeral", " ephemeral"]),
            ..ephemeral()
        },
    )
    .id;
    add(&mut conn, &clock, &word("twin", "はかない"));
    add(&mut conn, &clock, &word("twin2", "はかない"));
    others(&mut conn, &clock);
    let cases = [
        (QuizType::EnToJa, "ephemeral", "はかない"),
        (QuizType::JaToEn, "はかない", "ephemeral"),
        (QuizType::Cloze, "Fame is _____.", "ephemeral"),
    ];
    for (quiz_type, prompt, answer) in cases {
        only(&mut conn, quiz_type);
        for seed in 0..30 {
            let quiz = build(&conn, id, seed);
            assert_eq!((quiz.quiz_type, quiz.prompt.as_str()), (quiz_type, prompt));
            assert_eq!(quiz.choices.len(), 4, "{quiz:?}");
            let normalized: HashSet<_> = quiz
                .choices
                .iter()
                .map(|c| c.trim().to_lowercase())
                .collect();
            assert_eq!(normalized.len(), 4, "{quiz:?}");
            assert_eq!(
                quiz.choices
                    .iter()
                    .filter(|c| c.trim().eq_ignore_ascii_case(answer))
                    .count(),
                1,
                "{quiz:?}"
            );
            assert_eq!(quiz.choices[quiz.correct_index.unwrap()], answer);
        }
    }
}

#[test]
fn cloze_shows_the_translation_and_en_to_ja_the_context() {
    let (mut conn, clock) = setup();
    let id = add(&mut conn, &clock, &ephemeral()).id;
    others(&mut conn, &clock);
    only(&mut conn, QuizType::Cloze);
    assert_eq!(build(&conn, id, 1).hint.as_deref(), Some("はかない"));
    only(&mut conn, QuizType::EnToJa);
    assert_eq!(
        build(&conn, id, 1).hint.as_deref(),
        Some("Fame is ephemeral.")
    );
    only(&mut conn, QuizType::JaToEn);
    assert_eq!(build(&conn, id, 1).hint, None);
}

#[test]
fn cloze_is_only_for_cards_whose_target_is_in_the_sentence() {
    let (mut conn, clock) = setup();
    others(&mut conn, &clock);
    let plain = add(&mut conn, &clock, &word("plain", "ただの")).id;
    // An edit can leave a target that the sentence no longer contains.
    let stale = add(
        &mut conn,
        &clock,
        &NewCard {
            cloze_target: Some("lasting".into()),
            ..ephemeral()
        },
    )
    .id;
    let sentence = add(
        &mut conn,
        &clock,
        &NewCard {
            kind: CardKind::Sentence,
            cloze_target: Some("give up".into()),
            ..word("Never give up on your dreams.", "夢を諦めるな。")
        },
    )
    .id;
    only(&mut conn, QuizType::Cloze);
    for seed in 0..10 {
        // Without a usable cloze target, another type stands in.
        assert_ne!(build(&conn, plain, seed).quiz_type, QuizType::Cloze);
        assert_ne!(build(&conn, stale, seed).quiz_type, QuizType::Cloze);
        let quiz = build(&conn, sentence, seed);
        assert_eq!(quiz.quiz_type, QuizType::Cloze);
        assert_eq!(quiz.prompt, "Never _____ on your dreams.");
        assert_eq!(quiz.choices[quiz.correct_index.unwrap()], "give up");
    }
}

#[test]
fn ja_to_en_and_cloze_prefer_english_distractors_and_borrow_only_words_for_cloze() {
    let (mut conn, clock) = setup();
    for i in 0..4 {
        add(
            &mut conn,
            &clock,
            &NewCard {
                kind: CardKind::Sentence,
                ..word(&format!("A long sentence number {i}."), &format!("文{i}"))
            },
        );
    }
    add(&mut conn, &clock, &word("lone", "一語"));
    let id = add(
        &mut conn,
        &clock,
        &NewCard {
            distractors_en: texts(&["eternal", "ethereal"]),
            ..ephemeral()
        },
    )
    .id;
    only(&mut conn, QuizType::JaToEn);
    for seed in 0..20 {
        let quiz = build(&conn, id, seed);
        let wrong = wrong_choices(&quiz);
        assert!(
            wrong.is_superset(&HashSet::from(["eternal", "ethereal"])),
            "{wrong:?}"
        );
    }
    only(&mut conn, QuizType::Cloze);
    for seed in 0..20 {
        let quiz = build(&conn, id, seed);
        assert_eq!(quiz.quiz_type, QuizType::Cloze);
        // Sentence cards never lend their English to a cloze.
        assert_eq!(
            wrong_choices(&quiz),
            HashSet::from(["eternal", "ethereal", "lone"])
        );
    }
}

#[test]
fn the_type_changes_from_the_last_answer() {
    let (mut conn, clock) = setup();
    let id = add(&mut conn, &clock, &ephemeral()).id;
    others(&mut conn, &clock);
    for seed in 0..20 {
        let first = build(&conn, id, seed).quiz_type;
        eitan_core::queue::submit_review(&mut conn, &clock, id, first, Rating::Good, None).unwrap();
        let second = build(&conn, id, seed + 100).quiz_type;
        assert_ne!(first, second, "seed {seed}");
    }
    let types: HashSet<_> = (0..30)
        .map(|seed| build(&conn, id, seed).quiz_type)
        .collect();
    assert_eq!(types.len(), 2, "never the last type");
}

#[test]
fn a_type_without_enough_distractors_gives_way_to_one_with_enough() {
    let (mut conn, clock) = setup();
    // Japanese distractors make a full en_to_ja quiz; nothing else can lend English.
    let id = add(
        &mut conn,
        &clock,
        &NewCard {
            distractors_ja: texts(&["永遠の", "巨大な", "重い"]),
            distractors_en: texts(&["eternal"]),
            ..ephemeral()
        },
    )
    .id;
    answer(&mut conn, &clock, id, Rating::Good); // Recorded as en_to_ja.
    for seed in 0..20 {
        let quiz = build(&conn, id, seed);
        assert_eq!((quiz.quiz_type, quiz.choices.len()), (QuizType::EnToJa, 4));
    }
}

#[test]
fn without_any_full_type_the_one_with_most_choices_is_used() {
    let (mut conn, clock) = setup();
    let id = add(
        &mut conn,
        &clock,
        &NewCard {
            distractors_en: texts(&["eternal", "ethereal"]),
            ..ephemeral()
        },
    )
    .id;
    add(
        &mut conn,
        &clock,
        &NewCard {
            kind: CardKind::Sentence,
            ..word("A sentence card.", "文")
        },
    );
    settings::save(
        &mut conn,
        &Settings {
            choice_count: 6,
            ..Settings::default()
        },
    )
    .unwrap();
    // Six choices are out of reach: ja_to_en makes 4, cloze 3 and en_to_ja 2.
    for seed in 0..20 {
        let quiz = build(&conn, id, seed);
        assert_eq!((quiz.quiz_type, quiz.choices.len()), (QuizType::JaToEn, 4));
    }
    only(&mut conn, QuizType::EnToJa);
    assert_eq!(build(&conn, id, 1).choices.len(), 2);
}
