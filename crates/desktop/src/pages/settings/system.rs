use super::{PageSnapshot, controls::*};

pub(super) fn system(snap: &PageSnapshot) -> String {
    let folder = if snap.guest {
        String::new()
    } else {
        row(
            "Sid’s folder",
            &snap.profile_path,
            &submit("reveal-profile", "open", "system", "Show folder"),
        )
    };
    // GPUI on Linux ends its event loop with the last window, so Sid cannot stay open there.
    let background = if cfg!(any(target_os = "macos", target_os = "windows")) && !snap.guest {
        let mut detail = String::from("Keep Sid running after closing the last window.");
        if cfg!(target_os = "windows") {
            detail.push_str(" Start Sid again to open a window.");
        }
        if snap.policy.policy.background_apps.is_some() {
            detail.push_str(" Set by your organization.");
        }
        row(
            "Continue running background apps when Sid is closed",
            &detail,
            &switch(
                "background-apps",
                "system",
                "Keep Sid running",
                snap.background_apps,
            ),
        )
    } else {
        String::new()
    };
    let log = if snap.guest {
        String::new()
    } else {
        row(
            "Chromium’s log",
            "Errors recorded by the engine.",
            &submit("reveal-engine-log", "open", "system", "Show in folder"),
        )
    };
    let extensions = if snap.guest {
        String::new()
    } else {
        card(&row(
            "Keyboard shortcuts for extensions",
            "Manage each extension’s shortcuts in this profile.",
            &submit("open-extensions", "shortcuts", "system", "Open"),
        ))
    };
    let graphics = if snap.guest {
        String::new()
    } else {
        let (enabled, requires_restart) = snap.graphics;
        row(
            "Use graphics acceleration when available",
            if requires_restart {
                "Restart Sid to apply this change."
            } else {
                "Applies to Chromium across all profiles."
            },
            &switch(
                "graphics-acceleration",
                "system",
                "Graphics acceleration",
                enabled,
            ),
        )
    };
    extensions
        + &card(
            &[
                background,
                graphics,
                row(
                    "Open your computer’s proxy settings",
                    if cfg!(target_os = "macos") {
                        "The Mac's Network settings. A profile's own proxy is set in Profiles."
                    } else {
                        "The computer's network settings. A profile's own proxy is set in Profiles."
                    },
                    &submit("network-settings", "open", "system", "Open system settings"),
                ),
                folder,
                log,
                row_link(
                    "System information",
                    "View this build and profile.",
                    "sid://settings/system/information",
                ),
                row_link(
                    "Graphics",
                    "View rendering information.",
                    "sid://settings/system/gpu",
                ),
                row_link(
                    "Sandbox",
                    "View process isolation information.",
                    "sid://settings/system/sandbox",
                ),
            ]
            .concat(),
        )
}

pub(super) fn reset() -> String {
    let confirmation = if cfg!(target_os = "macos") {
        "Restore the browser preferences for this profile and turn off Stealth mode for all Sid windows?"
    } else {
        "Restore the browser preferences for this profile?"
    };
    card(&row(
        "Restore settings to their original defaults",
        "Restore appearance, search, startup, downloads and site permissions. Bookmarks and history are kept.",
        &confirm(
            "reset",
            "confirm",
            "reset",
            "Reset settings",
            confirmation,
        ),
    ))
}
