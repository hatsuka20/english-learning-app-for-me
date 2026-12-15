use std::{cmp::Reverse, collections::HashSet};

use rand::{Rng, seq::SliceRandom};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::{
    Result,
    card::{self, Card},
    clock::Clock,
    db, queue, settings,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuizType {
    EnToJa,
    JaToEn,
    Cloze,
    /// "Show the answer, then say whether you remembered it."
    #[serde(rename = "self")]
    SelfReport,
}

db::sql_text_enum!(QuizType {
    EnToJa => "en_to_ja",
    JaToEn => "ja_to_en",
    Cloze => "cloze",
    SelfReport => "self",
});

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Quiz {
    pub quiz_type: QuizType,
    pub prompt: String,
    /// Empty for [`QuizType::SelfReport`].
    pub choices: Vec<String>,
    pub correct_index: Option<usize>,
    pub card: Card,
}

/// The next quiz of today's queue, if any card can be asked right now.
pub fn next<R: Rng + ?Sized>(
    conn: &Connection,
    clock: &dyn Clock,
    rng: &mut R,
) -> Result<Option<Quiz>> {
    queue::next_card(conn, clock, rng)?
        .map(|card_id| build(conn, card_id, rng))
        .transpose()
}

/// Builds a quiz with as many choices as the settings ask for, or fewer if there are not enough
/// distractors. Without any distractor it becomes a self-report quiz.
pub fn build<R: Rng + ?Sized>(conn: &Connection, card_id: i64, rng: &mut R) -> Result<Quiz> {
    let card = card::get(conn, card_id)?;
    let choice_count = usize::from(settings::load(conn)?.choice_count);

    let mut own = card.distractors_ja.clone();
    own.shuffle(rng);
    let candidates = own.into_iter().chain(borrowed_japanese(conn, &card, rng)?);
    let mut choices = pick_choices(&card.japanese, candidates, choice_count);

    let (quiz_type, correct_index) = if choices.len() < 2 {
        choices.clear();
        (QuizType::SelfReport, None)
    } else {
        choices.shuffle(rng);
        let correct = choices.iter().position(|choice| *choice == card.japanese);
        (QuizType::EnToJa, correct)
    };
    Ok(Quiz {
        quiz_type,
        prompt: card.english.clone(),
        choices,
        correct_index,
        card,
    })
}

/// The answer followed by the first distinct candidates, up to `count` items.
fn pick_choices(
    answer: &str,
    candidates: impl Iterator<Item = String>,
    count: usize,
) -> Vec<String> {
    let mut seen = HashSet::from([card::normalize(answer)]);
    std::iter::once(answer.to_owned())
        .chain(candidates.filter(|candidate| seen.insert(card::normalize(candidate))))
        .take(count)
        .collect()
}

/// Translations of other cards in random order, but those of the same kind first, and among
/// them those sharing a tag first.
fn borrowed_japanese<R: Rng + ?Sized>(
    conn: &Connection,
    card: &Card,
    rng: &mut R,
) -> Result<Vec<String>> {
    let mut stmt = conn.prepare_cached(
        "SELECT c.japanese, c.kind = ?2, EXISTS (
             SELECT 1 FROM card_tags theirs JOIN card_tags ours ON ours.tag_id = theirs.tag_id
             WHERE theirs.card_id = c.id AND ours.card_id = ?1)
         FROM cards c WHERE c.id <> ?1 ORDER BY c.id",
    )?;
    let mut others = stmt
        .query_map((card.id, card.kind), |row| {
            Ok((row.get(0)?, (row.get(1)?, row.get(2)?)))
        })?
        .collect::<rusqlite::Result<Vec<(String, (bool, bool))>>>()?;
    others.shuffle(rng);
    others.sort_by_key(|(_, similarity)| Reverse(*similarity));
    Ok(others.into_iter().map(|(japanese, _)| japanese).collect())
}
