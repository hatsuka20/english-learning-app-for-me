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
    transfer::{self, ImportSummary},
};
use serde::Serialize;
use tauri::{AppHandle, State, WebviewWindow};
use tauri_plugin_dialog::DialogExt;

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

/// Asks where to save the export. The path written, or `None` if the user cancelled.
#[tauri::command(async)]
pub fn export_data(
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> CommandResult<Option<String>> {
    let today = state.now()?.date_naive();
    let Some(path) = window
        .dialog()
        .file()
        .set_parent(&window)
        .add_filter("eitan のデータ", &["json"])
        .set_file_name(format!("eitan-{today}.json"))
        .blocking_save_file()
    else {
        return Ok(None);
    };
    let path = path.into_path().map_err(file_error)?;
    let json = state.with_db(|conn, clock| transfer::export(conn, clock))?;
    std::fs::write(&path, json).map_err(file_error)?;
    Ok(Some(path.display().to_string()))
}

/// Asks for an export to add. `None` if the user cancelled.
#[tauri::command(async)]
pub fn import_data(
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> CommandResult<Option<ImportSummary>> {
    let Some(path) = window
        .dialog()
        .file()
        .set_parent(&window)
        .add_filter("eitan のデータ", &["json"])
        .blocking_pick_file()
    else {
        return Ok(None);
    };
    let json =
        std::fs::read_to_string(path.into_path().map_err(file_error)?).map_err(file_error)?;
    let summary = state
        .with_db(|conn, _| transfer::import(conn, &json))
        .map_err(|error| match error {
            Error::Invalid(detail) => CommandError {
                kind: "not_an_export",
                detail,
            },
            other => other.into(),
        })?;
    Ok(Some(summary))
}

fn file_error(error: impl std::fmt::Display) -> CommandError {
    CommandError {
        kind: "file",
        detail: error.to_string(),
    }
}
