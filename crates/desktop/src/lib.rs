mod address_bar;
mod agent_settings;
mod app;
mod appearance;
mod chrome;
mod clock;
#[cfg(unix)]
mod control;
mod controls;
mod hint;
mod history_index;
mod icons;
mod keymap;
mod lively;
mod locale;
mod memory_size;
mod pages;
mod panic_log;
mod private_data;
mod profile_picker;
mod profile_transfer;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the agent's runs call it from the next change on")
)]
mod programs;
mod relative;
mod services;
mod shortcuts;
mod sidebar;
mod speech;
mod task_list;
mod toolbar;
mod update;
mod vault;
mod viewport;
mod window;

use std::io;

#[cfg(not(target_os = "windows"))]
pub fn run() -> io::Result<u8> {
    if let Some(code) = app::command_line::early_action() {
        return Ok(code);
    }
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
    if let Some(code) = app::command_line::early_action() {
        return i32::from(code);
    }
    // SAFETY: The CEF bootstrap owns the broker until this entry point returns.
    match unsafe { engine_cef::Startup::from_windows_bootstrap(sandbox) }.and_then(app::run) {
        Ok(code) => i32::from(code),
        Err(error) => {
            eprintln!("SID: {error}");
            1
        }
    }
}
