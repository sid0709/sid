#[cfg(target_os = "windows")]
use std::collections::HashMap;
use std::io;

#[cfg(target_os = "windows")]
use engine_cef::CapturePolicy;
use gpui::App;
#[cfg(target_os = "windows")]
use gpui::{Window, WindowId};

use super::RuntimeSettings;

#[cfg(target_os = "macos")]
pub(crate) fn set_excluded(exclude: bool, cx: &mut App) -> io::Result<()> {
    engine_cef::set_window_capture_excluded(exclude)?;
    cx.global_mut::<RuntimeSettings>()
        .set_capture_excluded(exclude);
    cx.defer(|cx| {
        for handle in cx.windows() {
            if let Some(handle) = handle.downcast::<crate::window::BrowserWindow>() {
                let _ = handle.update(cx, |browser, _, cx| browser.refresh_capture_settings(cx));
            }
        }
    });
    Ok(())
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

#[cfg(target_os = "windows")]
pub(crate) fn set_excluded(exclude: bool, cx: &mut App) -> io::Result<()> {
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
        return result;
    }
    cx.global_mut::<RuntimeSettings>()
        .set_capture_excluded(exclude);
    cx.refresh_windows();
    Ok(())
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
        let handle =
            raw_window_handle::HasWindowHandle::window_handle(window).map_err(io::Error::other)?;
        self.0.entry(id).or_default().apply(handle, exclude)?;
        if !exclude {
            self.0.remove(&id);
        }
        Ok(())
    }
}
