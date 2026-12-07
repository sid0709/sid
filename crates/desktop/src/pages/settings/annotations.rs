//! The Highlights page: what was highlighted on each page, in the order it was made, with the
//! note and the colour of each and what can be done to it (scroll to it on its page, change its
//! note and colour, delete it), and the whole set as Markdown, to a file or to the clipboard.

use browser_core::{Annotation, HighlightColor, PageAnnotations, collections};

use super::{PageSnapshot, controls::*, esc};

const BACK: &str = "annotations";

const STYLE: &str = "\
.annotation { align-items: flex-start; }\
.annotation .quote { font-weight: 500; white-space: pre-wrap; overflow-wrap: anywhere; }\
.annotation .note { white-space: pre-wrap; }\
.swatch { flex: none; width: 12px; height: 12px; margin-top: 4px; border-radius: 50%; }\
.swatch-yellow { background: #ffd60a; }\
.swatch-green { background: #34c759; }\
.swatch-blue { background: #409cff; }\
.swatch-pink { background: #ff69b4; }\
.section-head h2 a { color: inherit; }\
.annotation-edit textarea { width: 100%; box-sizing: border-box; font: inherit; }\
.annotation-edit .menu { width: 100%; margin: 8px 0; }\
";

pub(super) fn page(snap: &PageSnapshot) -> String {
    if snap.guest {
        return card(&row(
            "Highlights are not kept in a private window",
            "What is highlighted there would be lost when the window closes. Use a regular window.",
            "",
        ));
    }
    let pages = &snap.annotations.pages;
    if pages.is_empty() {
        return card(&row(
            "No highlights yet",
            "Select text on a page, right-click it and choose Highlight Selection.",
            "",
        ));
    }
    let mut out = format!("<style>{STYLE}</style>");
    out.push_str(&card(&row(
        "Every highlight",
        "Write them to a Markdown file, or copy them as text.",
        &format!(
            r#"<div class="form-controls">{}{}</div>"#,
            submit("annotation-export", "export", BACK, "Export…"),
            submit("annotation-copy", "copy", BACK, "Copy as Markdown"),
        ),
    )));
    for page in pages {
        out.push_str(&section(page));
    }
    out
}

fn section(page: &PageAnnotations) -> String {
    let count = page.items.len();
    let title = if page.title.is_empty() {
        &page.url
    } else {
        &page.title
    };
    let mut rows = row(
        phrase(
            if count == 1 {
                "{} highlight"
            } else {
                "{} highlights"
            },
            &[&count],
        ),
        "",
        &confirm(
            "annotation-delete-page",
            &page.url,
            BACK,
            "Delete all",
            "Delete every highlight on this page?",
        ),
    );
    for item in &page.items {
        rows.push_str(&item_row(item));
    }
    format!(
        r#"<section class="section"><div class="section-head"><h2><a href="{}">{}</a></h2><p>{}</p></div><div class="card">{rows}</div></section>"#,
        esc(&page.url),
        esc(title),
        esc(&page.url),
    )
}

fn item_row(item: &Annotation) -> String {
    let id = item.id.to_string();
    let mut texts = format!(r#"<strong class="quote">{}</strong>"#, esc(&item.exact));
    if !item.note.trim().is_empty() {
        texts.push_str(&format!(
            r#"<span class="detail note">{}</span>"#,
            esc(item.note.trim())
        ));
    }
    texts.push_str(&format!(
        r#"<span class="detail">{}</span>"#,
        collections::date_text(item.created_at)
    ));
    let colors: Vec<(&str, &'static str)> = HighlightColor::OPTIONS
        .iter()
        .map(|(_, key, label)| (*key, *label))
        .collect();
    let edit = format!(
        r#"<form class="annotation-edit" method="post" action="{}"><!--sid-form-token-->{}<textarea class="field" name="note" rows="4" maxlength="{}" aria-label="{}" placeholder="{}">{}</textarea>{}<div class="sheet-actions">{}<button class="button primary">{}</button></div></form>"#,
        esc(&action("annotation-edit", BACK)),
        hidden("id", &id),
        browser_core::ANNOTATION_NOTE_LIMIT,
        esc(crate::locale::t("Note")),
        esc(crate::locale::t("Write a note")),
        esc(&item.note),
        select("color", "Color", &colors, item.color.key()),
        cancel_button(),
        esc(crate::locale::t("Save")),
    );
    let go = format!(
        r#"<form class="inline-form" method="post" action="{}"><!--sid-form-token--><button class="icon-button" name="value" value="{}" aria-label="{label}" title="{label}">{}</button></form>"#,
        esc(&action("annotation-goto", BACK)),
        esc(&id),
        icon("arrow-up-right", 15),
        label = esc(crate::locale::t("Go to the highlight")),
    );
    let controls = format!(
        r#"<div class="form-controls">{go}{}{}</div>"#,
        sheet("Edit", "Edit this highlight", "", &edit, Some("pencil")),
        icon_submit("annotation-delete", &id, BACK, "Delete", "trash", false),
    );
    format!(
        r#"<div class="row annotation"><span class="swatch swatch-{}"></span><div class="texts">{texts}</div>{controls}</div>"#,
        item.color.key()
    )
}

#[cfg(test)]
mod tests {
    use browser_core::{HighlightColor, Profile};

    use super::*;

    fn snap() -> PageSnapshot {
        let mut profile = Profile::default();
        profile.annotations.add(
            "https://example.com/a",
            "A <page>",
            ("quoted words", "before ", " after"),
            HighlightColor::Pink,
            "my <note>",
            1_796_515_200,
        );
        profile.annotations.add(
            "https://example.com/a",
            "A <page>",
            ("more words", "", ""),
            HighlightColor::Blue,
            "",
            1_796_515_200,
        );
        profile.annotations.add(
            "https://example.org/b",
            "",
            ("elsewhere", "", ""),
            HighlightColor::Green,
            "",
            1_796_515_200,
        );
        super::super::super::snapshot(&profile, false, "", "", false, true)
    }

    #[test]
    fn every_page_and_highlight_is_drawn_with_what_can_be_done_to_it() {
        let html = page(&snap());
        assert!(html.contains(r#"<a href="https://example.com/a">A &lt;page&gt;</a>"#));
        assert!(
            html.contains("https://example.org/b"),
            "a page with no title shows its address"
        );
        assert!(html.contains("2 highlights") && html.contains("1 highlight"));
        assert!(html.contains("quoted words") && html.contains("my &lt;note&gt;"));
        assert!(!html.contains("<note>") && !html.contains("<page>"));
        assert!(
            html.contains("swatch-pink")
                && html.contains("swatch-blue")
                && html.contains("swatch-green")
        );
        assert!(html.contains("2026-12-06"));
        for key in [
            "annotation-export",
            "annotation-copy",
            "annotation-delete-page",
            "annotation-edit",
            "annotation-goto",
            "annotation-delete",
        ] {
            assert!(
                html.contains(&format!("apply/{key}?back=annotations")),
                "{key}"
            );
        }
        // The colour of a highlight is the one chosen in its form.
        assert!(html.contains(r#"value="pink" selected"#));
    }

    #[test]
    fn a_profile_with_none_says_how_to_make_one_and_a_private_window_shows_none() {
        let empty = super::super::super::snapshot(&Profile::default(), false, "", "", false, true);
        assert!(page(&empty).contains("No highlights yet"));
        let mut private = snap();
        private.guest = true;
        let html = page(&private);
        assert!(html.contains("not kept in a private window"));
        assert!(!html.contains("quoted words"));
    }
}
