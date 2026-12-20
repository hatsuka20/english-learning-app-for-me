use tauri::{AppHandle, LogicalPosition, LogicalSize, Manager, WebviewUrl, WebviewWindowBuilder};

const MAIN: &str = "main";
pub const QUIZ: &str = "quiz";

const QUIZ_SIZE: LogicalSize<f64> = LogicalSize::new(420.0, 440.0);
const QUIZ_MARGIN: f64 = 12.0;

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

/// Opens the window for a screen, or brings an existing one to the front and switches it.
pub fn show(app: &AppHandle, screen: Screen) {
    let label = match screen {
        Screen::Quiz => QUIZ,
        Screen::Add | Screen::List | Screen::Settings => MAIN,
    };
    spawn(app, move |app| {
        if focus(app, label, Some(screen))? {
            return Ok(());
        }
        match screen {
            Screen::Quiz => open_quiz(app, screen.hash(), true),
            _ => open_main(app, screen),
        }
    });
}

/// Opens the add form with `english` filled in.
pub fn show_add(app: &AppHandle, english: &str) {
    let hash = format!("add/{}", encode(english));
    spawn(app, move |app| {
        if let Some(window) = app.get_webview_window(MAIN) {
            // The hash is encoded, so it cannot end the string.
            window.eval(format!("location.hash = '{hash}'"))?;
            window.unminimize()?;
            window.show()?;
            window.set_focus()?;
            return Ok(());
        }
        build_main(app, &hash)
    });
}

/// Like `encodeURIComponent`, but stricter: only letters, digits and `-_.~` stay as they are.
fn encode(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (byte as char).to_string()
            }
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

/// Brings the main window to the front as it is, or opens it.
pub fn show_main(app: &AppHandle) {
    spawn(app, |app| {
        if focus(app, MAIN, None)? {
            return Ok(());
        }
        open_main(app, Screen::Add)
    });
}

/// Opens the quiz without taking the focus from what the user is doing.
pub fn show_popup(app: &AppHandle) {
    spawn(app, |app| open_quiz(app, "quiz/popup", false));
}

pub fn is_quiz_open(app: &AppHandle) -> bool {
    app.get_webview_window(QUIZ).is_some()
}

/// Creating a window inside an event handler deadlocks on Windows, so do it elsewhere.
fn spawn(app: &AppHandle, f: impl FnOnce(&AppHandle) -> tauri::Result<()> + Send + 'static) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        if let Err(error) = f(&app) {
            log::error!("cannot show a window: {error}");
        }
    });
}

/// Returns false if the window does not exist.
fn focus(app: &AppHandle, label: &str, screen: Option<Screen>) -> tauri::Result<bool> {
    let Some(window) = app.get_webview_window(label) else {
        return Ok(false);
    };
    if let Some(screen) = screen {
        window.eval(format!("location.hash = '{}'", screen.hash()))?;
    }
    window.unminimize()?;
    window.show()?;
    window.set_focus()?;
    Ok(true)
}

fn url(hash: &str) -> WebviewUrl {
    WebviewUrl::App(format!("index.html#{hash}").into())
}

fn open_main(app: &AppHandle, screen: Screen) -> tauri::Result<()> {
    build_main(app, screen.hash())
}

fn build_main(app: &AppHandle, hash: &str) -> tauri::Result<()> {
    WebviewWindowBuilder::new(app, MAIN, url(hash))
        .title("eitan")
        .inner_size(900.0, 760.0)
        .min_inner_size(480.0, 400.0)
        .center()
        .build()?;
    Ok(())
}

fn open_quiz(app: &AppHandle, hash: &str, focused: bool) -> tauri::Result<()> {
    let mut window = WebviewWindowBuilder::new(app, QUIZ, url(hash))
        .title("eitan - 復習")
        .inner_size(QUIZ_SIZE.width, QUIZ_SIZE.height)
        .resizable(false)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(focused);
    if let Some(position) = bottom_right(app)? {
        window = window.position(position.x, position.y);
    }
    window.build()?;
    Ok(())
}

/// The corner of the primary monitor, above the taskbar. The positioner plugin would cover it.
fn bottom_right(app: &AppHandle) -> tauri::Result<Option<LogicalPosition<f64>>> {
    Ok(app.primary_monitor()?.map(|monitor| {
        let scale = monitor.scale_factor();
        let area = monitor.work_area();
        let origin = area.position.to_logical::<f64>(scale);
        let size = area.size.to_logical::<f64>(scale);
        LogicalPosition::new(
            origin.x + size.width - QUIZ_SIZE.width - QUIZ_MARGIN,
            origin.y + size.height - QUIZ_SIZE.height - QUIZ_MARGIN,
        )
    }))
}

#[cfg(test)]
mod tests {
    use super::encode;

    #[test]
    fn encode_leaves_nothing_that_could_end_a_string_or_a_hash() {
        assert_eq!(
            encode("it's a \\ \"test\"\n#1"),
            "it%27s%20a%20%5C%20%22test%22%0A%231"
        );
        assert_eq!(encode("はかない"), "%E3%81%AF%E3%81%8B%E3%81%AA%E3%81%84");
        assert_eq!(encode("give-up_1.0~"), "give-up_1.0~");
    }
}
