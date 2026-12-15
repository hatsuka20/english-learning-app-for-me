/// Whether Windows would show notifications now. False while a full-screen app, a game or a
/// presentation is running.
#[cfg(windows)]
pub fn accepts_notifications() -> bool {
    use windows::Win32::UI::Shell::{QUNS_ACCEPTS_NOTIFICATIONS, SHQueryUserNotificationState};

    // SAFETY: the function has no preconditions.
    match unsafe { SHQueryUserNotificationState() } {
        Ok(state) => state == QUNS_ACCEPTS_NOTIFICATIONS,
        Err(error) => {
            log::warn!("cannot query the notification state: {error}");
            true
        }
    }
}

#[cfg(not(windows))]
pub fn accepts_notifications() -> bool {
    true
}
