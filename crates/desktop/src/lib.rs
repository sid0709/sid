mod address_bar;
mod app;
mod chrome;
mod icons;
mod keymap;
mod lively;
mod pages;
mod profile_picker;
mod sidebar;
mod toolbar;
mod viewport;
mod window;

use std::io;

#[cfg(not(target_os = "windows"))]
pub fn run() -> io::Result<u8> {
    app::run(engine_cef::Startup::detect()?)
}

#[cfg(target_os = "windows")]
pub fn run() -> io::Result<u8> {
    Err(io::Error::other(
        "Start the packaged SID.exe to enable the Chromium sandbox",
    ))
}

/// # Safety
/// CEF's bootstrap calls this entry point with its live sandbox broker.
#[cfg(target_os = "windows")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn RunWinMain(
    _instance: *mut std::ffi::c_void,
    _command_line: *mut u16,
    _show: i32,
    sandbox: *mut std::ffi::c_void,
    _version: *const std::ffi::c_void,
) -> i32 {
    // SAFETY: The CEF bootstrap owns the broker until this entry point returns.
    match unsafe { engine_cef::Startup::from_windows_bootstrap(sandbox) }.and_then(app::run) {
        Ok(code) => i32::from(code),
        Err(error) => {
            eprintln!("SID: {error}");
            1
        }
    }
}
