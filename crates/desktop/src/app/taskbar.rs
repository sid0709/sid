//! The progress bar on a window's taskbar button while files download, on Windows. It adds up the
//! downloads under way: green while they receive, yellow when the person paused them all, and a
//! moving bar when one does not know its size yet. It is clear when nothing downloads.
#![cfg_attr(not(target_os = "windows"), allow(dead_code))]

use engine_cef::DownloadProgress;
use platform_windows::taskbar::Progress;

/// What the taskbar button should show for the downloads in `downloads`.
fn progress(downloads: DownloadProgress) -> Progress {
    if downloads.active == 0 {
        return Progress::Hidden;
    }
    // A bar needs every size; one download of unknown size makes it a moving one.
    if downloads.unknown > 0 {
        return Progress::Indeterminate;
    }
    let completed = u64::from(downloads.percent_sum);
    let total = u64::from(downloads.active) * 100;
    if downloads.paused == downloads.active {
        Progress::Paused { completed, total }
    } else {
        Progress::Normal { completed, total }
    }
}

/// Shows the downloads on the window's taskbar button. Asking again for what the button already
/// shows costs nothing, so this is called on every poll of the window.
#[cfg(target_os = "windows")]
pub(crate) fn update(window: &gpui::Window, downloads: DownloadProgress) {
    let Ok(handle) = super::hwnd::of(window) else {
        return;
    };
    // The button may not exist yet or the window may be going: asking again on the next poll is
    // all there is to do.
    let _ = platform_windows::taskbar::set_progress(handle, progress(downloads));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn downloads(active: u32, paused: u32, unknown: u32, percent_sum: u32) -> DownloadProgress {
        DownloadProgress {
            active,
            paused,
            unknown,
            percent_sum,
        }
    }

    #[test]
    fn nothing_downloading_clears_the_bar() {
        assert_eq!(progress(DownloadProgress::default()), Progress::Hidden);
    }

    #[test]
    fn known_sizes_make_one_bar_for_all_of_them() {
        // One at 50 percent and one at 100: three quarters of the two files.
        assert_eq!(
            progress(downloads(2, 0, 0, 150)),
            Progress::Normal {
                completed: 150,
                total: 200
            }
        );
    }

    #[test]
    fn an_unknown_size_makes_a_moving_bar() {
        assert_eq!(progress(downloads(2, 0, 1, 40)), Progress::Indeterminate);
    }

    #[test]
    fn a_bar_is_yellow_only_when_every_download_is_paused() {
        assert!(matches!(
            progress(downloads(2, 2, 0, 80)),
            Progress::Paused { .. }
        ));
        assert!(matches!(
            progress(downloads(2, 1, 0, 80)),
            Progress::Normal { .. }
        ));
    }
}
