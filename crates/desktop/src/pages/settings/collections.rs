//! The Collections page: every collection with what it holds (pages, text and pictures, each
//! with a note), what can be done to them (rename, delete, reorder by dragging or by the arrows,
//! export, copy, share a page), and a form that makes a new one. The collections are folders of
//! the bookmarks (`browser_core::collections`), so the page reads them from the snapshot's
//! bookmark tree. Pictures are listed by their address: pages of Sid load no image of another
//! site, and a thumbnail would also tell that site this page was opened.

use browser_core::{ClipKind, Link, collections, collections::Collection};

use super::{PageSnapshot, controls::*, esc};

/// Drag to reorder: `collections.js` fills in and sends the two forms at the top of the page.
pub(super) const SCRIPT: &str = include_str!("collections.js");

const BACK: &str = "collections";

const STYLE: &str = "\
.collection-head { cursor: grab; }\
.collection-head h2 { display: inline; }\
.clip-item { align-items: flex-start; }\
.clip-item .texts > * + * { margin-top: 4px; }\
.clip-item .texts a { color: inherit; }\
.clip-quote { margin: 4px 0 0; padding-left: 10px; border-left: 3px solid var(--accent); white-space: pre-wrap; overflow-wrap: anywhere; font-size: 13.5px; }\
.clip-note { white-space: pre-wrap; }\
.dragging { opacity: .4; }\
.over { outline: 2px solid var(--accent); outline-offset: -2px; border-radius: 10px; }\
.move-up svg { transform: rotate(180deg); }\
.clip-edit textarea { width: 100%; box-sizing: border-box; font: inherit; }\
.clip-edit .field, .clip-edit .menu { width: 100%; box-sizing: border-box; margin-bottom: 8px; }\
";

pub(super) fn page(snap: &PageSnapshot) -> String {
    if snap.guest {
        return card(&row(
            "Collections are not kept in a private window",
            "What is added there would be lost when the window closes. Use a regular window.",
            "",
        ));
    }
    let list = collections::list(&snap.bookmark_tree);
    let mut out = format!("<style>{STYLE}</style>");
    out.push_str(&card(&row(
        "New collection",
        "A place to keep pages, text and pictures together, each with a note.",
        &form(
            "collection-create",
            BACK,
            &input("name", "Collection name", "", "Collection name"),
            "Create",
        ),
    )));
    if list.is_empty() {
        out.push_str(&card(&row(
            "No collections yet",
            "Right-click a page, a link, a picture or selected text and choose Add to Collection.",
            "",
        )));
        return out;
    }
    out.push_str(&card(&row(
        "Every collection",
        "Write them to a file, or copy them as text. Markdown and HTML are for reading, CSV is for a spreadsheet.",
        &export_buttons("all"),
    )));
    out.push_str(&reorder_form("reorder-items", "collection-item-move"));
    out.push_str(&reorder_form("reorder-collections", "collection-move"));
    for collection in &list {
        out.push_str(&section(collection, &list));
    }
    out
}

/// A form no one sees, that `collections.js` fills in when something is dropped.
fn reorder_form(id: &str, key: &str) -> String {
    format!(
        r#"<form id="{id}" method="post" action="{}" hidden><!--sid-form-token--><input type="hidden" name="value"></form>"#,
        esc(&action(key, BACK)),
    )
}

/// The buttons that write a collection, or all of them (`all`), to a file or the clipboard.
fn export_buttons(target: &str) -> String {
    format!(
        r#"<div class="form-controls">{}{}{}{}</div>"#,
        submit(
            "collection-export",
            &format!("{target}:markdown"),
            BACK,
            "Markdown"
        ),
        submit("collection-export", &format!("{target}:html"), BACK, "HTML"),
        submit("collection-export", &format!("{target}:csv"), BACK, "CSV"),
        submit("collection-copy", target, BACK, "Copy as Markdown"),
    )
}

/// A button of a form that sends the fields it holds hidden: the page's own way of naming one
/// item, which a button of `icon_submit` (one value) cannot.
fn item_button(key: &str, fields: &[(&str, &str)], label: &'static str, glyph: &str) -> String {
    let hidden_fields: String = fields
        .iter()
        .map(|(name, value)| hidden(name, value))
        .collect();
    let label = Text::Words(label).html();
    format!(
        r#"<form class="inline-form" method="post" action="{}"><!--sid-form-token-->{hidden_fields}<button class="icon-button" aria-label="{label}" title="{label}">{}</button></form>"#,
        esc(&action(key, BACK)),
        icon(glyph, 15),
    )
}

/// An arrow that moves something one place (`value` is where it goes), or nothing when it
/// cannot go that way.
fn arrow(key: &str, value: Option<String>, label: &'static str, up: bool) -> String {
    let class = if up {
        "inline-form move-up"
    } else {
        "inline-form"
    };
    let label = Text::Words(label).html();
    format!(
        r#"<form class="{class}" method="post" action="{}"><!--sid-form-token--><button class="icon-button" name="value" value="{}" aria-label="{label}" title="{label}" {}>{}</button></form>"#,
        esc(&action(key, BACK)),
        esc(value.as_deref().unwrap_or("")),
        if value.is_none() { "disabled" } else { "" },
        icon("chevron-down", 15),
    )
}

fn section(collection: &Collection<'_>, all: &[Collection<'_>]) -> String {
    let index = collection.index;
    let count = collection.items.len();
    let items_text = phrase(if count == 1 { "{} item" } else { "{} items" }, &[&count]);
    let rename = {
        let fields = format!(
            "{}{}",
            hidden("index", &index.to_string()),
            input(
                "name",
                "Collection name",
                collection.title,
                "Collection name"
            )
        );
        format!(
            r#"<form method="post" action="{}"><!--sid-form-token-->{fields}<div class="sheet-actions">{}<button class="button primary">{}</button></div></form>"#,
            esc(&action("collection-rename", BACK)),
            cancel_button(),
            esc(crate::locale::t("Save")),
        )
    };
    let controls = format!(
        r#"<div class="form-controls">{}{}{}{}{}</div>"#,
        sheet(
            "Rename",
            "Rename this collection",
            "",
            &rename,
            Some("pencil")
        ),
        sheet(
            "Export",
            "Export this collection",
            "Write it to a file, or copy it as text.",
            &export_buttons(&index.to_string()),
            Some("download"),
        ),
        arrow(
            "collection-move",
            index.checked_sub(1).map(|to| format!("{index}/{to}")),
            "Move up",
            true
        ),
        arrow(
            "collection-move",
            (index + 1 < all.len()).then(|| format!("{index}/{}", index + 1)),
            "Move down",
            false
        ),
        confirm(
            "collection-delete",
            &index.to_string(),
            BACK,
            "Delete",
            "Delete this collection and everything in it?",
        ),
    );
    let mut rows = row(items_text, "", &controls);
    if collection.items.is_empty() {
        rows.push_str(&row(
            "Nothing here yet",
            "Add pages, text or pictures from the page menu.",
            "",
        ));
    }
    for (at, item) in collection.items.iter().enumerate() {
        rows.push_str(&item_row(index, at, collection.items.len(), item, all));
    }
    format!(
        r#"<section class="section collection" data-collection="{index}"><div class="section-head collection-head" draggable="true" data-collection="{index}" title="{}"><h2>{}</h2></div><div class="card">{rows}</div></section>"#,
        esc(crate::locale::t("Drag to change the order")),
        esc(collection.title),
    )
}

/// What kind of thing an item is, and where and when it was added, as one line.
fn source_line(item: &Link) -> String {
    let kind = match item.clip_kind() {
        ClipKind::Page => Text::Words("Page"),
        ClipKind::Text => Text::Words("Text"),
        ClipKind::Image => Text::Words("Picture"),
    };
    let host = url::Url::parse(&item.url)
        .ok()
        .and_then(|address| address.host_str().map(str::to_owned))
        .unwrap_or_default();
    let mut line = kind.html();
    if !host.is_empty() {
        line.push_str(" · ");
        line.push_str(&esc(&host));
    }
    if let Some(added) = item.clip.as_ref().and_then(|clip| clip.added_at) {
        line.push_str(" · ");
        line.push_str(&collections::date_text(added));
    }
    line
}

/// Text cut for the page: the whole of it is kept and exported.
fn shortened(text: &str) -> String {
    const SHOWN: usize = 700;
    if text.chars().count() <= SHOWN {
        return esc(text);
    }
    let head: String = text.chars().take(SHOWN).collect();
    format!("{}…", esc(&head))
}

fn item_row(
    collection: usize,
    at: usize,
    count: usize,
    item: &Link,
    all: &[Collection<'_>],
) -> String {
    let clip = item.clip.clone().unwrap_or_default();
    let title = if browser_core::web_address(&item.url).is_some() {
        format!(r#"<a href="{}">{}</a>"#, esc(&item.url), esc(&item.title))
    } else {
        esc(&item.title)
    };
    let mut texts = format!("<strong>{title}</strong>");
    match clip.kind {
        ClipKind::Page => {}
        ClipKind::Text => texts.push_str(&format!(
            r#"<blockquote class="clip-quote">{}</blockquote>"#,
            shortened(&clip.text)
        )),
        ClipKind::Image => {
            if browser_core::web_address(&clip.image).is_some() {
                texts.push_str(&format!(
                    r#"<span class="detail"><a href="{}">{}</a></span>"#,
                    esc(&clip.image),
                    esc(&clip.image),
                ));
            }
        }
    }
    if !clip.note.trim().is_empty() {
        texts.push_str(&format!(
            r#"<span class="detail clip-note">{}</span>"#,
            esc(clip.note.trim())
        ));
    }
    texts.push_str(&format!(
        r#"<span class="detail">{}</span>"#,
        source_line(item)
    ));

    let place = collection.to_string();
    let number = at.to_string();
    let named = [
        ("collection", place.as_str()),
        ("item", number.as_str()),
        ("url", item.url.as_str()),
    ];
    let mut targets: Vec<(String, Text)> = vec![(String::new(), Text::Words("Keep it here"))];
    targets.extend(
        all.iter()
            .filter(|other| other.index != collection)
            .map(|other| (other.index.to_string(), data(other.title))),
    );
    let choices: Vec<(&str, Text)> = targets
        .iter()
        .map(|(value, label)| (value.as_str(), label.clone()))
        .collect();
    let edit = format!(
        r#"<form class="clip-edit" method="post" action="{}"><!--sid-form-token-->{}{}<textarea class="field" name="note" rows="4" maxlength="{}" aria-label="{}" placeholder="{}">{}</textarea>{}<div class="sheet-actions">{}<button class="button primary">{}</button></div></form>"#,
        esc(&action("collection-item-edit", BACK)),
        named
            .iter()
            .map(|(name, value)| hidden(name, value))
            .collect::<String>(),
        input("title", "Title", &item.title, "Title"),
        collections::LONGEST_NOTE,
        esc(crate::locale::t("Note")),
        esc(crate::locale::t("Write a note")),
        esc(&clip.note),
        select("to", "Move to another collection", &choices, ""),
        cancel_button(),
        esc(crate::locale::t("Save")),
    );
    let controls = format!(
        r#"<div class="form-controls">{}{}{}{}{}</div>"#,
        sheet("Edit", "Edit this item", "", &edit, Some("pencil")),
        item_button("collection-item-share", &named, "Share", "arrow-up-right"),
        arrow(
            "collection-item-move",
            at.checked_sub(1)
                .map(|to| format!("{collection}/{at}/{to}")),
            "Move up",
            true
        ),
        arrow(
            "collection-item-move",
            (at + 1 < count).then(|| format!("{collection}/{at}/{}", at + 1)),
            "Move down",
            false
        ),
        item_button("collection-item-remove", &named, "Remove", "trash"),
    );
    format!(
        r#"<div class="row clip-item" draggable="true" data-collection="{collection}" data-item="{at}"><div class="texts">{texts}</div>{controls}</div>"#
    )
}

#[cfg(test)]
mod tests {
    use browser_core::{Bookmark, Profile};

    use super::*;

    const NOW: u64 = 1_796_515_200;

    fn snap_with(bookmarks: Vec<Bookmark>) -> PageSnapshot {
        let mut snap =
            super::super::super::snapshot(&Profile::default(), false, "", "", false, true);
        snap.bookmark_tree = bookmarks;
        snap
    }

    fn busy() -> Vec<Bookmark> {
        let mut bookmarks = vec![Bookmark::Page(Link::new("Top", "https://top.example/"))];
        collections::create(&mut bookmarks, "Collections", "Reading").unwrap();
        collections::create(&mut bookmarks, "Collections", "Research <1>").unwrap();
        for item in [
            collections::page_item("A page", "https://example.com/a", "worth a look", NOW).unwrap(),
            collections::text_item(
                "Source",
                "https://example.com/s",
                "Quoted <b>words</b>",
                NOW,
            )
            .unwrap(),
            collections::image_item(
                "Pic",
                "https://example.com/p",
                "https://img.example/a.png",
                NOW,
            )
            .unwrap(),
        ] {
            collections::add(&mut bookmarks, 0, item);
        }
        bookmarks
    }

    #[test]
    fn a_profile_with_none_offers_to_make_one_and_says_how_to_fill_it() {
        let html = page(&snap_with(Vec::new()));
        assert!(html.contains("apply/collection-create?back=collections"));
        assert!(html.contains("No collections yet"));
        assert!(!html.contains("collection-export"));
    }

    #[test]
    fn every_collection_and_item_is_drawn_with_its_controls() {
        let html = page(&snap_with(busy()));
        assert!(html.contains("<h2>Reading</h2>"));
        assert!(
            html.contains("<h2>Research &lt;1&gt;</h2>"),
            "a name is data, never markup"
        );
        assert!(html.contains("3 items") && html.contains("0 items"));
        for key in [
            "collection-rename",
            "collection-delete",
            "collection-move",
            "collection-item-edit",
            "collection-item-remove",
            "collection-item-move",
            "collection-item-share",
            "collection-export",
            "collection-copy",
        ] {
            assert!(
                html.contains(&format!("apply/{key}?back=collections")),
                "{key}"
            );
        }
        assert!(html.contains(r#"data-collection="0" data-item="2""#));
        assert!(html.contains("worth a look"));
        assert!(html.contains("Quoted &lt;b&gt;words&lt;/b&gt;"));
        assert!(!html.contains("<b>words"));
        // A picture is listed by its address and never loaded into this page.
        assert!(html.contains(r#"<a href="https://img.example/a.png">"#));
        assert!(!html.contains("<img"));
        assert!(html.contains("2026-12-06"));
        assert!(html.contains("example.com"));
        // The first cannot move up and the last cannot move down.
        assert!(html.contains(r#"value="" aria-label="Move up""#));
    }

    #[test]
    fn a_private_window_shows_none_of_it() {
        let mut snap = snap_with(busy());
        snap.guest = true;
        let html = page(&snap);
        assert!(!html.contains("Reading") && !html.contains("collection-create"));
        assert!(html.contains("not kept in a private window"));
    }

    #[test]
    fn an_address_that_is_not_the_web_is_never_made_a_link() {
        let mut bookmarks = busy();
        if let Some(Bookmark::Folder { folders, .. }) = bookmarks.get_mut(1)
            && let Some(Bookmark::Folder { pages, .. }) = folders.get_mut(0)
        {
            pages.push(Link::new("Evil", "javascript:alert(1)"));
        }
        let html = page(&snap_with(bookmarks));
        assert!(html.contains("Evil"));
        assert!(!html.contains(r#"href="javascript:"#));
    }

    #[test]
    fn long_text_is_cut_for_the_page_only() {
        let long = "word ".repeat(400);
        let shown = shortened(&long);
        assert!(shown.ends_with('…'));
        assert!(shown.chars().count() < long.chars().count());
        assert_eq!(shortened("short"), "short");
    }
}
