//! Exporting collections as Markdown, HTML and CSV.

use super::*;

// --- Export -----------------------------------------------------------------------------------

/// Seconds since 1970 as a date, `2026-12-06`.
pub fn date_text(seconds: u64) -> String {
    // Howard Hinnant's civil-from-days.
    let days = i64::try_from(seconds / 86_400).unwrap_or(0) + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

fn escape_markdown(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        if matches!(character, '\\' | '`' | '*' | '_' | '[' | ']' | '<' | '>') {
            out.push('\\');
        }
        out.push(character);
    }
    out
}

fn markdown_address(address: &str) -> String {
    address
        .replace(' ', "%20")
        .replace('(', "%28")
        .replace(')', "%29")
        .replace('<', "%3C")
        .replace('>', "%3E")
}

fn quote(text: &str) -> String {
    text.lines()
        .map(|line| {
            if line.trim().is_empty() {
                ">".to_owned()
            } else {
                format!("> {}", escape_markdown(line))
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn markdown_items(items: &[Link]) -> String {
    let mut blocks = Vec::new();
    for item in items {
        let title = escape_markdown(&item.title.replace('\n', " "));
        let address = markdown_address(&item.url);
        let note = item.note().trim();
        let clip = item.clip.clone().unwrap_or_default();
        let mut block = match clip.kind {
            ClipKind::Page => format!("- [{title}]({address})"),
            ClipKind::Text => format!("{}\n>\n> — [{title}]({address})", quote(&clip.text)),
            ClipKind::Image => format!(
                "![{title}]({})\n\n[{title}]({address})",
                markdown_address(&clip.image)
            ),
        };
        if !note.is_empty() {
            if clip.kind == ClipKind::Page {
                block.push_str("\n\n  ");
                block.push_str(&escape_markdown(note).replace('\n', "\n  "));
            } else {
                block.push_str("\n\n");
                block.push_str(&escape_markdown(note));
            }
        }
        blocks.push(block);
    }
    blocks.join("\n\n")
}

/// A collection as Markdown: its name as the heading, then each item.
pub fn markdown(name: &str, items: &[Link]) -> String {
    format!("# {}\n\n{}\n", escape_markdown(name), markdown_items(items))
}

/// Every collection as one Markdown document.
pub fn markdown_all(bookmarks: &[Bookmark]) -> String {
    let mut out = String::from("# Collections\n");
    for collection in list(bookmarks) {
        out.push_str(&format!(
            "\n## {}\n\n{}\n",
            escape_markdown(collection.title),
            markdown_items(collection.items)
        ));
    }
    out
}

fn escape_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            other => out.push(other),
        }
    }
    out
}

fn html_items(items: &[Link]) -> String {
    let mut out = String::new();
    for item in items {
        let clip = item.clip.clone().unwrap_or_default();
        let title = escape_html(&item.title);
        let address = escape_html(&item.url);
        out.push_str("<article>\n");
        match clip.kind {
            ClipKind::Page => {}
            ClipKind::Text => {
                out.push_str("<blockquote>");
                out.push_str(&escape_html(&clip.text).replace('\n', "<br>\n"));
                out.push_str("</blockquote>\n");
            }
            ClipKind::Image => {
                out.push_str(&format!(
                    "<p><img src=\"{}\" alt=\"{title}\" loading=\"lazy\" style=\"max-width:100%\"></p>\n",
                    escape_html(&clip.image)
                ));
            }
        }
        out.push_str(&format!("<p><a href=\"{address}\">{title}</a>"));
        if let Some(added) = clip.added_at {
            out.push_str(&format!(" <small>{}</small>", date_text(added)));
        }
        out.push_str("</p>\n");
        if !clip.note.trim().is_empty() {
            out.push_str(&format!(
                "<p class=\"note\">{}</p>\n",
                escape_html(clip.note.trim()).replace('\n', "<br>\n")
            ));
        }
        out.push_str("</article>\n");
    }
    out
}

const HTML_HEAD: &str = "<!doctype html>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<style>body{font:16px/1.5 system-ui,sans-serif;max-width:46rem;margin:2rem auto;padding:0 1rem}article{border-top:1px solid #ccc;padding:.6rem 0}blockquote{margin:.2rem 0;padding-left:1rem;border-left:3px solid #999}.note{color:#555}small{color:#777}</style>\n";

/// A collection as a web page of its own.
pub fn html(name: &str, items: &[Link]) -> String {
    format!(
        "{HTML_HEAD}<title>{0}</title>\n<h1>{0}</h1>\n{1}",
        escape_html(name),
        html_items(items)
    )
}

/// Every collection as one web page.
pub fn html_all(bookmarks: &[Bookmark]) -> String {
    let mut out = format!("{HTML_HEAD}<title>Collections</title>\n<h1>Collections</h1>\n");
    for collection in list(bookmarks) {
        out.push_str(&format!(
            "<h2>{}</h2>\n{}",
            escape_html(collection.title),
            html_items(collection.items)
        ));
    }
    out
}

/// A CSV field: quoted, with a quote doubled, and a leading mark that a spreadsheet would run as
/// a formula (`=`, `+`, `-`, `@`, a tab or a return) given an apostrophe in front of it.
fn csv_field(text: &str) -> String {
    let guarded = if text.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{text}")
    } else {
        text.to_owned()
    };
    format!("\"{}\"", guarded.replace('"', "\"\""))
}

const CSV_HEAD: &str = "Collection,Type,Title,Address,Text,Image,Note,Added\r\n";

fn csv_rows(name: &str, items: &[Link], out: &mut String) {
    for item in items {
        let clip = item.clip.clone().unwrap_or_default();
        let added = clip.added_at.map(date_text).unwrap_or_default();
        let row = [
            name,
            clip.kind.key(),
            &item.title,
            &item.url,
            &clip.text,
            &clip.image,
            &clip.note,
            &added,
        ]
        .map(csv_field)
        .join(",");
        out.push_str(&row);
        out.push_str("\r\n");
    }
}

/// A collection as CSV, a row for each item.
pub fn csv(name: &str, items: &[Link]) -> String {
    let mut out = CSV_HEAD.to_owned();
    csv_rows(name, items, &mut out);
    out
}

/// Every collection as one CSV file.
pub fn csv_all(bookmarks: &[Bookmark]) -> String {
    let mut out = CSV_HEAD.to_owned();
    for collection in list(bookmarks) {
        csv_rows(collection.title, collection.items, &mut out);
    }
    out
}
