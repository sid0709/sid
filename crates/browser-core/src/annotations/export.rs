//! Exporting the annotations as Markdown.

use super::*;

// --- Export -----------------------------------------------------------------------------------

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

/// The annotations of some pages as Markdown: each page as a heading that links to it, each
/// highlight as a quote, its note under it.
pub fn markdown(pages: &[PageAnnotations]) -> String {
    let mut out = String::from("# Highlights\n");
    for page in pages.iter().filter(|page| !page.items.is_empty()) {
        let title = if page.title.is_empty() {
            &page.url
        } else {
            &page.title
        };
        out.push_str(&format!(
            "\n## [{}]({})\n",
            escape_markdown(&title.replace('\n', " ")),
            markdown_address(&page.url)
        ));
        for item in &page.items {
            out.push_str(&format!("\n> {}\n", escape_markdown(&item.exact)));
            let note = item.note.trim();
            if !note.is_empty() {
                out.push_str(&format!("\n{}\n", escape_markdown(note)));
            }
        }
    }
    out
}
