//! Settings > Sid Account in GPUI, in each of its states: for a guest, or turned off by the
//! organization; contacting the server or failed; signed in (the account, its devices, the tabs
//! sent to this one, and what syncs, with the tabs of other devices); finishing a sign-in or making
//! the account (`account/flows.rs`); or signed out, with the offer to sign in. Its rows, words and
//! changes are the page's (`pages/settings/account.rs`, `account_google.rs`, `account_sign_in.rs`).

mod flows;
mod sheets;

use account::{Collection, ErrorKind};
use browser_core::AccountPreferences;
use design_ui::Value;
use gpui::{AnyElement, Context, SharedString, prelude::*};

use super::{
    Look,
    parts::{button, card, group, link_row, plain, row, switch},
    wire::{button_row, chips_row, confirm_sheet, go, open_sheet, send, set},
};
use crate::{
    app::account::{Failure, View},
    locale::{phrase, t},
    pages::{PageSnapshot, settings_shared::device_time},
    window::BrowserWindow,
};

/// The questions before signing out here or everywhere, and before a device named after this is
/// removed.
const SIGN_OUT: &str = "account-sign-out";
const SIGN_OUT_ALL: &str = "account-sign-out-everywhere";
const REMOVE_DEVICE: &str = "account-remove-device:";

/// A group with one row that only says something.
fn said_group(look: &Look, title: &'static str, line: &'static str) -> AnyElement {
    group(look.tk, t(title), t(line), card(look.tk, Vec::new())).into_any_element()
}

pub(super) fn render(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    let (tk, medium) = (look.tk, look.medium);
    if snap.guest {
        return vec![said_group(
            look,
            "Sid Account",
            "Accounts are available in regular profile windows.",
        )];
    }
    if !snap.policy.policy.allows_sync() {
        return vec![said_group(
            look,
            "Sid Account",
            "Your organization has turned off account and sync.",
        )];
    }
    let view = snap.account.as_ref();
    let mut groups = Vec::new();
    let status = |words: SharedString| {
        group(
            tk,
            t("Account status"),
            "",
            card(tk, vec![row(tk, medium, words, None, Vec::new())]),
        )
        .into_any_element()
    };
    if let Some(error) = view.and_then(|view| view.error.as_ref()) {
        groups.push(status(failure(error)));
    }
    if view.is_some_and(|view| view.loading) {
        groups.push(status(t("Contacting the account service…").into()));
    }
    if let Some(view) = view.filter(|view| view.email.is_some()) {
        groups.extend(flows::deletion(view, look, cx));
        groups.extend(flows::requests(view, look, cx));
        groups.extend(signed_in(view, look, cx));
        groups.extend(received(view, look, cx));
        groups.extend(sync(view, &snap.preferences.account, look, cx));
    } else if let Some(pending) = view.and_then(|view| view.pending.as_ref()) {
        groups.push(flows::pending(
            pending,
            view.is_some_and(|view| view.password),
            look,
            cx,
        ));
    } else if let Some(signup) = view.and_then(|view| view.signup.as_ref()) {
        groups.push(flows::signup(signup, look, cx));
    } else {
        groups.push(sheets::signed_out(snap, look, cx));
    }
    groups
}

/// The account signed in: its address and server, signing out here or everywhere, the recovery
/// key, the password, the providers, deleting it; and its devices.
fn signed_in(view: &View, look: &Look, cx: &Context<BrowserWindow>) -> Vec<AnyElement> {
    let (tk, medium) = (look.tk, look.medium);
    // An account made with Google may have no address.
    let name: SharedString = match view.email.as_deref().filter(|email| !email.is_empty()) {
        Some(email) => email.to_owned().into(),
        None => t("Sid account").into(),
    };
    let sign_out = button(
        tk,
        medium,
        "account-sign-out",
        t("Sign out"),
        open_sheet(cx, SIGN_OUT),
    );
    let mut rows = vec![row(
        tk,
        medium,
        name,
        Some(view.server.clone().into()),
        vec![sign_out.into_any_element()],
    )];
    if view.pending_recovery {
        rows.push(button_row(
            look,
            "account-show-recovery",
            (
                "Recovery key",
                Some(t("Save this key before closing Sid.").into()),
            ),
            "Show recovery key",
            set(cx, "account-show-recovery", "show"),
        ));
    }
    if view.password {
        rows.push(button_row(
            look,
            "account-change-password",
            ("Account password", None),
            "Change password",
            open_sheet(cx, flows::CHANGE_PASSWORD),
        ));
    }
    rows.push(button_row(
        look,
        "account-sign-out-everywhere",
        ("All signed-in devices", None),
        "Sign out everywhere",
        open_sheet(cx, SIGN_OUT_ALL),
    ));
    rows.extend(flows::provider_rows(view, look, cx));
    if view.password {
        rows.push(button_row(
            look,
            "account-delete",
            ("Permanently delete your Sid account", None),
            "Delete account",
            open_sheet(cx, flows::DELETE_WITH_PASSWORD),
        ));
    }
    let mut devices = vec![button_row(
        look,
        "account-refresh-devices",
        ("Device list", None),
        "Refresh",
        set(cx, "account-refresh-devices", "refresh"),
    )];
    if view.devices.is_empty() {
        devices.push(row(
            tk,
            medium,
            t("No devices to show yet."),
            None,
            Vec::new(),
        ));
    }
    for (index, device) in view.devices.iter().enumerate() {
        let detail = phrase(
            "Last active {} · {}",
            &[&device_time(device.last_seen_at), &device.platform],
        );
        let control = if device.current {
            Value::new(plain(tk), t("This device")).into_any_element()
        } else {
            button(
                tk,
                medium,
                ("account-remove-device", index),
                t("Remove device"),
                open_sheet(cx, format!("{REMOVE_DEVICE}{}", device.id)),
            )
            .into_any_element()
        };
        devices.push(row(
            tk,
            medium,
            device.name.clone(),
            Some(detail.into()),
            vec![control],
        ));
    }
    vec![
        group(tk, t("Signed in to Sid"), "", card(tk, rows)).into_any_element(),
        group(tk, t("Devices"), "", card(tk, devices)).into_any_element(),
    ]
}

/// The tabs other devices sent to this one, to open or dismiss.
fn received(view: &View, look: &Look, cx: &Context<BrowserWindow>) -> Option<AnyElement> {
    if view.inbox.is_empty() {
        return None;
    }
    let (tk, medium) = (look.tk, look.medium);
    let rows = view
        .inbox
        .iter()
        .enumerate()
        .map(|(index, message)| {
            let tab = &message.tab;
            let host = browser_core::shield_host(&tab.url).unwrap_or_default();
            let mut controls = vec![
                button(
                    tk,
                    medium,
                    ("account-inbox-open", index),
                    t("Open"),
                    set(cx, "account-inbox-open", tab.id.clone()),
                )
                .into_any_element(),
            ];
            if !message.acted {
                controls.push(
                    button(
                        tk,
                        medium,
                        ("account-inbox-dismiss", index),
                        t("Dismiss"),
                        set(cx, "account-inbox-dismiss", tab.id.clone()),
                    )
                    .into_any_element(),
                );
            }
            row(tk, medium, tab.title.clone(), Some(host.into()), controls)
        })
        .collect();
    Some(group(tk, t("Received tabs"), "", card(tk, rows)).into_any_element())
}

/// What syncs, as Chrome's "Manage what you sync": everything, or each kind chosen; how the last
/// sync went; extensions to install here; and the tabs open on other devices.
fn sync(
    view: &View,
    choices: &AccountPreferences,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    let (tk, medium) = (look.tk, look.medium);
    let mode = if choices.sync_everything {
        "everything"
    } else {
        "customize"
    };
    let mut rows = vec![chips_row(
        look,
        cx,
        "account-sync-mode",
        ("Manage what you sync", None),
        &[
            ("everything", "Sync everything"),
            ("customize", "Customize sync"),
        ],
        mode,
        false,
    )];
    for (index, &(collection, label)) in crate::app::account::sync::CHOICES.iter().enumerate() {
        let enabled = choices.syncs(collection.name());
        let detail = (collection == Collection::Passwords).then(|| {
            t("When enabled, saved passwords and their verification codes sync to your signed-in devices.").into()
        });
        // While everything syncs, the switches only show it.
        let shown = if choices.sync_everything {
            switch(tk, ("account-sync", index), enabled, |_, _, _| {})
        } else {
            let key = format!("account-sync-{}", collection.name());
            let value = if enabled { "off" } else { "on" };
            switch(
                tk,
                ("account-sync", index),
                enabled,
                cx.listener(move |view, _: &gpui::ClickEvent, window, cx| {
                    view.change_setting(&key, value, window, cx);
                }),
            )
        };
        rows.push(row(
            tk,
            medium,
            t(label),
            detail,
            vec![shown.into_any_element()],
        ));
    }
    let status: SharedString = if view.syncing {
        t("Syncing…").into()
    } else if let Some(time) = view.last_sync {
        phrase("Last synced {}", &[&device_time(time)]).into()
    } else {
        t("No sync has completed yet.").into()
    };
    let now = (choices.syncs_anything() && !view.syncing).then(|| {
        button(
            tk,
            medium,
            "account-sync-now",
            t("Sync now"),
            set(cx, "account-sync-now", "sync"),
        )
        .into_any_element()
    });
    rows.push(row(
        tk,
        medium,
        t("Sync status"),
        Some(status),
        now.into_iter().collect(),
    ));
    if let Some(error) = view.sync_error.as_ref() {
        rows.push(row(
            tk,
            medium,
            t("Last sync error"),
            Some(failure(error)),
            Vec::new(),
        ));
    }
    if choices.syncs("extensions") {
        for (index, extension) in view.extensions_to_install.iter().enumerate() {
            let name = if extension.name.is_empty() {
                &extension.id
            } else {
                &extension.name
            };
            rows.push(link_row(
                tk,
                medium,
                ("account-install-extension", index),
                (
                    t("Install extension on this device").into(),
                    Some(name.clone().into()),
                ),
                None,
                go(
                    cx,
                    format!("https://chromewebstore.google.com/detail/{}", extension.id),
                ),
            ));
        }
    }
    let mut groups = vec![
        group(
            tk,
            t("Encrypted sync"),
            t("Choose what Sid shares with your signed-in devices. It is encrypted on this device before it syncs."),
            card(tk, rows),
        )
        .into_any_element(),
    ];
    if choices.syncs("tabs") && !view.other_tabs.is_empty() {
        for (index, device) in view.other_tabs.iter().enumerate() {
            let mut items = vec![button_row(
                look,
                "account-open-device-tabs",
                ("Open tabs", None),
                "Open all",
                send(
                    cx,
                    "account-open-device-tabs",
                    vec![("value", device.id.clone().into())],
                ),
            )];
            for (number, window) in device.windows.iter().enumerate() {
                if device.windows.len() > 1 || !window.name.is_empty() {
                    let label: SharedString = if window.name.is_empty() {
                        phrase("Window {}", &[&(number + 1)]).into()
                    } else {
                        window.name.clone().into()
                    };
                    items.push(row(tk, medium, label, None, Vec::new()));
                }
                for (at, tab) in window.tabs.iter().enumerate() {
                    let host = browser_core::shield_host(&tab.url).unwrap_or_default();
                    items.push(link_row(
                        tk,
                        medium,
                        SharedString::from(format!("account-device-tab-{index}-{number}-{at}")),
                        (tab.title.clone().into(), Some(host.into())),
                        None,
                        go(cx, tab.url.clone()),
                    ));
                }
            }
            groups.push(
                group(
                    tk,
                    SharedString::from(device.name.clone()),
                    "",
                    card(tk, items),
                )
                .into_any_element(),
            );
        }
    }
    groups
}

/// What a failure of the account says, as the page says it.
fn failure(failure: &Failure) -> SharedString {
    let Failure::Account { kind, retry_after } = failure else {
        return t(match failure {
            Failure::LocalSync => "Sid couldn’t save the local sync state.",
            _ => "Sid couldn’t access the system credential store.",
        })
        .into();
    };
    let text = match kind {
        ErrorKind::InvalidCredentials => "Check your email and password or recovery key.",
        ErrorKind::Locked | ErrorKind::RateLimited => {
            return match retry_after {
                Some(seconds) => {
                    phrase("Too many attempts. Try again in {} seconds.", &[seconds]).into()
                }
                None => t("Too many attempts. Try again later.").into(),
            };
        }
        ErrorKind::EmailTaken => "An account already uses that email address.",
        ErrorKind::RegistrationClosed => {
            "This account server is closed to new accounts, or the invite code is wrong."
        }
        ErrorKind::QuotaExceeded => "Your account’s sync storage is full.",
        ErrorKind::SignedOut => "This device was signed out. Sign in again to continue.",
        ErrorKind::EmailUnverified => "Verify your email address to continue.",
        ErrorKind::Offline => "Sid couldn’t reach the account server.",
        ErrorKind::ClockSkew => "Check the date and time on this device.",
        ErrorKind::Invalid => "Check the account details and try again.",
        ErrorKind::Protocol => "This build of Sid couldn’t use the account server’s response.",
        ErrorKind::Store => "Sid couldn’t access the system credential store.",
        ErrorKind::Server => "The account server couldn’t complete the request. Try again later.",
    };
    t(text).into()
}

/// The sheet open over Sid Account, if one is.
pub(super) fn sheet(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Option<AnyElement> {
    let open = look.browser.settings_sheet.clone()?;
    match open.as_ref() {
        SIGN_OUT => {
            return Some(confirm_sheet(
                look,
                cx,
                ("account-sign-out", "confirm"),
                ("Sign out", "Sign out of Sid on this device?"),
            ));
        }
        SIGN_OUT_ALL => {
            return Some(confirm_sheet(
                look,
                cx,
                ("account-sign-out-everywhere", "confirm"),
                ("Sign out everywhere", "Sign out of Sid on all devices?"),
            ));
        }
        _ => {}
    }
    if let Some(id) = open.strip_prefix(REMOVE_DEVICE) {
        return Some(confirm_sheet(
            look,
            cx,
            ("account-remove-device", id.to_owned()),
            (
                "Remove device",
                "Sign this device out and remove its synced tabs?",
            ),
        ));
    }
    sheets::sheet(&open, snap, look, cx)
}
