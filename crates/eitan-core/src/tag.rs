use rusqlite::Connection;
use serde::Serialize;

use crate::Result;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Tag {
    pub id: i64,
    pub name: String,
}

pub fn list(conn: &Connection) -> Result<Vec<Tag>> {
    let mut stmt = conn.prepare_cached("SELECT id, name FROM tags ORDER BY name")?;
    let tags = stmt.query_map([], |row| {
        Ok(Tag {
            id: row.get(0)?,
            name: row.get(1)?,
        })
    })?;
    Ok(tags.collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn names_of_card(conn: &Connection, card_id: i64) -> Result<Vec<String>> {
    let mut stmt = conn.prepare_cached(
        "SELECT t.name FROM card_tags ct JOIN tags t ON t.id = ct.tag_id
         WHERE ct.card_id = ?1 ORDER BY t.name",
    )?;
    let names = stmt.query_map([card_id], |row| row.get(0))?;
    Ok(names.collect::<rusqlite::Result<_>>()?)
}

/// Replaces the tags of a card. Tag names are matched ignoring ASCII case.
pub(crate) fn set_for_card(
    conn: &Connection,
    card_id: i64,
    names: &[String],
    created_at: &str,
) -> Result<()> {
    conn.execute("DELETE FROM card_tags WHERE card_id = ?1", [card_id])?;
    for name in names {
        conn.execute(
            "INSERT INTO tags (name, created_at) VALUES (?1, ?2) ON CONFLICT (name) DO NOTHING",
            (name, created_at),
        )?;
        conn.execute(
            "INSERT OR IGNORE INTO card_tags (card_id, tag_id)
             SELECT ?1, id FROM tags WHERE name = ?2",
            (card_id, name),
        )?;
    }
    Ok(())
}
