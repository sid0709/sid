//! Settings > Profiles in GPUI: syncing and moving a profile's data in an encrypted archive (a
//! sheet of three forms: WebDAV, export, import), the profiles with the one in this window, adding
//! one, and the Profiles window and importing from other browsers. Its rows, words and changes are
//! the page's (`pages/settings/profiles.rs`, `pages/settings/transfer.rs`).

use browser_core::ProfileIdentity;
use design_ui::{Block, Labeled};
use gpui::{AnyElement, Context, SharedString, prelude::*, px};

use super::{
    Look,
    forms::sheet as sheet_over,
    parts::{button, card, plain, row},
    wire::{button_row, close_sheet, form_field, open_sheet, pick_menu, send_form, set},
};
use crate::{
    locale::{phrase, t},
    pages::PageSnapshot,
    window::{BrowserWindow, SettingsForm},
};

/// The sheet of the archive's three forms.
const TRANSFER: &str = "profile-transfer";
/// What an exported copy holds and leaves out, line by line, as the page says it.
const EXPORT_NOTES: [&str; 3] = [
    "The copy holds bookmarks, history, reading list, start page shortcuts, this profile’s settings (search, start page, toolbar, downloads and each site’s choices) and your keyboard shortcuts.",
    "Cookies are not in it: Chromium keeps them encrypted with a key that stays on this computer, so they cannot be moved. You will sign in to websites again.",
    "Saved passwords, cards and addresses are not in it: export passwords from Autofill settings (it asks for Touch ID or your Mac password), and add cards and addresses again. The Vault is not in it either: its files can be larger than an archive holds.",
];

pub(super) fn render(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    let (tk, medium) = (look.tk, look.medium);
    if snap.guest {
        return vec![
            card(
                tk,
                vec![row(
                    tk,
                    medium,
                    phrase("{} session", &[&snap.profile_name]),
                    Some(t("This window’s browsing data is temporary.").into()),
                    Vec::new(),
                )],
            )
            .into_any_element(),
        ];
    }
    let sync = button_row(
        look,
        "profile-transfer",
        (
            "Sync",
            Some(t("Keep bookmarks, history, reading list and shortcuts on your devices in an encrypted archive.").into()),
        ),
        "Sync and transfer…",
        open_sheet(cx, TRANSFER),
    );
    let mut profiles: Vec<AnyElement> = snap
        .profiles
        .iter()
        .map(|profile| profile_row(profile, snap.profile_id, look, cx))
        .collect();
    profiles.push(button_row(
        look,
        "profile-add",
        (
            "Add a profile",
            Some(t("A profile starts empty with its own history, bookmarks and sign-ins.").into()),
        ),
        "Add…",
        set(cx, "profile-add", "open"),
    ));
    let manage = vec![
        button_row(
            look,
            "profiles",
            (
                "Manage profiles",
                Some(
                    t("The Profiles window can open, rename, recolor and delete profiles.").into(),
                ),
            ),
            "Open the Profiles window",
            set(cx, "profiles", "open"),
        ),
        button_row(
            look,
            "import-profile",
            (
                "Import from Chrome, Edge, Safari or Firefox",
                Some(t("Bring browsing data from another browser into a Sid profile.").into()),
            ),
            "Import…",
            set(cx, "import-profile", "open"),
        ),
    ];
    vec![
        card(tk, vec![sync]).into_any_element(),
        card(tk, profiles).into_any_element(),
        card(tk, manage).into_any_element(),
    ]
}

/// A profile: its mark, its name, what is said of it, and Open and Edit.
fn profile_row(
    profile: &ProfileIdentity,
    current: Option<u64>,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> AnyElement {
    let (tk, medium) = (look.tk, look.medium);
    let mut said: Vec<String> = Vec::new();
    if profile.id == 0 {
        said.push(t("The agent works in this profile").to_owned());
    }
    if current == Some(profile.id) {
        said.push(t("This window").to_owned());
    }
    if let Some(proxy) = &profile.proxy {
        said.push(phrase("Through {}", &[&proxy.summary()]));
    }
    let detail = (!said.is_empty()).then(|| SharedString::from(said.join(" · ")));
    let id = profile.id.to_string();
    let controls = vec![
        crate::chrome::popup::toolbar::profile_mark(26., Some(profile.id), cx).into_any_element(),
        button(
            tk,
            medium,
            SharedString::from(format!("profile-open-{id}")),
            t("Open"),
            set(cx, "profile-open", id.clone()),
        )
        .into_any_element(),
        button(
            tk,
            medium,
            SharedString::from(format!("profile-edit-{id}")),
            t("Edit…"),
            set(cx, "profile-edit", id),
        )
        .into_any_element(),
    ];
    row(tk, medium, profile.name.clone(), detail, controls)
}

/// One of the archive's forms, sent as `profile-transfer` with `mode` and its fields.
fn transfer_form(
    mode: &'static str,
    fields: &[&'static str],
    fixed: Vec<(&'static str, SharedString)>,
) -> SettingsForm {
    let mut sent = vec![("value", SharedString::from(mode))];
    sent.extend(fixed);
    SettingsForm {
        id: SharedString::from(format!("{TRANSFER}-{mode}")),
        key: "profile-transfer",
        fixed: sent,
        fields: fields
            .iter()
            .map(|name| (*name, SharedString::default()))
            .collect(),
    }
}

/// The sheet of the archive's three forms, when it is open.
pub(super) fn sheet(look: &Look, cx: &Context<BrowserWindow>) -> Option<AnyElement> {
    let open = look.browser.settings_sheet.as_ref()?;
    if open.as_ref() != TRANSFER {
        return None;
    }
    let (tk, medium) = (look.tk, look.medium);
    let wide = px(384.);
    let passphrase = |form: &SettingsForm| {
        form_field(
            look,
            cx,
            form,
            ("passphrase", t("Archive passphrase"), wide),
        )
    };
    let sync = transfer_form(
        "sync",
        &["endpoint", "user", "password", "passphrase"],
        Vec::new(),
    );
    let export = transfer_form("export", &["passphrase"], Vec::new());
    let import_id = format!("{TRANSFER}-import");
    let mode = look
        .browser
        .settings_fields
        .pick(&import_id, "mode")
        .cloned()
        .unwrap_or_else(|| "merge".into());
    let import = transfer_form("import", &["passphrase"], vec![("mode", mode.clone())]);
    let send = |form: &SettingsForm, name: &'static str| {
        button(
            tk,
            medium,
            SharedString::from(format!("{}-send", form.id)),
            t(name),
            send_form(cx, form),
        )
    };
    let sync_block = Block::new(plain(tk), t("Sync with WebDAV"))
        .note(t("Sync carries bookmarks, history, reading list and shortcuts. Settings stay on each computer."))
        .field(form_field(look, cx, &sync, ("endpoint", "https://example.com/sid.profile", wide)))
        .field(form_field(look, cx, &sync, ("user", t("Username (optional)"), wide)))
        .field(form_field(look, cx, &sync, ("password", t("WebDAV password"), wide)))
        .field(passphrase(&sync))
        .action(send(&sync, "Merge and sync"));
    let mut export_block = Block::new(plain(tk), t("Export an encrypted copy"));
    for note in EXPORT_NOTES {
        export_block = export_block.note(t(note));
    }
    let export_block = export_block
        .field(passphrase(&export))
        .action(send(&export, "Export…"));
    let modes = pick_menu(
        look,
        cx,
        (
            import_id.clone().into(),
            "mode",
            SharedString::from(format!("{import_id}-mode")),
        ),
        &[
            ("merge", "Merge with this profile"),
            ("replace", "Replace this profile’s data"),
        ],
        &mode,
    );
    let import_block = Block::new(plain(tk), t("Import an encrypted copy"))
        .note(t("Merge adds what is missing and keeps every setting you changed here. Replace asks before it removes anything."))
        .field(Labeled::new(plain(tk), t("What to do with this profile’s data"), modes))
        .field(passphrase(&import))
        .action(send(&import, "Import…"));
    let actions =
        vec![button(tk, medium, "sheet-cancel", t("Cancel"), close_sheet(cx)).into_any_element()];
    Some(
        sheet_over(
            tk,
            (
                t("Sync and transfer").into(),
                Some(t("Use the same passphrase of at least 12 characters on each device.").into()),
            ),
            vec![
                sync_block.into_any_element(),
                export_block.into_any_element(),
                import_block.into_any_element(),
            ],
            actions,
        )
        .into_any_element(),
    )
}
