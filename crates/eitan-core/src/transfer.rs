//! Export to and import from a JSON file, to move the data or keep a copy by hand.
//!
//! The file holds the cards with their tags, wrong choices, scheduling state and review history,
//! and every tag. Settings stay out: they belong to the machine.

use chrono::NaiveDate;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::{
    Error, Result,
    card::{self, CardKind, Origin},
    clock::{self, Clock},
    db,
    quiz::QuizType,
};

const FORMAT: &str = "eitan";
const VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ImportSummary {
    pub added: usize,
    /// Cards whose English text is already in the database. They are left as they are.
    pub skipped: usize,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Export {
    format: String,
    version: u32,
    #[serde(default)]
    exported_at: String,
    tags: Vec<Tag>,
    cards: Vec<Card>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Tag {
    name: String,
    kind: TagKind,
    created_at: String,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum TagKind {
    Source,
    Topic,
}

db::sql_text_enum!(TagKind { Source => "source", Topic => "topic" });

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Card {
    kind: CardKind,
    english: String,
    japanese: String,
    context: Option<String>,
    cloze_target: Option<String>,
    note: Option<String>,
    origin: Origin,
    suspended: bool,
    created_at: String,
    updated_at: String,
    tags: Vec<String>,
    distractors_ja: Vec<String>,
    distractors_en: Vec<String>,
    srs: Srs,
    reviews: Vec<Review>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Srs {
    stability: Option<f64>,
    difficulty: Option<f64>,
    stability_fast: Option<f64>,
    due_date: NaiveDate,
    last_review_date: Option<NaiveDate>,
    reps: u32,
    lapses: u32,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Review {
    reviewed_at: String,
    study_date: NaiveDate,
    quiz_type: QuizType,
    /// 1 = Again, 3 = Good, 4 = Easy, as in the database.
    rating: u8,
    correct: bool,
    counted: bool,
    elapsed_ms: Option<i64>,
    interval_days: Option<i64>,
}

/// The whole database as pretty-printed JSON, in a stable order.
pub fn export(conn: &Connection, clock: &dyn Clock) -> Result<String> {
    let tags = conn
        .prepare("SELECT name, kind, created_at FROM tags ORDER BY name")?
        .query_map([], |row| {
            Ok(Tag {
                name: row.get(0)?,
                kind: row.get(1)?,
                created_at: row.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;

    let mut cards = vec![];
    let mut stmt = conn.prepare(
        "SELECT c.id, c.kind, c.english, c.japanese, c.context, c.cloze_target, c.note, c.origin,
                c.suspended, c.created_at, c.updated_at,
                s.stability, s.difficulty, s.stability_fast, s.due_date, s.last_review_date,
                s.reps, s.lapses
         FROM cards c JOIN srs_state s ON s.card_id = c.id
         ORDER BY c.created_at, c.id",
    )?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        let id: i64 = row.get(0)?;
        cards.push(Card {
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
            srs: Srs {
                stability: row.get(11)?,
                difficulty: row.get(12)?,
                stability_fast: row.get(13)?,
                due_date: row.get(14)?,
                last_review_date: row.get(15)?,
                reps: row.get(16)?,
                lapses: row.get(17)?,
            },
            tags: crate::tag::names_of_card(conn, id)?,
            distractors_ja: texts(conn, id, "ja")?,
            distractors_en: texts(conn, id, "en")?,
            reviews: reviews(conn, id)?,
        });
    }

    let export = Export {
        format: FORMAT.into(),
        version: VERSION,
        exported_at: clock::timestamp(clock.now()),
        tags,
        cards,
    };
    Ok(serde_json::to_string_pretty(&export)?)
}

/// Adds the cards of an export. All or nothing: a file with any problem writes nothing.
pub fn import(conn: &mut Connection, json: &str) -> Result<ImportSummary> {
    let export: Export = serde_json::from_str(json)
        .map_err(|error| Error::Invalid(format!("not an eitan export: {error}")))?;
    if export.format != FORMAT {
        return Err(Error::Invalid(format!(
            "not an eitan export: {:?}",
            export.format
        )));
    }
    if export.version != VERSION {
        return Err(Error::Invalid(format!(
            "export version {} is not supported",
            export.version
        )));
    }

    let tx = db::write_tx(conn)?;
    for tag in &export.tags {
        let name = card::required(&tag.name, "tag name")?;
        tx.execute(
            "INSERT INTO tags (name, kind, created_at) VALUES (?1, ?2, ?3)
             ON CONFLICT (name) DO NOTHING",
            (name, tag.kind, &tag.created_at),
        )?;
    }
    let mut summary = ImportSummary {
        added: 0,
        skipped: 0,
    };
    for card in &export.cards {
        let english = card::required(&card.english, "english")?;
        let japanese = card::required(&card.japanese, "japanese")?;
        if card::find_by_english(&tx, english)?.is_some() {
            summary.skipped += 1;
            continue;
        }
        insert_card(&tx, card, english, japanese)?;
        summary.added += 1;
    }
    tx.commit()?;
    Ok(summary)
}

fn insert_card(conn: &Connection, card: &Card, english: &str, japanese: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO cards (kind, english, english_norm, japanese, context, cloze_target, note,
                            origin, suspended, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        (
            card.kind,
            english,
            card::normalize(english),
            japanese,
            &card.context,
            &card.cloze_target,
            &card.note,
            card.origin,
            card.suspended,
            &card.created_at,
            &card.updated_at,
        ),
    )?;
    let id = conn.last_insert_rowid();
    let srs = &card.srs;
    conn.execute(
        "INSERT INTO srs_state (card_id, stability, difficulty, stability_fast, due_date,
                                last_review_date, reps, lapses)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        (
            id,
            srs.stability,
            srs.difficulty,
            srs.stability_fast,
            srs.due_date,
            srs.last_review_date,
            srs.reps,
            srs.lapses,
        ),
    )?;
    for name in &card.tags {
        let name = card::required(name, "tag name")?;
        // A tag missing from the list of tags still comes along with its card.
        conn.execute(
            "INSERT INTO tags (name, created_at) VALUES (?1, ?2) ON CONFLICT (name) DO NOTHING",
            (name, &card.created_at),
        )?;
        conn.execute(
            "INSERT OR IGNORE INTO card_tags (card_id, tag_id)
             SELECT ?1, id FROM tags WHERE name = ?2",
            (id, name),
        )?;
    }
    for (lang, texts) in [("ja", &card.distractors_ja), ("en", &card.distractors_en)] {
        for text in texts {
            conn.execute(
                "INSERT INTO distractors (card_id, lang, text) VALUES (?1, ?2, ?3)",
                (id, lang, text),
            )?;
        }
    }
    for review in &card.reviews {
        if ![1, 3, 4].contains(&review.rating) {
            return Err(Error::Invalid(format!("unknown rating {}", review.rating)));
        }
        conn.execute(
            "INSERT INTO review_logs (card_id, reviewed_at, study_date, quiz_type, rating, correct,
                                     counted, elapsed_ms, interval_days)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            (
                id,
                &review.reviewed_at,
                review.study_date,
                review.quiz_type,
                review.rating,
                review.correct,
                review.counted,
                review.elapsed_ms,
                review.interval_days,
            ),
        )?;
    }
    Ok(())
}

fn texts(conn: &Connection, card_id: i64, lang: &str) -> Result<Vec<String>> {
    let mut stmt = conn.prepare_cached(
        "SELECT text FROM distractors WHERE card_id = ?1 AND lang = ?2 ORDER BY id",
    )?;
    let texts = stmt.query_map((card_id, lang), |row| row.get(0))?;
    Ok(texts.collect::<rusqlite::Result<_>>()?)
}

fn reviews(conn: &Connection, card_id: i64) -> Result<Vec<Review>> {
    let mut stmt = conn.prepare_cached(
        "SELECT reviewed_at, study_date, quiz_type, rating, correct, counted, elapsed_ms,
                interval_days
         FROM review_logs WHERE card_id = ?1 ORDER BY reviewed_at, id",
    )?;
    let reviews = stmt.query_map([card_id], |row| {
        Ok(Review {
            reviewed_at: row.get(0)?,
            study_date: row.get(1)?,
            quiz_type: row.get(2)?,
            rating: row.get(3)?,
            correct: row.get(4)?,
            counted: row.get(5)?,
            elapsed_ms: row.get(6)?,
            interval_days: row.get(7)?,
        })
    })?;
    Ok(reviews.collect::<rusqlite::Result<_>>()?)
}
