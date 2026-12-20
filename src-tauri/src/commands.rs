//! Thin wrappers around `eitan-core`. Keep logic out of here.
//!
//! The commands are `async` so that database work stays off the main thread.

use eitan_core::{
    Error,
    card::{self, AddOutcome, Card, CardFilter, CardUpdate, NewCard},
    queue::{self, DueSummary, ReviewOutcome},
    quiz::{self, Quiz, QuizType},
    settings::{self, Settings},
    srs::Rating,
    tag::{self, Tag},
};
use serde::Serialize;
use tauri::{AppHandle, State};

use crate::{
    autostart,
    claude::{self, ClaudeSetup},
    shortcut,
    state::AppState,
};

/// What the screens need to choose a message. `detail` is for diagnosis, not for display.
#[derive(Debug, Serialize)]
pub struct CommandError {
    kind: &'static str,
    detail: String,
}

impl From<Error> for CommandError {
    fn from(error: Error) -> Self {
        Self {
            kind: match error {
                Error::CardNotFound(_) => "card_not_found",
                Error::DuplicateEnglish { .. } => "duplicate_english",
                Error::Invalid(_) => "invalid",
                _ => "internal",
            },
            detail: error.to_string(),
        }
    }
}

impl From<Box<dyn std::error::Error>> for CommandError {
    fn from(error: Box<dyn std::error::Error>) -> Self {
        Self {
            kind: "internal",
            detail: error.to_string(),
        }
    }
}

type CommandResult<T> = Result<T, CommandError>;

#[tauri::command(async)]
pub fn add_card(state: State<'_, AppState>, card: NewCard) -> CommandResult<AddOutcome> {
    Ok(state.with_db(|conn, clock| card::add(conn, clock, &card))?)
}

#[tauri::command(async)]
pub fn update_card(state: State<'_, AppState>, id: i64, update: CardUpdate) -> CommandResult<Card> {
    Ok(state.with_db(|conn, clock| card::update(conn, clock, id, &update))?)
}

#[tauri::command(async)]
pub fn delete_card(state: State<'_, AppState>, id: i64) -> CommandResult<()> {
    Ok(state.with_db(|conn, _| card::delete(conn, id))?)
}

#[tauri::command(async)]
pub fn get_card(state: State<'_, AppState>, id: i64) -> CommandResult<Card> {
    Ok(state.with_db(|conn, _| card::get(conn, id))?)
}

#[tauri::command(async)]
pub fn list_cards(state: State<'_, AppState>, filter: CardFilter) -> CommandResult<Vec<Card>> {
    Ok(state.with_db(|conn, _| card::list(conn, &filter))?)
}

#[tauri::command(async)]
pub fn list_tags(state: State<'_, AppState>) -> CommandResult<Vec<Tag>> {
    Ok(state.with_db(|conn, _| tag::list(conn))?)
}

#[tauri::command(async)]
pub fn next_quiz(state: State<'_, AppState>) -> CommandResult<Option<Quiz>> {
    Ok(state.with_db(|conn, clock| quiz::next(conn, clock, &mut rand::rng()))?)
}

#[tauri::command(async)]
pub fn submit_review(
    state: State<'_, AppState>,
    card_id: i64,
    quiz_type: QuizType,
    rating: Rating,
    elapsed_ms: Option<u32>,
) -> CommandResult<ReviewOutcome> {
    Ok(state.with_db(|conn, clock| {
        queue::submit_review(conn, clock, card_id, quiz_type, rating, elapsed_ms)
    })?)
}

#[tauri::command(async)]
pub fn due_summary(state: State<'_, AppState>) -> CommandResult<DueSummary> {
    Ok(state.with_db(|conn, clock| queue::due_summary(conn, clock))?)
}

#[tauri::command(async)]
pub fn get_settings(state: State<'_, AppState>) -> CommandResult<Settings> {
    Ok(state.with_db(|conn, _| settings::load(conn))?)
}

#[tauri::command(async)]
pub fn set_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: Settings,
) -> CommandResult<()> {
    // Checked first, so that invalid settings do not change the shortcut either.
    settings.validate()?;
    let old = state.with_db(|conn, _| settings::load(conn))?.shortcut;
    if settings.shortcut != old {
        shortcut::apply(&app, &settings.shortcut).map_err(|detail| {
            // Keep the old keys working when the new ones cannot be used.
            if let Err(error) = shortcut::apply(&app, &old) {
                log::error!("{error}");
            }
            CommandError {
                kind: "shortcut",
                detail,
            }
        })?;
    }
    Ok(state.with_db(|conn, _| settings::save(conn, &settings))?)
}

/// `None` if autostart is not available in this run.
#[tauri::command(async)]
pub fn get_autostart(app: AppHandle) -> CommandResult<Option<bool>> {
    Ok(autostart::is_enabled(&app)?)
}

#[tauri::command(async)]
pub fn set_autostart(app: AppHandle, enabled: bool) -> CommandResult<()> {
    Ok(autostart::set_enabled(&app, enabled)?)
}

#[tauri::command(async)]
pub fn get_claude_setup(app: AppHandle) -> ClaudeSetup {
    claude::setup(&app)
}

/// `index` is the position in [`ClaudeSetup`]'s list, so that the screen cannot name any path.
#[tauri::command(async)]
pub fn reveal_claude_config(index: usize) -> CommandResult<()> {
    Ok(claude::reveal_config(index)?)
}
