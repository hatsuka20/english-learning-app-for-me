use std::collections::HashSet;

use chrono::Duration;
use eitan_core::{
    Connection,
    card::{CardKind, NewCard},
    quiz::{self, Quiz, QuizType},
    settings::{self, Settings},
};

use crate::support::{add, rng, setup, word};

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

#[test]
fn offers_distinct_choices_with_exactly_one_correct_answer() {
    let (mut conn, clock) = setup();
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
    let id = add(&mut conn, &clock, &word("a", "あ")).id;
    add(&mut conn, &clock, &word("b", "い"));
    let quiz = build(&conn, id, 1);
    assert_eq!((quiz.quiz_type, quiz.choices.len()), (QuizType::EnToJa, 2));
}

#[test]
fn falls_back_to_self_report_without_any_distractor() {
    let (mut conn, clock) = setup();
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
