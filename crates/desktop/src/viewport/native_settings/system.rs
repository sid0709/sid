//! Settings > System and Default Browser in GPUI. System: Sid in the background, graphics, the
//! computer's proxy, Sid's folder and log, and the pages that describe this build. Default
//! Browser: whether Sid opens other apps' links, and the bar that offers it. Their rows, words and
//! changes are the page's (`pages/settings/system.rs`, `browsing.rs`).

use gpui::{AnyElement, Context, prelude::*};

use super::{
    Look,
    parts::{card, link_row, row},
    wire::{button_row, go, set, switch_row},
};
use crate::{locale::t, pages::PageSnapshot, window::BrowserWindow};

pub(super) fn system(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    let mut cards = Vec::new();
    if !snap.guest {
        cards.push(
            card(
                look.tk,
                vec![button_row(
                    look,
                    "system-extension-shortcuts",
                    (
                        "Keyboard shortcuts for extensions",
                        Some(t("Manage each extension’s shortcuts in this profile.").into()),
                    ),
                    "Open",
                    set(cx, "open-extensions", "shortcuts"),
                )],
            )
            .into_any_element(),
        );
    }
    let mut rows = Vec::new();
    if !snap.guest {
        // On Windows and Linux Sid keeps a hidden window and an icon in the notification area to
        // get back in (`app/tray.rs`).
        let mut detail = vec![t("Keep Sid running after closing the last window.")];
        if cfg!(any(target_os = "windows", target_os = "linux")) {
            detail.push(t(
                "Open a window again from Sid’s icon in the notification area.",
            ));
        }
        if cfg!(target_os = "linux") {
            detail.push(t(
                "Needs a desktop that shows notification-area icons. Without one, closing the last window quits Sid.",
            ));
        }
        if snap.policy.policy.background_apps.is_some() {
            detail.push(t("Set by your organization."));
        }
        rows.push(switch_row(
            look,
            cx,
            "background-apps",
            (
                "Continue running background apps when Sid is closed",
                Some(detail.join(" ").into()),
            ),
            snap.background_apps,
        ));
        let (enabled, requires_restart) = snap.graphics;
        let graphics = if requires_restart {
            t("Restart Sid to apply this change.")
        } else {
            t("Applies to Chromium across all profiles.")
        };
        rows.push(switch_row(
            look,
            cx,
            "graphics-acceleration",
            (
                "Use graphics acceleration when available",
                Some(graphics.into()),
            ),
            enabled,
        ));
    }
    let proxy = if cfg!(target_os = "macos") {
        t("The Mac's Network settings. A profile's own proxy is set in Profiles.")
    } else {
        t("The computer's network settings. A profile's own proxy is set in Profiles.")
    };
    rows.push(button_row(
        look,
        "system-proxy",
        ("Open your computer’s proxy settings", Some(proxy.into())),
        "Open system settings",
        set(cx, "network-settings", "open"),
    ));
    if !snap.guest {
        rows.push(button_row(
            look,
            "system-folder",
            ("Sid’s folder", Some(snap.profile_path.clone().into())),
            "Show folder",
            set(cx, "reveal-profile", "open"),
        ));
        rows.push(button_row(
            look,
            "system-log",
            (
                "Chromium’s log",
                Some(t("Errors recorded by the engine.").into()),
            ),
            "Show in folder",
            set(cx, "reveal-engine-log", "open"),
        ));
    }
    for (id, label, detail, address) in [
        (
            "system-information",
            t("System information"),
            t("View this build and profile."),
            "sid://settings/system/information",
        ),
        (
            "system-gpu",
            t("Graphics"),
            t("View rendering information."),
            "sid://settings/system/gpu",
        ),
        (
            "system-sandbox",
            t("Sandbox"),
            t("View process isolation information."),
            "sid://settings/system/sandbox",
        ),
    ] {
        rows.push(link_row(
            look.tk,
            look.medium,
            id,
            (label.into(), Some(detail.into())),
            None,
            go(cx, address),
        ));
    }
    cards.push(card(look.tk, rows).into_any_element());
    cards
}

pub(super) fn default_browser(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    let status = snap.default_browser;
    let heading = match status {
        Some(true) => "Sid is your default browser",
        Some(false) => "Sid isn’t your default browser",
        None => "Default web browser",
    };
    let detail = Some(t("Choose which browser opens links from other apps.").into());
    // Nothing to offer in a guest window, or once Sid is the default.
    if snap.guest || status == Some(true) {
        let entry = row(look.tk, look.medium, t(heading), detail, Vec::new());
        return vec![card(look.tk, vec![entry]).into_any_element()];
    }
    let rows = vec![
        button_row(
            look,
            "default-browser-make",
            (heading, detail),
            "Make Default",
            set(cx, "default-browser", "open"),
        ),
        switch_row(
            look,
            cx,
            "default-browser-ask",
            (
                "Ask at launch",
                Some(
                    t("A bar offers to make Sid the default browser when you open a window.")
                        .into(),
                ),
            ),
            !snap.preferences.default_browser_dismissed,
        ),
    ];
    vec![card(look.tk, rows).into_any_element()]
}
