use eitan_core::queue;
use tauri::{
    AppHandle, Manager, Wry,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};

use crate::{
    scheduler,
    state::AppState,
    windows::{self, Screen},
};

const TRAY_ID: &str = "main";

/// The menu items whose text changes.
struct TrayItems {
    review: MenuItem<Wry>,
    snooze: MenuItem<Wry>,
}

pub fn init(app: &AppHandle) -> tauri::Result<()> {
    let item = |id, text| MenuItem::with_id(app, id, text, true, None::<&str>);
    let items = TrayItems {
        review: item("review", "今すぐ復習")?,
        snooze: item("snooze", "1 時間休止")?,
    };
    let menu = Menu::with_items(
        app,
        &[
            &items.review,
            &item("add", "単語を登録")?,
            &item("list", "カード一覧")?,
            &item("settings", "設定")?,
            &PredefinedMenuItem::separator(app)?,
            &items.snooze,
            &item("quit", "終了")?,
        ],
    )?;
    app.manage(items);

    let mut tray = TrayIconBuilder::with_id(TRAY_ID)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .tooltip("eitan")
        .on_menu_event(|app, event| match event.id().as_ref() {
            "review" => windows::show(app, Screen::Quiz),
            "add" => windows::show(app, Screen::Add),
            "list" => windows::show(app, Screen::List),
            "settings" => windows::show(app, Screen::Settings),
            "snooze" => {
                let app = app.clone();
                tauri::async_runtime::spawn_blocking(move || {
                    if let Err(error) = scheduler::toggle_snooze(&app) {
                        log::error!("cannot change the pause: {error}");
                    }
                    refresh(&app);
                });
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| match event {
            TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } => windows::show(tray.app_handle(), Screen::Quiz),
            TrayIconEvent::Enter { .. } => refresh_later(tray.app_handle()),
            _ => {}
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    refresh_later(app);
    Ok(())
}

/// Like [`refresh`], but safe to call on the main thread.
pub fn refresh_later(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || refresh(&app));
}

/// Updates the numbers and labels. Waits for the main thread, so do not call it from there.
pub fn refresh(app: &AppHandle) {
    if let Err(error) = try_refresh(app) {
        log::error!("cannot update the tray: {error}");
    }
}

fn try_refresh(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let state = app.state::<AppState>();
    let remaining = state
        .with_db(|conn, clock| queue::due_summary(conn, clock))?
        .remaining_today;
    let snoozed = scheduler::is_snoozed(&state)?;

    let items = app.state::<TrayItems>();
    items
        .review
        .set_text(format!("今すぐ復習(残り {remaining} 件)"))?;
    items.snooze.set_text(if snoozed {
        "休止を解除"
    } else {
        "1 時間休止"
    })?;
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let paused = if snoozed { "(休止中)" } else { "" };
        tray.set_tooltip(Some(format!("eitan: 今日の残り {remaining} 件{paused}")))?;
    }
    Ok(())
}
