use std::{collections::HashMap, io};

use engine_cef::CapturePolicy;
use gpui::{App, Window, WindowId};

use super::RuntimeSettings;

#[derive(Default)]
pub(super) struct CaptureWindows(HashMap<WindowId, CapturePolicy>);

pub(super) fn apply_new_window(window: &Window, cx: &mut App) {
    let runtime = cx.global_mut::<RuntimeSettings>();
    let exclude = runtime.preferences().exclude_from_capture;
    if exclude && let Err(error) = runtime.capture.apply(window, true) {
        eprintln!("Sid: could not set window capture preference: {error}");
    }
}

pub(crate) fn set_excluded(exclude: bool, cx: &mut App) -> io::Result<()> {
    let previous = cx.global::<RuntimeSettings>().preferences().exclude_from_capture;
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
    cx.global_mut::<RuntimeSettings>().set_capture_excluded(exclude);
    cx.refresh_windows();
    Ok(())
}

fn set_windows(exclude: bool, windows: &[gpui::AnyWindowHandle], cx: &mut App) -> io::Result<()> {
    let mut result = Ok(());
    for handle in windows {
        if let Ok(Err(error)) = handle.update(cx, |_, window, cx| {
            cx.global_mut::<RuntimeSettings>().capture.apply(window, exclude)
        }) {
            result = Err(error);
        }
    }
    result
}

impl CaptureWindows {
    fn apply(&mut self, window: &Window, exclude: bool) -> io::Result<()> {
        let id = window.window_handle().window_id();
        if !exclude && !self.0.contains_key(&id) {
            return Ok(());
        }
        let handle = raw_window_handle::HasWindowHandle::window_handle(window).map_err(io::Error::other)?;
        self.0.entry(id).or_default().apply(handle, exclude)?;
        if !exclude {
            self.0.remove(&id);
        }
        Ok(())
    }
}
