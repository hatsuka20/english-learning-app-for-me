use chrono::{NaiveDate, TimeDelta};
use rusqlite::{Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use crate::{
    Error, Result,
    clock::{self, Clock},
    db, settings, tag,
};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardKind {
    #[default]
    Word,
    Sentence,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    #[default]
    Manual,
    Mcp,
}

db::sql_text_enum!(CardKind { Word => "word", Sentence => "sentence" });
db::sql_text_enum!(Origin { Manual => "manual", Mcp => "mcp" });

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Card {
    pub id: i64,
    pub kind: CardKind,
    pub english: String,
    pub japanese: String,
    pub context: Option<String>,
    pub cloze_target: Option<String>,
    pub note: Option<String>,
    pub origin: Origin,
    pub suspended: bool,
    pub created_at: String,
    pub updated_at: String,
    pub due_date: NaiveDate,
    /// First answers of a study day. Retries on the same day are left out.
    pub review_count: u32,
    pub correct_count: u32,
    pub tags: Vec<String>,
    pub distractors_ja: Vec<String>,
    pub distractors_en: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct NewCard {
    pub kind: CardKind,
    pub english: String,
    pub japanese: String,
    #[serde(default)]
    pub context: Option<String>,
    #[serde(default)]
    pub cloze_target: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub origin: Origin,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub distractors_ja: Vec<String>,
    #[serde(default)]
    pub distractors_en: Vec<String>,
}

/// `None` leaves a field unchanged. An empty string clears an optional text field, and a list
/// replaces the current one. The `add_` lists are appended afterwards, skipping items already
/// there.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct CardUpdate {
    pub kind: Option<CardKind>,
    pub english: Option<String>,
    pub japanese: Option<String>,
    pub context: Option<String>,
    pub cloze_target: Option<String>,
    pub note: Option<String>,
    pub suspended: Option<bool>,
    pub tags: Option<Vec<String>>,
    pub distractors_ja: Option<Vec<String>>,
    pub distractors_en: Option<Vec<String>>,
    pub add_tags: Vec<String>,
    pub add_distractors_ja: Vec<String>,
    pub add_distractors_en: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct CardFilter {
    /// Substring of the English or Japanese text.
    pub query: Option<String>,
    pub tag: Option<String>,
    pub limit: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case", tag = "result", content = "card")]
pub enum AddOutcome {
    Added(Card),
    /// Nothing was written. Contains the card that already has the same English text.
    Duplicate(Card),
}

pub fn add(conn: &mut Connection, clock: &dyn Clock, new: &NewCard) -> Result<AddOutcome> {
    let english = required(&new.english, "english")?;
    let japanese = required(&new.japanese, "japanese")?;
    let now = clock.now();
    let created_at = clock::timestamp(now);
    let context = optional(new.context.as_deref());
    let cloze_target = optional(new.cloze_target.as_deref())
        .or_else(|| default_cloze_target(new.kind, english, context));

    let tx = db::write_tx(conn)?;
    if let Some(id) = find_by_english(&tx, english)? {
        return Ok(AddOutcome::Duplicate(get(&tx, id)?));
    }
    tx.execute(
        "INSERT INTO cards (kind, english, english_norm, japanese, context, cloze_target, note,
                            origin, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9)",
        (
            new.kind,
            english,
            normalize(english),
            japanese,
            context,
            cloze_target,
            optional(new.note.as_deref()),
            new.origin,
            &created_at,
        ),
    )?;
    let id = tx.last_insert_rowid();
    let today = clock::study_date(now, settings::load(&tx)?.day_start_hour);
    tx.execute(
        "INSERT INTO srs_state (card_id, due_date) VALUES (?1, ?2)",
        (id, today + TimeDelta::days(1)),
    )?;
    tag::set_for_card(&tx, id, &clean_list(&new.tags), &created_at)?;
    set_distractors(&tx, id, "ja", &new.distractors_ja)?;
    set_distractors(&tx, id, "en", &new.distractors_en)?;
    let card = get(&tx, id)?;
    tx.commit()?;
    Ok(AddOutcome::Added(card))
}

pub fn get(conn: &Connection, id: i64) -> Result<Card> {
    let card = conn
        .prepare_cached(&format!("{SELECT_CARD} WHERE c.id = ?1"))?
        .query_row([id], read_row)
        .optional()?
        .ok_or(Error::CardNotFound(id))?;
    with_lists(conn, card)
}

/// Newest first.
pub fn list(conn: &Connection, filter: &CardFilter) -> Result<Vec<Card>> {
    let mut stmt = conn.prepare_cached(&format!(
        "{SELECT_CARD}
         WHERE (?1 IS NULL OR c.english LIKE ?1 ESCAPE '\\' OR c.japanese LIKE ?1 ESCAPE '\\')
           AND (?2 IS NULL OR EXISTS (
                 SELECT 1 FROM card_tags ct JOIN tags t ON t.id = ct.tag_id
                 WHERE ct.card_id = c.id AND t.name = ?2))
         ORDER BY c.id DESC LIMIT ?3"
    ))?;
    let pattern = optional(filter.query.as_deref()).map(like_pattern);
    let limit = filter.limit.map_or(-1, i64::from); // Negative means no limit.
    let cards = stmt.query_map((pattern, optional(filter.tag.as_deref()), limit), read_row)?;
    cards.map(|card| with_lists(conn, card?)).collect()
}

pub fn update(
    conn: &mut Connection,
    clock: &dyn Clock,
    id: i64,
    update: &CardUpdate,
) -> Result<Card> {
    let now = clock::timestamp(clock.now());
    let tx = db::write_tx(conn)?;
    let current = get(&tx, id)?;

    let english = required(
        update.english.as_ref().unwrap_or(&current.english),
        "english",
    )?;
    let japanese = required(
        update.japanese.as_ref().unwrap_or(&current.japanese),
        "japanese",
    )?;
    if let Some(existing_id) = find_by_english(&tx, english)?.filter(|found| *found != id) {
        return Err(Error::DuplicateEnglish { existing_id });
    }
    fn text<'a>(new: &'a Option<String>, current: &'a Option<String>) -> Option<&'a str> {
        optional(new.as_ref().or(current.as_ref()).map(String::as_str))
    }
    let kind = update.kind.unwrap_or(current.kind);
    let context = text(&update.context, &current.context);
    let mut cloze_target = text(&update.cloze_target, &current.cloze_target);
    if update.context.is_some() && update.cloze_target.is_none() {
        cloze_target = cloze_target
            .filter(|target| context.is_some_and(|context| context.contains(target)))
            .or_else(|| default_cloze_target(kind, english, context));
    }
    tx.execute(
        "UPDATE cards SET kind = ?2, english = ?3, english_norm = ?4, japanese = ?5, context = ?6,
                          cloze_target = ?7, note = ?8, suspended = ?9, updated_at = ?10
         WHERE id = ?1",
        (
            id,
            kind,
            english,
            normalize(english),
            japanese,
            context,
            cloze_target,
            text(&update.note, &current.note),
            update.suspended.unwrap_or(current.suspended),
            &now,
        ),
    )?;
    if let Some(tags) = merged(&current.tags, &update.tags, &update.add_tags) {
        tag::set_for_card(&tx, id, &tags, &now)?;
    }
    let distractors = [
        (
            "ja",
            &current.distractors_ja,
            &update.distractors_ja,
            &update.add_distractors_ja,
        ),
        (
            "en",
            &current.distractors_en,
            &update.distractors_en,
            &update.add_distractors_en,
        ),
    ];
    for (lang, current, replacement, added) in distractors {
        if let Some(list) = merged(current, replacement, added) {
            set_distractors(&tx, id, lang, &list)?;
        }
    }
    let card = get(&tx, id)?;
    tx.commit()?;
    Ok(card)
}

pub fn delete(conn: &mut Connection, id: i64) -> Result<()> {
    match conn.execute("DELETE FROM cards WHERE id = ?1", [id])? {
        0 => Err(Error::CardNotFound(id)),
        _ => Ok(()),
    }
}

/// Text equality for duplicate detection: ignores case, outer whitespace and runs of whitespace.
pub(crate) fn normalize(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

const SELECT_CARD: &str = "
    SELECT c.id, c.kind, c.english, c.japanese, c.context, c.cloze_target, c.note, c.origin,
           c.suspended, c.created_at, c.updated_at, s.due_date,
           (SELECT count(*) FROM review_logs l WHERE l.card_id = c.id AND l.counted = 1),
           (SELECT count(*) FROM review_logs l
            WHERE l.card_id = c.id AND l.counted = 1 AND l.correct = 1)
    FROM cards c JOIN srs_state s ON s.card_id = c.id";

/// Reads a [`SELECT_CARD`] row. The lists live in other tables; see [`with_lists`].
fn read_row(row: &Row<'_>) -> rusqlite::Result<Card> {
    Ok(Card {
        id: row.get(0)?,
        kind: row.get(1)?,
        english: row.get(2)?,
        japanese: row.get(3)?,
        context: row.get(4)?,
        cloze_target: row.get(5)?,
        note: row.get(6)?,
        origin: row.get(7)?,
        suspended: row.get(8)?,
        created_at: row.get(9)?,
        updated_at: row.get(10)?,
        due_date: row.get(11)?,
        review_count: row.get(12)?,
        correct_count: row.get(13)?,
        tags: vec![],
        distractors_ja: vec![],
        distractors_en: vec![],
    })
}

fn with_lists(conn: &Connection, mut card: Card) -> Result<Card> {
    card.tags = tag::names_of_card(conn, card.id)?;
    card.distractors_ja = distractors(conn, card.id, "ja")?;
    card.distractors_en = distractors(conn, card.id, "en")?;
    Ok(card)
}

fn distractors(conn: &Connection, card_id: i64, lang: &str) -> Result<Vec<String>> {
    let mut stmt = conn.prepare_cached(
        "SELECT text FROM distractors WHERE card_id = ?1 AND lang = ?2 ORDER BY id",
    )?;
    let texts = stmt.query_map((card_id, lang), |row| row.get(0))?;
    Ok(texts.collect::<rusqlite::Result<_>>()?)
}

fn set_distractors(conn: &Connection, card_id: i64, lang: &str, texts: &[String]) -> Result<()> {
    conn.execute(
        "DELETE FROM distractors WHERE card_id = ?1 AND lang = ?2",
        (card_id, lang),
    )?;
    for text in clean_list(texts) {
        conn.execute(
            "INSERT INTO distractors (card_id, lang, text) VALUES (?1, ?2, ?3)",
            (card_id, lang, text),
        )?;
    }
    Ok(())
}

pub(crate) fn find_by_english(conn: &Connection, english: &str) -> Result<Option<i64>> {
    Ok(conn
        .query_row(
            "SELECT id FROM cards WHERE english_norm = ?1",
            [normalize(english)],
            |row| row.get(0),
        )
        .optional()?)
}

pub(crate) fn required<'a>(text: &'a str, field: &str) -> Result<&'a str> {
    optional(Some(text)).ok_or_else(|| Error::Invalid(format!("{field} must not be empty")))
}

fn optional(text: Option<&str>) -> Option<&str> {
    text.map(str::trim).filter(|text| !text.is_empty())
}

/// Trims the items and drops blanks and repeats.
fn clean_list(items: &[String]) -> Vec<String> {
    let mut cleaned: Vec<String> = vec![];
    for item in items.iter().filter_map(|item| optional(Some(item))) {
        if !cleaned.iter().any(|seen| seen == item) {
            cleaned.push(item.to_owned());
        }
    }
    cleaned
}

/// The new list of an update, or `None` if it leaves the list as it is. Added items that equal
/// one already in the list, ignoring case and spacing, are skipped.
fn merged(
    current: &[String],
    replacement: &Option<Vec<String>>,
    added: &[String],
) -> Option<Vec<String>> {
    if replacement.is_none() && added.is_empty() {
        return None;
    }
    let mut list = clean_list(replacement.as_deref().unwrap_or(current));
    for item in clean_list(added) {
        if !list.iter().any(|seen| normalize(seen) == normalize(&item)) {
            list.push(item);
        }
    }
    Some(list)
}

fn like_pattern(text: &str) -> String {
    let escaped = text
        .replace('\\', r"\\")
        .replace('%', r"\%")
        .replace('_', r"\_");
    format!("%{escaped}%")
}

/// For a word card, the word as it is spelled in the context.
fn default_cloze_target<'a>(
    kind: CardKind,
    english: &str,
    context: Option<&'a str>,
) -> Option<&'a str> {
    match kind {
        CardKind::Word => find_word(context?, english),
        CardKind::Sentence => None,
    }
}

/// Finds `word` in `text` ignoring case, but not inside a longer word.
fn find_word<'a>(text: &'a str, word: &str) -> Option<&'a str> {
    text.char_indices().find_map(|(start, _)| {
        let rest = &text[start..];
        let len = prefix_len_ignoring_case(rest, word)?;
        let before = text[..start].chars().next_back();
        let after = rest[len..].chars().next();
        let is_whole = ![before, after]
            .iter()
            .flatten()
            .any(|c| c.is_alphanumeric());
        is_whole.then(|| &rest[..len])
    })
}

/// The byte length of the part of `text` that matches all of `prefix`.
fn prefix_len_ignoring_case(text: &str, prefix: &str) -> Option<usize> {
    let mut expected = prefix.chars().flat_map(char::to_lowercase).peekable();
    for (index, c) in text.char_indices() {
        if expected.peek().is_none() {
            return Some(index);
        }
        for lower in c.to_lowercase() {
            if expected.next() != Some(lower) {
                return None;
            }
        }
    }
    expected.peek().is_none().then_some(text.len())
}
