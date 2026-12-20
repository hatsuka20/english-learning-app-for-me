use std::{cmp::Reverse, collections::HashSet};

use rand::{Rng, seq::SliceRandom};
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::{
    Result,
    card::{self, Card, CardKind},
    clock::Clock,
    db, queue,
    settings::{self, QuizTypes},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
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

/// Stands for the hidden words of a cloze.
pub const BLANK: &str = "_____";

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Quiz {
    pub quiz_type: QuizType,
    pub prompt: String,
    /// Shown smaller under the prompt: the context for `en_to_ja`, the translation for `cloze`.
    pub hint: Option<String>,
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

/// Picks a quiz type for the card and builds the quiz.
///
/// The types come from the settings, limited to those the card can use (`en_to_ja` if none
/// can). A type other than the last one answered goes first, and the first that fills all the
/// choices the settings ask for wins. If none does, the one with the most choices is used, and
/// with fewer than two the quiz becomes a self-report.
pub fn build<R: Rng + ?Sized>(conn: &Connection, card_id: i64, rng: &mut R) -> Result<Quiz> {
    let card = card::get(conn, card_id)?;
    let settings = settings::load(conn)?;
    let choice_count = usize::from(settings.choice_count);

    let mut types = enabled(settings.quiz_types);
    types.retain(|quiz_type| cloze_sentence(&card).is_some() || *quiz_type != QuizType::Cloze);
    if types.is_empty() {
        types.push(QuizType::EnToJa);
    }
    types.shuffle(rng);
    let last = last_type(conn, card_id)?;
    types.sort_by_key(|quiz_type| Some(*quiz_type) == last); // Stable: keeps the shuffle.

    let mut best: Option<Draft> = None;
    for quiz_type in types {
        let draft = draft(conn, &card, quiz_type, choice_count, rng)?;
        let full = draft.choices.len() == choice_count;
        if full
            || best
                .as_ref()
                .is_none_or(|b| draft.choices.len() > b.choices.len())
        {
            best = Some(draft);
        }
        if full {
            break;
        }
    }
    let draft = match best {
        Some(draft) if draft.choices.len() >= 2 => draft,
        _ => Draft {
            quiz_type: QuizType::SelfReport,
            prompt: card.english.clone(),
            hint: card.context.clone(),
            answer: card.japanese.clone(),
            choices: vec![],
        },
    };
    Ok(draft.finish(card, rng))
}

struct Draft {
    quiz_type: QuizType,
    prompt: String,
    hint: Option<String>,
    answer: String,
    /// The answer first.
    choices: Vec<String>,
}

impl Draft {
    fn finish<R: Rng + ?Sized>(mut self, card: Card, rng: &mut R) -> Quiz {
        self.choices.shuffle(rng);
        let correct_index = self
            .choices
            .iter()
            .position(|choice| *choice == self.answer);
        Quiz {
            quiz_type: self.quiz_type,
            prompt: self.prompt,
            hint: self.hint,
            choices: self.choices,
            correct_index,
            card,
        }
    }
}

fn enabled(types: QuizTypes) -> Vec<QuizType> {
    [
        (types.en_to_ja, QuizType::EnToJa),
        (types.ja_to_en, QuizType::JaToEn),
        (types.cloze, QuizType::Cloze),
    ]
    .into_iter()
    .filter_map(|(on, quiz_type)| on.then_some(quiz_type))
    .collect()
}

fn last_type(conn: &Connection, card_id: i64) -> Result<Option<QuizType>> {
    Ok(conn
        .query_row(
            "SELECT quiz_type FROM review_logs WHERE card_id = ?1 ORDER BY id DESC LIMIT 1",
            [card_id],
            |row| row.get(0),
        )
        .optional()?)
}

/// The sentence a cloze hides `cloze_target` in, if the target appears in it.
fn cloze_sentence(card: &Card) -> Option<(&str, &str)> {
    let sentence = match card.kind {
        CardKind::Sentence => Some(card.english.as_str()),
        CardKind::Word => card.context.as_deref(),
    }?;
    let target = card.cloze_target.as_deref()?;
    sentence.contains(target).then_some((sentence, target))
}

fn draft<R: Rng + ?Sized>(
    conn: &Connection,
    card: &Card,
    quiz_type: QuizType,
    choice_count: usize,
    rng: &mut R,
) -> Result<Draft> {
    let (prompt, hint, answer, own, lend) = match quiz_type {
        QuizType::EnToJa | QuizType::SelfReport => (
            card.english.clone(),
            card.context.clone(),
            &card.japanese,
            &card.distractors_ja,
            Lend::Japanese,
        ),
        QuizType::JaToEn => (
            card.japanese.clone(),
            None,
            &card.english,
            &card.distractors_en,
            Lend::English,
        ),
        QuizType::Cloze => {
            let (sentence, target) = cloze_sentence(card).unwrap_or((&card.english, ""));
            (
                sentence.replacen(target, BLANK, 1),
                Some(card.japanese.clone()),
                card.cloze_target.as_ref().unwrap_or(&card.english),
                &card.distractors_en,
                Lend::WordEnglish,
            )
        }
    };
    let mut own = own.clone();
    own.shuffle(rng);
    let candidates = own.into_iter().chain(borrowed(conn, card, lend, rng)?);
    Ok(Draft {
        quiz_type,
        prompt,
        hint,
        answer: answer.clone(),
        choices: pick_choices(answer, candidates, choice_count),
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

/// What other cards lend as wrong choices.
#[derive(Clone, Copy)]
enum Lend {
    Japanese,
    English,
    /// The English of word cards only: a cloze blank never holds a whole sentence.
    WordEnglish,
}

/// Texts of other cards in random order, but those of the same kind first, and among them those
/// sharing a tag first.
fn borrowed<R: Rng + ?Sized>(
    conn: &Connection,
    card: &Card,
    lend: Lend,
    rng: &mut R,
) -> Result<Vec<String>> {
    let (column, only_words) = match lend {
        Lend::Japanese => ("japanese", false),
        Lend::English => ("english", false),
        Lend::WordEnglish => ("english", true),
    };
    let mut stmt = conn.prepare_cached(&format!(
        "SELECT c.{column}, c.kind = ?2, EXISTS (
             SELECT 1 FROM card_tags theirs JOIN card_tags ours ON ours.tag_id = theirs.tag_id
             WHERE theirs.card_id = c.id AND ours.card_id = ?1)
         FROM cards c WHERE c.id <> ?1 AND (?3 = 0 OR c.kind = 'word') ORDER BY c.id"
    ))?;
    let mut others = stmt
        .query_map((card.id, card.kind, only_words), |row| {
            Ok((row.get(0)?, (row.get(1)?, row.get(2)?)))
        })?
        .collect::<rusqlite::Result<Vec<(String, (bool, bool))>>>()?;
    others.shuffle(rng);
    others.sort_by_key(|(_, similarity)| Reverse(*similarity));
    Ok(others.into_iter().map(|(text, _)| text).collect())
}
