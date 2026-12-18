//! Settings > Web Apps in GPUI: adding a site as an app, each app to open, rename (a sheet),
//! give a shortcut or remove behind a question, and where its links to other sites go. Its rows,
//! words and changes are the page's (`pages/settings/web_apps.rs`).

use design_ui::Labeled;
use gpui::{AnyElement, Context, SharedString, prelude::*, px};

use super::{
    Look,
    forms::{icon_button, primary_button, sheet as sheet_over},
    parts::{button, card, group, plain, row},
    wire::{close_sheet, confirm_sheet, form_field, form_row, open_sheet, send_form, set},
};
use crate::{
    locale::t,
    pages::PageSnapshot,
    window::{BrowserWindow, SettingsForm},
};

/// The sheets that rename or remove the app named after these.
const RENAME: &str = "webapp-rename:";
const REMOVE: &str = "webapp-remove:";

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
                    t("Web apps are not kept in a private window"),
                    Some(t("Open Settings in a regular window to add or open them.").into()),
                    Vec::new(),
                )],
            )
            .into_any_element(),
        ];
    }
    let add = SettingsForm {
        id: "webapp-add".into(),
        key: "webapp-add",
        fixed: Vec::new(),
        fields: vec![
            ("name", SharedString::default()),
            ("address", SharedString::default()),
        ],
    };
    let mut cards = vec![
        card(
            tk,
            vec![form_row(
                look,
                cx,
                (
                    "Add a site as an app",
                    Some(t("It opens in a window of its own, with no tabs or address bar, and gets a shortcut on this computer. You can also choose Open Site as App from the page menu.").into()),
                ),
                &add,
                &[("name", t("Name"), px(140.)), ("address", "https://example.com", px(200.))],
                "Add",
            )],
        )
        .into_any_element(),
    ];
    if snap.web_apps.is_empty() {
        cards.push(
            card(
                tk,
                vec![row(tk, medium, t("No apps yet"), None, Vec::new())],
            )
            .into_any_element(),
        );
    } else {
        let rows = snap
            .web_apps
            .iter()
            .enumerate()
            .map(|(index, app)| {
                let controls = vec![
                    button(
                        tk,
                        medium,
                        ("webapp-open", index),
                        t("Open"),
                        set(cx, "webapp-open", app.id.clone()),
                    )
                    .into_any_element(),
                    icon_button(
                        tk,
                        ("webapp-rename", index),
                        "pencil",
                        open_sheet(cx, format!("{RENAME}{}", app.id)),
                    )
                    .into_any_element(),
                    button(
                        tk,
                        medium,
                        ("webapp-launcher", index),
                        t("Create shortcut"),
                        set(cx, "webapp-launcher", app.id.clone()),
                    )
                    .into_any_element(),
                    button(
                        tk,
                        medium,
                        ("webapp-remove", index),
                        t("Remove"),
                        open_sheet(cx, format!("{REMOVE}{}", app.id)),
                    )
                    .into_any_element(),
                ];
                row(
                    tk,
                    medium,
                    app.name.clone(),
                    Some(app.url.clone().into()),
                    controls,
                )
            })
            .collect();
        cards.push(group(tk, t("Your apps"), "", card(tk, rows)).into_any_element());
    }
    cards.push(
        card(
            tk,
            vec![row(
                tk,
                medium,
                t("Links to other sites"),
                Some(t("A link in an app that goes to another site opens in the browser window of this profile; the app stays where it was. Pages the app opens itself, such as a sign-in window, open over it.").into()),
                Vec::new(),
            )],
        )
        .into_any_element(),
    );
    cards
}

/// The sheet open over Web Apps, if one is: renaming an app, or the question before it goes.
pub(super) fn sheet(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Option<AnyElement> {
    let open = look.browser.settings_sheet.clone()?;
    if let Some(id) = open.strip_prefix(REMOVE) {
        return Some(confirm_sheet(
            look,
            cx,
            ("webapp-remove", id.to_owned()),
            (
                "Remove",
                "Remove this app and its shortcut? The site and its data stay as they are.",
            ),
        ));
    }
    let id = open.strip_prefix(RENAME)?;
    let app = snap.web_apps.iter().find(|app| app.id == id)?;
    let (tk, medium) = (look.tk, look.medium);
    let form = SettingsForm {
        id: open.clone(),
        key: "webapp-rename",
        fixed: vec![("id", app.id.clone().into())],
        fields: vec![("name", app.name.clone().into())],
    };
    let body = vec![
        Labeled::new(
            plain(tk),
            t("Name"),
            form_field(look, cx, &form, ("name", t("Name"), px(384.))),
        )
        .into_any_element(),
    ];
    let actions = vec![
        button(tk, medium, "sheet-cancel", t("Cancel"), close_sheet(cx)).into_any_element(),
        primary_button(tk, medium, "sheet-save", t("Save"), send_form(cx, &form))
            .into_any_element(),
    ];
    Some(sheet_over(tk, (t("Rename this app").into(), None), body, actions).into_any_element())
}
