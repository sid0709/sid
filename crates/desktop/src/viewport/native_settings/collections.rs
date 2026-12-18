//! Settings > Collections in GPUI: making a collection, every collection written to a file or
//! copied, and each collection with its items (pages, quoted text and pictures, each with its note
//! and where it came from) to rename, export, move up or down or by dragging, and delete behind a
//! question; each item to edit (its title, note and collection, in a sheet), share, move, or
//! remove. Its rows, words and changes are the page's (`pages/settings/collections.rs`).

mod sheets;

use browser_core::{ClipKind, Link, collections, collections::Collection, web_address};
use design_tokens::{Tokens, dragged};
use design_ui::{Card, Detail, Group, IconButton, LinkLine, Quote, Row, Ui};
use gpui::{
    AnyElement, Context, ElementId, FontWeight, Render, SharedString, Window, div, prelude::*, px,
};

use super::{
    Look,
    forms::icon_button,
    parts::{button, card, plain, row},
    wire::{form_row, go, open_sheet, send, set, set_and_close},
};
use crate::{
    locale::{phrase, t},
    pages::PageSnapshot,
    window::{BrowserWindow, SettingsForm},
};

pub(super) use sheets::sheet;

/// The sheets, each with the collection (and the item) after it.
const RENAME: &str = "collection-rename:";
const EXPORT: &str = "collection-export:";
const DELETE: &str = "collection-delete:";
const EDIT: &str = "collection-item-edit:";

/// An item dragged to another place in its collection.
struct DraggedClip {
    collection: usize,
    item: usize,
    title: SharedString,
}

/// A collection dragged to another place among them.
struct DraggedCollection {
    index: usize,
    title: SharedString,
}

/// What follows the pointer while something is dragged: its name on a card.
struct Dragging {
    tk: Tokens,
    medium: FontWeight,
    title: SharedString,
}

impl Render for Dragging {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(dragged::WIDTH).child(card(
            self.tk,
            vec![row(
                self.tk,
                self.medium,
                self.title.clone(),
                None,
                Vec::new(),
            )],
        ))
    }
}

pub(super) fn render(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    let (tk, medium) = (look.tk, look.medium);
    let said = |title: &'static str, detail: &'static str| {
        card(
            tk,
            vec![row(
                tk,
                medium,
                t(title),
                Some(t(detail).into()),
                Vec::new(),
            )],
        )
        .into_any_element()
    };
    if snap.guest {
        return vec![said(
            "Collections are not kept in a private window",
            "What is added there would be lost when the window closes. Use a regular window.",
        )];
    }
    let list = collections::list(&snap.bookmark_tree);
    let create = SettingsForm {
        id: "collection-create".into(),
        key: "collection-create",
        fixed: Vec::new(),
        fields: vec![("name", SharedString::default())],
    };
    let mut cards = vec![
        card(
            tk,
            vec![form_row(
                look,
                cx,
                (
                    "New collection",
                    Some(
                        t("A place to keep pages, text and pictures together, each with a note.")
                            .into(),
                    ),
                ),
                &create,
                &[("name", t("Collection name"), px(200.))],
                "Create",
            )],
        )
        .into_any_element(),
    ];
    if list.is_empty() {
        cards.push(said(
            "No collections yet",
            "Right-click a page, a link, a picture or selected text and choose Add to Collection.",
        ));
        return cards;
    }
    cards.push(
        card(
            tk,
            vec![row(
                tk,
                medium,
                t("Every collection"),
                Some(t("Write them to a file, or copy them as text. Markdown and HTML are for reading, CSV is for a spreadsheet.").into()),
                export_buttons(look, cx, "all", false),
            )],
        )
        .into_any_element(),
    );
    for collection in &list {
        cards.push(collection_group(collection, list.len(), look, cx));
    }
    cards
}

/// Writing `target` (a collection, or `all`) to a file in each kind, and copying it; from a
/// sheet, each closes it.
fn export_buttons(
    look: &Look,
    cx: &Context<BrowserWindow>,
    target: &str,
    from_sheet: bool,
) -> Vec<AnyElement> {
    let (tk, medium) = (look.tk, look.medium);
    let press = |key: &'static str, value: String| {
        if from_sheet {
            set_and_close(cx, key, value)
        } else {
            set(cx, key, value)
        }
    };
    let mut buttons: Vec<AnyElement> = [("markdown", "Markdown"), ("html", "HTML"), ("csv", "CSV")]
        .into_iter()
        .map(|(kind, label)| {
            let id = SharedString::from(format!("collection-export-{target}-{kind}"));
            button(
                tk,
                medium,
                id,
                t(label),
                press("collection-export", format!("{target}:{kind}")),
            )
            .into_any_element()
        })
        .collect();
    buttons.push(
        button(
            tk,
            medium,
            SharedString::from(format!("collection-copy-{target}")),
            t("Copy as Markdown"),
            press("collection-copy", target.to_owned()),
        )
        .into_any_element(),
    );
    buttons
}

/// Moving up or down, to the place `value` names; at the end there is none, and it cannot be
/// pressed.
fn arrow(
    look: &Look,
    cx: &Context<BrowserWindow>,
    (id, key): (ElementId, &'static str),
    value: Option<String>,
    up: bool,
) -> AnyElement {
    let glyph = if up {
        "ui/chevron-up"
    } else {
        "ui/chevron-down"
    };
    let arrow = IconButton::new(plain(look.tk), id, glyph).disabled(value.is_none());
    match value {
        Some(value) => arrow.on_click(set(cx, key, value)).into_any_element(),
        None => arrow.into_any_element(),
    }
}

/// A collection: its name to drag it by, how many items it has and what can be done with it, and
/// its items.
fn collection_group(
    collection: &Collection<'_>,
    count: usize,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> AnyElement {
    let (tk, medium) = (look.tk, look.medium);
    let index = collection.index;
    let items = collection.items.len();
    let controls = vec![
        icon_button(
            tk,
            ("collection-rename", index),
            "pencil",
            open_sheet(cx, format!("{RENAME}{index}")),
        )
        .into_any_element(),
        icon_button(
            tk,
            ("collection-export", index),
            "download",
            open_sheet(cx, format!("{EXPORT}{index}")),
        )
        .into_any_element(),
        arrow(
            look,
            cx,
            (("collection-up", index).into(), "collection-move"),
            index.checked_sub(1).map(|to| format!("{index}/{to}")),
            true,
        ),
        arrow(
            look,
            cx,
            (("collection-down", index).into(), "collection-move"),
            (index + 1 < count).then(|| format!("{index}/{}", index + 1)),
            false,
        ),
        button(
            tk,
            medium,
            ("collection-delete", index),
            t("Delete"),
            open_sheet(cx, format!("{DELETE}{index}")),
        )
        .into_any_element(),
    ];
    let mut rows = vec![row(
        tk,
        medium,
        phrase(if items == 1 { "{} item" } else { "{} items" }, &[&items]),
        None,
        controls,
    )];
    if collection.items.is_empty() {
        rows.push(row(
            tk,
            medium,
            t("Nothing here yet"),
            Some(t("Add pages, text or pictures from the page menu.").into()),
            Vec::new(),
        ));
    }
    for (at, item) in collection.items.iter().enumerate() {
        rows.push(item_row((index, at, items), item, look, cx));
    }
    let title = SharedString::from(collection.title.to_owned());
    let moved = DraggedCollection {
        index,
        title: title.clone(),
    };
    let drop = cx.listener(move |view, moved: &DraggedCollection, window, cx| {
        if moved.index != index {
            view.change_setting(
                "collection-move",
                &format!("{}/{index}", moved.index),
                window,
                cx,
            );
        }
    });
    Group::new(plain(tk), title, Card::new(plain(tk)).rows(rows))
        .handle(("collection-head", index), move |head| {
            head.cursor_grab()
                .on_drag(moved, move |moved, _, _, cx| {
                    cx.new(|_| Dragging {
                        tk,
                        medium,
                        title: moved.title.clone(),
                    })
                })
                .drag_over::<DraggedCollection>(move |head, _, _, _| head.bg(tk.link_wash))
                .on_drop(drop)
        })
        .into_any_element()
}

/// Where an item came from: what it is, the site, and the day it was added.
fn source_line(item: &Link) -> String {
    let kind = match item.clip_kind() {
        ClipKind::Page => t("Page"),
        ClipKind::Text => t("Text"),
        ClipKind::Image => t("Picture"),
    };
    let host = url::Url::parse(&item.url)
        .ok()
        .and_then(|address| address.host_str().map(str::to_owned))
        .unwrap_or_default();
    let mut line = kind.to_owned();
    if !host.is_empty() {
        line.push_str(" · ");
        line.push_str(&host);
    }
    if let Some(added) = item.clip.as_ref().and_then(|clip| clip.added_at) {
        line.push_str(" · ");
        line.push_str(&collections::date_text(added));
    }
    line
}

/// A long quote, cut as the page cuts it.
fn shortened(text: &str) -> String {
    const SHOWN: usize = 700;
    if text.chars().count() <= SHOWN {
        return text.to_owned();
    }
    let head: String = text.chars().take(SHOWN).collect();
    format!("{head}…")
}

/// An item: its title (leading to its page), what was kept of it, its note and where it came
/// from, and what can be done with it; it can be dragged to another place in its collection.
fn item_row(
    (collection, at, count): (usize, usize, usize),
    item: &Link,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> AnyElement {
    let (tk, medium) = (look.tk, look.medium);
    let clip = item.clip.clone().unwrap_or_default();
    let mut shown = Row::new(Ui { tk, medium }, item.title.clone()).top();
    if web_address(&item.url).is_some() {
        shown = shown.link(
            SharedString::from(format!("clip-open-{collection}-{at}")),
            go(cx, item.url.clone()),
        );
    }
    match clip.kind {
        ClipKind::Page => {}
        ClipKind::Text => shown = shown.under(Quote::new(plain(tk), shortened(&clip.text))),
        ClipKind::Image => {
            if web_address(&clip.image).is_some() {
                let id = SharedString::from(format!("clip-image-{collection}-{at}"));
                shown = shown.under(LinkLine::new(
                    plain(tk),
                    id,
                    clip.image.clone(),
                    go(cx, clip.image.clone()),
                ));
            }
        }
    }
    if !clip.note.trim().is_empty() {
        shown = shown.under(Detail::new(plain(tk), clip.note.trim().to_owned()));
    }
    shown = shown.under(Detail::new(plain(tk), source_line(item)));
    let named = || {
        vec![
            ("collection", SharedString::from(collection.to_string())),
            ("item", at.to_string().into()),
            ("url", item.url.clone().into()),
        ]
    };
    let id = |what: &str| SharedString::from(format!("clip-{what}-{collection}-{at}"));
    let controls = vec![
        icon_button(
            tk,
            id("edit"),
            "pencil",
            open_sheet(cx, format!("{EDIT}{collection}:{at}")),
        )
        .into_any_element(),
        icon_button(
            tk,
            id("share"),
            "arrow-up-right",
            send(cx, "collection-item-share", named()),
        )
        .into_any_element(),
        arrow(
            look,
            cx,
            (id("up").into(), "collection-item-move"),
            at.checked_sub(1)
                .map(|to| format!("{collection}/{at}/{to}")),
            true,
        ),
        arrow(
            look,
            cx,
            (id("down").into(), "collection-item-move"),
            (at + 1 < count).then(|| format!("{collection}/{at}/{}", at + 1)),
            false,
        ),
        icon_button(
            tk,
            id("remove"),
            "trash",
            send(cx, "collection-item-remove", named()),
        )
        .into_any_element(),
    ];
    let moved = DraggedClip {
        collection,
        item: at,
        title: item.title.clone().into(),
    };
    let drop = cx.listener(move |view, moved: &DraggedClip, window, cx| {
        if moved.collection == collection && moved.item != at {
            view.change_setting(
                "collection-item-move",
                &format!("{collection}/{}/{at}", moved.item),
                window,
                cx,
            );
        }
    });
    div()
        .id(id("row"))
        .on_drag(moved, move |moved, _, _, cx| {
            cx.new(|_| Dragging {
                tk,
                medium,
                title: moved.title.clone(),
            })
        })
        .drag_over::<DraggedClip>(move |over, moved, _, _| {
            if moved.collection == collection {
                over.bg(tk.link_wash)
            } else {
                over
            }
        })
        .on_drop(drop)
        .child(shown.controls(controls))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::shortened;

    #[test]
    fn a_long_quote_is_cut_as_the_page_cuts_it() {
        assert_eq!(shortened("short"), "short");
        let long = "a".repeat(701);
        assert_eq!(shortened(&long).chars().count(), 701);
        assert!(shortened(&long).ends_with('…'));
    }
}
