#[cfg(target_os = "windows")]
use std::collections::HashMap;
use std::io;

#[cfg(target_os = "windows")]
use engine_cef::CapturePolicy;
#[cfg(target_os = "windows")]
use gpui::Window;
use gpui::{App, WindowId};

use super::RuntimeSettings;

/// Hides the windows from capture, or shows them again. Returns how many windows people can see
/// stay visible to capture although they were to be hidden.
///
/// `origin` is the window whose Settings page asked. That page was drawn with the switch as it was
/// turned and stays as it is; the settings pages of the other windows are loaded again.
#[cfg(target_os = "macos")]
pub(crate) fn set_excluded(exclude: bool, origin: WindowId, cx: &mut App) -> io::Result<usize> {
    let kept = engine_cef::set_window_capture_excluded(exclude)?;
    cx.global_mut::<RuntimeSettings>()
        .set_capture_excluded(exclude);
    cx.defer(move |cx| {
        for handle in cx.windows() {
            if handle.window_id() == origin {
                continue;
            }
            if let Some(handle) = handle.downcast::<crate::window::BrowserWindow>() {
                let _ = handle.update(cx, |browser, _, cx| browser.refresh_capture_settings(cx));
            }
        }
    });
    Ok(kept)
}

/// What Settings says when the setting is on and some windows stay visible to capture: macOS
/// hides a window from capture once, and not again after it was shown. A window opened now is
/// hidden, and so is every window after Sid starts again.
#[cfg(any(target_os = "macos", test))]
pub(crate) fn kept_visible_message(count: usize) -> String {
    if count == 1 {
        crate::locale::t(
            "Stealth mode is on, but 1 window stays visible to screen capture, because macOS hides a window from capture only once. Open a new window and close the old one, or restart Sid.",
        )
        .to_owned()
    } else {
        crate::locale::phrase(
            "Stealth mode is on, but {} windows stay visible to screen capture, because macOS hides a window from capture only once. Open new windows and close the old ones, or restart Sid.",
            &[&count],
        )
    }
}

#[cfg(target_os = "windows")]
#[derive(Default)]
pub(super) struct CaptureWindows(HashMap<WindowId, CapturePolicy>);

#[cfg(target_os = "windows")]
pub(super) fn apply_new_window(window: &Window, cx: &mut App) {
    let runtime = cx.global_mut::<RuntimeSettings>();
    let exclude = runtime.preferences().exclude_from_capture;
    if exclude && let Err(error) = runtime.capture.apply(window, true) {
        eprintln!("Sid: could not set window capture preference: {error}");
    }
}

/// Hides the windows from capture, or shows them again. Returns how many windows people can see
/// stay visible to capture although they were to be hidden: none, here.
#[cfg(target_os = "windows")]
pub(crate) fn set_excluded(exclude: bool, cx: &mut App) -> io::Result<usize> {
    let previous = cx
        .global::<RuntimeSettings>()
        .preferences()
        .exclude_from_capture;
    let windows = cx.windows();
    cx.global_mut::<RuntimeSettings>()
        .capture
        .0
        .retain(|id, _| windows.iter().any(|window| window.window_id() == *id));
    let result = set_windows(exclude, &windows, cx);
    if result.is_err() {
        if let Err(error) = set_windows(previous, &windows, cx) {
            eprintln!("Sid: could not restore the window capture preference: {error}");
        }
        return result.map(|()| 0);
    }
    cx.global_mut::<RuntimeSettings>()
        .set_capture_excluded(exclude);
    cx.refresh_windows();
    Ok(0)
}

#[cfg(target_os = "windows")]
fn set_windows(exclude: bool, windows: &[gpui::AnyWindowHandle], cx: &mut App) -> io::Result<()> {
    let mut result = Ok(());
    for handle in windows {
        if let Ok(Err(error)) = handle.update(cx, |_, window, cx| {
            cx.global_mut::<RuntimeSettings>()
                .capture
                .apply(window, exclude)
        }) {
            result = Err(error);
        }
    }
    result
}

#[cfg(target_os = "windows")]
impl CaptureWindows {
    fn apply(&mut self, window: &Window, exclude: bool) -> io::Result<()> {
        let id = window.window_handle().window_id();
        if !exclude && !self.0.contains_key(&id) {
            return Ok(());
        }
        // `HandleError` has no `std::error::Error` here, so it cannot go through `io::Error::other`.
        let handle = raw_window_handle::HasWindowHandle::window_handle(window)
            .map_err(|error| io::Error::other(error.to_string()))?;
        self.0.entry(id).or_default().apply(handle, exclude)?;
        if !exclude {
            self.0.remove(&id);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::kept_visible_message;

    #[test]
    fn the_message_names_how_many_windows_stay_visible() {
        assert_eq!(
            kept_visible_message(1),
            "Stealth mode is on, but 1 window stays visible to screen capture, because macOS hides a window from capture only once. Open a new window and close the old one, or restart Sid."
        );
        assert_eq!(
            kept_visible_message(3),
            "Stealth mode is on, but 3 windows stay visible to screen capture, because macOS hides a window from capture only once. Open new windows and close the old ones, or restart Sid."
        );
    }
}
