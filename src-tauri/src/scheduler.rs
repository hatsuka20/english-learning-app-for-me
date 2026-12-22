//! Decides once a minute whether to open the quiz popup. The rules are in `eitan_core::popup`.

use std::time::Duration;

use chrono::TimeDelta;
use eitan_core::{
    Result,
    popup::{self, PopupContext},
    queue, settings,
};
use tauri::{AppHandle, Manager};

use crate::{fullscreen, state::AppState, tray, windows};

const TICK: Duration = Duration::from_secs(60);
const SNOOZE: TimeDelta = TimeDelta::hours(1);

pub fn start(app: AppHandle) {
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(TICK);
            match should_popup(&app) {
                Ok(true) => windows::show_popup(&app),
                Ok(false) => {}
                Err(error) => log::error!("cannot check the review queue: {error}"),
            }
            // The study day may have changed, or the MCP server may have added cards.
            tray::refresh(&app);
            // The app may run for days, so a new day's copy is checked for here too.
            app.state::<AppState>().backup();
        }
    });
}

fn should_popup(app: &AppHandle) -> Result<bool> {
    let state = app.state::<AppState>();
    let times = *state.popup();
    state.with_db(|conn, clock| {
        let settings = settings::load(conn)?;
        let context = PopupContext {
            now: clock.now(),
            card_available: queue::next_card(conn, clock, &mut rand::rng())?.is_some(),
            last_closed_at: times.last_closed_at,
            snoozed_until: times.snoozed_until,
            accepts_notifications: !settings.pause_in_fullscreen
                || fullscreen::accepts_notifications(),
            quiz_open: windows::is_quiz_open(app),
        };
        Ok(popup::should_show(&context, &settings))
    })
}

/// Starts the waiting time until the next popup.
pub fn quiz_closed(app: &AppHandle) {
    let state = app.state::<AppState>();
    match state.now() {
        Ok(now) => state.popup().last_closed_at = Some(now),
        Err(error) => log::error!("cannot read the clock: {error}"),
    }
}

pub fn is_snoozed(state: &AppState) -> Result<bool> {
    let now = state.now()?;
    Ok(state.popup().snoozed_until.is_some_and(|until| now < until))
}

pub fn toggle_snooze(app: &AppHandle) -> Result<()> {
    let state = app.state::<AppState>();
    let snoozed_until = if is_snoozed(&state)? {
        None
    } else {
        Some(state.now()? + SNOOZE)
    };
    state.popup().snoozed_until = snoozed_until;
    Ok(())
}
