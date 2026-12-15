use tauri::{
    AppHandle,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};

use crate::windows::{self, Screen};

pub fn init(app: &AppHandle) -> tauri::Result<()> {
    let item = |id, text| MenuItem::with_id(app, id, text, true, None::<&str>);
    let menu = Menu::with_items(
        app,
        &[
            &item("review", "今すぐ復習")?,
            &item("add", "単語を登録")?,
            &item("list", "カード一覧")?,
            &item("settings", "設定")?,
            &PredefinedMenuItem::separator(app)?,
            &item("quit", "終了")?,
        ],
    )?;

    let mut tray = TrayIconBuilder::new()
        .menu(&menu)
        .show_menu_on_left_click(false)
        .tooltip("eitan")
        .on_menu_event(|app, event| match event.id().as_ref() {
            "review" => windows::show(app, Screen::Quiz),
            "add" => windows::show(app, Screen::Add),
            "list" => windows::show(app, Screen::List),
            "settings" => windows::show(app, Screen::Settings),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                windows::show(tray.app_handle(), Screen::Quiz);
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}
