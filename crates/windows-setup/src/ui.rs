//! The little setup shows: a progress window while it works, and plain message boxes.

use std::sync::atomic::{AtomicBool, Ordering};

use windows::Win32::Foundation::{HWND, LPARAM, S_FALSE, S_OK, WPARAM};
use windows::Win32::UI::Controls::{
    TASKDIALOG_NOTIFICATIONS, TASKDIALOGCONFIG, TDCBF_OK_BUTTON, TDF_CALLBACK_TIMER,
    TDF_SHOW_MARQUEE_PROGRESS_BAR, TDM_CLICK_BUTTON, TDM_ENABLE_BUTTON,
    TDM_SET_PROGRESS_BAR_MARQUEE, TDN_BUTTON_CLICKED, TDN_CREATED, TDN_TIMER, TaskDialogIndirect,
};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::WindowsAndMessaging::{
    IDOK, IDRETRY, IDYES, MB_ICONERROR, MB_ICONINFORMATION, MB_ICONQUESTION, MB_ICONWARNING, MB_OK,
    MB_RETRYCANCEL, MB_SETFOREGROUND, MB_YESNO, MESSAGEBOX_RESULT, MESSAGEBOX_STYLE, MessageBoxW,
    SendMessageW,
};
use windows::core::{HRESULT, PCWSTR};

const TITLE: &str = "Sid Setup";

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// Draw at the screen's own scale.
pub(crate) fn prepare() {
    // SAFETY: it takes a constant. An older Windows that refuses it draws scaled up.
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}

fn ask(text: &str, style: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
    let (text, title) = (wide(text), wide(TITLE));
    // SAFETY: both strings are NUL-terminated and outlive the call.
    unsafe {
        MessageBoxW(
            None,
            PCWSTR(text.as_ptr()),
            PCWSTR(title.as_ptr()),
            style | MB_SETFOREGROUND,
        )
    }
}

pub(crate) fn error(text: &str) {
    ask(text, MB_OK | MB_ICONERROR);
}

pub(crate) fn info(text: &str) {
    ask(text, MB_OK | MB_ICONINFORMATION);
}

pub(crate) fn retry(text: &str) -> bool {
    ask(text, MB_RETRYCANCEL | MB_ICONWARNING) == IDRETRY
}

pub(crate) fn confirm(text: &str) -> bool {
    ask(text, MB_YESNO | MB_ICONQUESTION) == IDYES
}

/// Marks the work finished however it ends, so that the window never waits for a thread that is gone.
struct Finished<'a>(&'a AtomicBool);

impl Drop for Finished<'_> {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Release);
    }
}

/// Runs `work` while a window with a moving bar says `text`.
pub(crate) fn while_working<T: Send>(
    text: &str,
    work: impl FnOnce() -> T + Send,
) -> Result<T, String> {
    let done = AtomicBool::new(false);
    std::thread::scope(|scope| {
        let working = scope.spawn(|| {
            let _finished = Finished(&done);
            work()
        });
        show_progress(text, &done);
        working
            .join()
            .map_err(|_| "Setup stopped unexpectedly.".to_owned())
    })
}

/// Returns once `done` is set, or at once when the window cannot be shown.
fn show_progress(text: &str, done: &AtomicBool) {
    let (title, text) = (wide(TITLE), wide(text));
    let config = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        dwFlags: TDF_SHOW_MARQUEE_PROGRESS_BAR | TDF_CALLBACK_TIMER,
        dwCommonButtons: TDCBF_OK_BUTTON,
        pszWindowTitle: PCWSTR(title.as_ptr()),
        pszMainInstruction: PCWSTR(text.as_ptr()),
        pfCallback: Some(on_progress),
        lpCallbackData: std::ptr::from_ref(done) as isize,
        ..Default::default()
    };
    // SAFETY: the config, its strings and the flag outlive the dialog, which this call runs to its end.
    let _ = unsafe { TaskDialogIndirect(&config, None, None, None) };
}

unsafe extern "system" fn on_progress(
    window: HWND,
    notification: TASKDIALOG_NOTIFICATIONS,
    _wparam: WPARAM,
    _lparam: LPARAM,
    data: isize,
) -> HRESULT {
    // SAFETY: `data` is the flag show_progress was given, which outlives the dialog.
    let done = unsafe { &*(data as *const AtomicBool) };
    let send = |message: i32, first: i32, second: isize| {
        // SAFETY: the window is the dialog that is calling, and these messages take numbers.
        unsafe {
            SendMessageW(
                window,
                message as u32,
                Some(WPARAM(first as usize)),
                Some(LPARAM(second)),
            );
        }
    };
    if notification == TDN_CREATED {
        send(TDM_SET_PROGRESS_BAR_MARQUEE.0, 1, 0);
        send(TDM_ENABLE_BUTTON.0, IDOK.0, 0);
    } else if notification == TDN_TIMER && done.load(Ordering::Acquire) {
        send(TDM_CLICK_BUTTON.0, IDOK.0, 0);
    } else if notification == TDN_BUTTON_CLICKED && !done.load(Ordering::Acquire) {
        // The window stays until the work is done.
        return S_FALSE;
    }
    S_OK
}
