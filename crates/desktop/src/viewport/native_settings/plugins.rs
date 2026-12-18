//! Settings > Plugins & MCPs in GPUI: the skills (built in and imported, each to read in a sheet,
//! turn on or off, and an imported one to remove behind a question, and importing one), and the
//! way to the MCP servers in Connected Apps. Its rows, words and changes are the page's
//! (`pages/settings/plugins.rs`).

use design_ui::{Choice, Notice};
use gpui::{AnyElement, ClickEvent, Context, SharedString, prelude::*};
use sid_harness::skill::{self, Skill};

use super::{
    Look,
    choices::chips,
    forms::sheet as sheet_over,
    parts::{button, card, group, link_row, plain, row, switch},
    wire::{close_sheet, confirm_sheet, go, open_sheet, send, set},
};
use crate::{
    locale::{phrase, t},
    pages::PageSnapshot,
    window::BrowserWindow,
};

/// The sheets that read or remove the skill named after these.
const READ: &str = "plugin-skill:";
const REMOVE: &str = "plugin-skill-remove:";
/// Which tab is shown, picked in the window.
const TAB: &str = "plugins-tab";

pub(super) fn render(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    let (tk, medium) = (look.tk, look.medium);
    let tab = look
        .browser
        .settings_fields
        .pick(TAB, "tab")
        .map_or_else(|| "skills".to_owned(), |tab| tab.to_string());
    let tabs = [("skills", "Skills"), ("mcps", "MCPs")]
        .into_iter()
        .map(|(value, label)| Choice {
            label: t(label).into(),
            chosen: value == tab,
            press: Box::new(cx.listener(move |view, _: &ClickEvent, _, cx| {
                view.pick_settings_value(TAB.into(), "tab", value.into(), cx);
            })),
        })
        .collect();
    let mut cards = vec![chips(tk, medium, "plugins-tabs".into(), tabs, false).into_any_element()];
    if tab == "mcps" {
        cards.push(
            card(
                tk,
                vec![link_row(
                    tk,
                    medium,
                    "plugins-mcp",
                    (
                        t("MCP servers").into(),
                        Some(t("The servers you add, and the apps you connect, are in Connected Apps.").into()),
                    ),
                    None,
                    go(cx, "sid://settings/connected-apps"),
                )],
            )
            .into_any_element(),
        );
        return cards;
    }
    let import = (!snap.guest).then(|| {
        button(
            tk,
            medium,
            "agent-import",
            t("Import"),
            set(cx, "agent-import", "skill"),
        )
        .into_any_element()
    });
    cards.push(
        card(
            tk,
            vec![row(
                tk,
                medium,
                t("Skills"),
                Some(t("Short instructions Sid can use on a run. Enable the ones you want it to consider. The ones that read your signed-in sites with no tab are on until you turn them off.").into()),
                import.into_iter().collect(),
            )],
        )
        .into_any_element(),
    );
    let mut built_in: Vec<_> = skill::built_in_names()
        .filter_map(|key| skill::built_in(key).map(|item| (skill::title(key), key, item)))
        .collect();
    built_in.sort_unstable_by(|left, right| left.0.cmp(&right.0));
    let count = built_in.len();
    let rows = built_in
        .iter()
        .enumerate()
        .map(|(index, (label, key, item))| {
            skill_row(snap, (index, label, key, item, false), look, cx)
        })
        .collect();
    cards
        .push(group(tk, phrase("Built-in ({})", &[&count]), "", card(tk, rows)).into_any_element());
    let imported: Vec<AnyElement> = snap
        .preferences
        .agent
        .custom_skills
        .iter()
        .filter_map(|(key, body)| Skill::parse(body).ok().map(|item| (key, item)))
        .enumerate()
        .map(|(index, (key, item))| {
            skill_row(snap, (index + count, key, key, &item, true), look, cx)
        })
        .collect();
    if !imported.is_empty() {
        cards.push(group(tk, t("Imported"), "", card(tk, imported)).into_any_element());
    }
    cards
}

/// A skill: its name and what it is for, to read, turn on or off, and remove if imported.
fn skill_row(
    snap: &PageSnapshot,
    (index, label, key, item, custom): (usize, &str, &str, &Skill, bool),
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> AnyElement {
    let (tk, medium) = (look.tk, look.medium);
    let selected = snap
        .preferences
        .agent
        .skill_on(key, !custom && crate::sidebar::agent::on_by_default(key));
    let fields = vec![
        ("skill", SharedString::from(key.to_owned())),
        ("value", if selected { "off" } else { "on" }.into()),
    ];
    let mut controls = vec![
        button(
            tk,
            medium,
            ("plugin-read", index),
            t("Read"),
            open_sheet(cx, format!("{READ}{key}")),
        )
        .into_any_element(),
        switch(
            tk,
            ("plugin-skill", index),
            selected,
            send(cx, "agent-skill", fields),
        )
        .into_any_element(),
    ];
    if custom {
        controls.push(
            button(
                tk,
                medium,
                ("plugin-remove", index),
                t("Remove"),
                open_sheet(cx, format!("{REMOVE}{key}")),
            )
            .into_any_element(),
        );
    }
    row(
        tk,
        medium,
        label.to_owned(),
        Some(item.description.clone().into()),
        controls,
    )
}

/// The sheet open over Plugins & MCPs, if one is: a skill to read, or the question before an
/// imported one is removed.
pub(super) fn sheet(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Option<AnyElement> {
    let open = look.browser.settings_sheet.clone()?;
    if let Some(key) = open.strip_prefix(REMOVE) {
        return Some(confirm_sheet(
            look,
            cx,
            ("remove-custom-skill", key.to_owned()),
            ("Remove", "Remove this imported skill?"),
        ));
    }
    let key = open.strip_prefix(READ)?;
    let (label, item) = match skill::built_in(key) {
        Some(item) => (skill::title(key), item),
        None => {
            let body = snap.preferences.agent.custom_skills.get(key)?;
            (key.to_owned(), Skill::parse(body).ok()?)
        }
    };
    let (tk, medium) = (look.tk, look.medium);
    let body = vec![Notice::new(plain(tk), item.body.clone(), false).into_any_element()];
    let actions =
        vec![button(tk, medium, "sheet-cancel", t("Cancel"), close_sheet(cx)).into_any_element()];
    Some(
        sheet_over(
            tk,
            (label.into(), Some(item.description.clone().into())),
            body,
            actions,
        )
        .into_any_element(),
    )
}
