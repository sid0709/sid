//! Ends Sid's process when its own shutdown does not.

use std::time::Duration;

/// Ends this process if it is still running `limit` from now: a shutdown that hangs would keep
/// Sid from being opened again. Call it once the shutdown has begun; there is no way back.
pub fn end_process_after(limit: Duration) {
    #[cfg(windows)]
    std::thread::spawn(move || {
        use windows::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};
        std::thread::sleep(limit);
        // SAFETY: the pseudo handle of this process, which needs no closing; nothing of the
        // process runs afterwards.
        let _ = unsafe { TerminateProcess(GetCurrentProcess(), 0) };
    });
    #[cfg(not(windows))]
    let _ = limit;
}
