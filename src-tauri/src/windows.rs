use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

/// A screen, identified by the URL hash that `src/App.tsx` routes on.
#[derive(Debug, Clone, Copy)]
pub enum Screen {
    Quiz,
    Add,
    List,
    Settings,
}

impl Screen {
    fn hash(self) -> &'static str {
        match self {
            Self::Quiz => "quiz",
            Self::Add => "add",
            Self::List => "list",
            Self::Settings => "settings",
        }
    }
}

/// Opens the window for a screen, or brings an existing one to the front.
pub fn show(app: &AppHandle, screen: Screen) {
    let app = app.clone();
    // Creating a window inside an event handler deadlocks on Windows.
    tauri::async_runtime::spawn(async move {
        if let Err(error) = open_or_focus(&app, screen) {
            eprintln!("cannot show {screen:?}: {error}");
        }
    });
}

fn open_or_focus(app: &AppHandle, screen: Screen) -> tauri::Result<()> {
    let label = match screen {
        Screen::Quiz => "quiz",
        Screen::Add | Screen::List | Screen::Settings => "main",
    };
    let Some(window) = app.get_webview_window(label) else {
        return open(app, label, screen).map(drop);
    };
    if !matches!(screen, Screen::Quiz) {
        window.eval(format!("location.hash = '{}'", screen.hash()))?;
    }
    window.unminimize()?;
    window.show()?;
    window.set_focus()
}

fn open(app: &AppHandle, label: &str, screen: Screen) -> tauri::Result<WebviewWindow> {
    let url = WebviewUrl::App(format!("index.html#{}", screen.hash()).into());
    let window = WebviewWindowBuilder::new(app, label, url);
    match screen {
        Screen::Quiz => window
            .title("eitan - 復習")
            .inner_size(440.0, 480.0)
            .min_inner_size(360.0, 360.0),
        _ => window
            .title("eitan")
            .inner_size(900.0, 760.0)
            .min_inner_size(480.0, 400.0),
    }
    .center()
    .build()
}
