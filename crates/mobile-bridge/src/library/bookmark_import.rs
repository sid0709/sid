//! Reads a bookmarks HTML file, the Netscape format that every browser exports: each `<H3>`
//! names the folder whose `<DL>` follows it, so folders inside folders stay so. Desktop reads the
//! same files with an XML reader; this one needs no dependency and takes the sloppy HTML those
//! files are (unclosed `<DT>`, `<p>` and `<DD>`, upper and lower case, huge `ICON` attributes).

use browser_core::{Bookmark, Link};

/// Folders deeper than this are folded into the one above, as desktop's import does.
const DEEPEST: usize = 12;
const LONGEST_TITLE: usize = 400;

/// A folder being read: its title (none for a list of no folder), and what it holds.
struct Frame {
    title: Option<String>,
    entries: Vec<Bookmark>,
}

pub(super) struct Parsed {
    pub bookmarks: Vec<Bookmark>,
    /// Pages found, whether or not they can be kept.
    pub pages: usize,
}

pub(super) fn parse(html: &str) -> Parsed {
    let mut frames = vec![Frame {
        title: None,
        entries: Vec::new(),
    }];
    let mut link: Option<Link> = None;
    let mut heading: Option<String> = None;
    let mut named: Option<String> = None;
    let mut pages = 0;
    let mut at = 0;
    while at < html.len() {
        if html[at..].starts_with("<!--") {
            at = html[at..]
                .find("-->")
                .map_or(html.len(), |end| at + end + 3);
        } else if html.as_bytes()[at] == b'<' {
            let Some(end) = tag_end(html, at) else {
                break;
            };
            let tag = &html[at + 1..end];
            at = end + 1;
            let closing = tag.starts_with('/');
            let name_start = usize::from(closing);
            let name_end = tag[name_start..]
                .find(|character: char| character.is_whitespace() || character == '/')
                .map_or(tag.len(), |index| name_start + index);
            let name = tag[name_start..name_end].to_ascii_lowercase();
            match (name.as_str(), closing) {
                ("a", false) => {
                    link = attribute(tag, "href").map(|url| Link::new(String::new(), url));
                }
                ("a", true) => {
                    if let Some(mut page) = link.take() {
                        page.title = tidy(&page.title);
                        pages += 1;
                        if let Some(frame) = frames.last_mut() {
                            frame.entries.push(Bookmark::Page(page));
                        }
                    }
                }
                ("h3", false) => heading = Some(String::new()),
                ("h3", true) => named = heading.take().map(|title| tidy(&title)),
                ("dl", false) => frames.push(Frame {
                    title: named.take(),
                    entries: Vec::new(),
                }),
                ("dl", true) => close(&mut frames),
                _ => {}
            }
        } else {
            let end = html[at..].find('<').map_or(html.len(), |index| at + index);
            let text = &html[at..end];
            if let Some(page) = &mut link {
                decode(text, &mut page.title);
            } else if let Some(title) = &mut heading {
                decode(text, title);
            }
            at = end;
        }
    }
    while frames.len() > 1 {
        close(&mut frames);
    }
    Parsed {
        bookmarks: frames.pop().map(|frame| frame.entries).unwrap_or_default(),
        pages,
    }
}

/// Where the tag that starts at `start` ends: the next `>` that is not inside quotes.
fn tag_end(html: &str, start: usize) -> Option<usize> {
    let mut quote: Option<u8> = None;
    for (offset, byte) in html.as_bytes()[start + 1..].iter().enumerate() {
        match (quote, *byte) {
            (None, b'>') => return Some(start + 1 + offset),
            (None, b'"' | b'\'') => quote = Some(*byte),
            (Some(open), byte) if byte == open => quote = None,
            _ => {}
        }
    }
    None
}

/// Ends the innermost list: a named one becomes a folder in the one around it, an unnamed one
/// gives its entries to it. The outermost list stays.
fn close(frames: &mut Vec<Frame>) {
    if frames.len() < 2 {
        return;
    }
    let Some(frame) = frames.pop() else {
        return;
    };
    let deep_enough = frames.iter().filter(|frame| frame.title.is_some()).count() >= DEEPEST;
    let Some(parent) = frames.last_mut() else {
        return;
    };
    match frame.title {
        Some(title) if !deep_enough => {
            let (pages, folders): (Vec<_>, Vec<_>) = frame
                .entries
                .into_iter()
                .partition(|entry| matches!(entry, Bookmark::Page(_)));
            let pages: Vec<Link> = pages
                .into_iter()
                .filter_map(|entry| match entry {
                    Bookmark::Page(page) => Some(page),
                    Bookmark::Folder { .. } => None,
                })
                .collect();
            if !pages.is_empty() || !folders.is_empty() {
                parent.entries.push(Bookmark::Folder {
                    title: if title.is_empty() {
                        "Folder".into()
                    } else {
                        title
                    },
                    pages,
                    folders,
                });
            }
        }
        _ => parent.entries.extend(frame.entries),
    }
}

/// A title on one line, trimmed and not too long.
fn tidy(text: &str) -> String {
    let one_line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    one_line.chars().take(LONGEST_TITLE).collect()
}

/// The value of an attribute of a tag's text, with its character references resolved.
fn attribute(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let mut from = 0;
    while let Some(index) = lower[from..].find(name) {
        let start = from + index;
        let after_name = start + name.len();
        let separate = start == 0
            || !(lower.as_bytes()[start - 1].is_ascii_alphanumeric()
                || matches!(lower.as_bytes()[start - 1], b'_' | b'-'));
        let rest = tag[after_name..].trim_start();
        if separate && let Some(value) = rest.strip_prefix('=') {
            let value = value.trim_start();
            let value = match value.chars().next() {
                Some(quote @ ('"' | '\'')) => {
                    let inside = &value[1..];
                    &inside[..inside.find(quote).unwrap_or(inside.len())]
                }
                _ => &value[..value.find(char::is_whitespace).unwrap_or(value.len())],
            };
            let mut decoded = String::new();
            decode(value, &mut decoded);
            return Some(decoded);
        }
        from = after_name;
    }
    None
}

/// Appends `text` with its character references (`&amp;`, `&#39;`, `&#x2019;`) resolved.
fn decode(text: &str, out: &mut String) {
    let mut rest = text;
    while let Some(start) = rest.find('&') {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        match rest.find(';').filter(|end| *end <= 10) {
            Some(end) => {
                match reference(&rest[1..end]) {
                    Some(character) => out.push(character),
                    None => out.push_str(&rest[..=end]),
                }
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
}

fn reference(name: &str) -> Option<char> {
    match name {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        "nbsp" => Some(' '),
        _ => {
            let number = name.strip_prefix('#')?;
            let code = match number.strip_prefix(['x', 'X']) {
                Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                None => number.parse().ok()?,
            };
            char::from_u32(code)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn titles(entries: &[Bookmark]) -> Vec<String> {
        entries
            .iter()
            .map(|entry| match entry {
                Bookmark::Page(page) => format!("page {}", page.title),
                Bookmark::Folder {
                    title,
                    pages,
                    folders,
                } => format!(
                    "folder {title} ({} pages, {} folders)",
                    pages.len(),
                    folders.len()
                ),
            })
            .collect()
    }

    #[test]
    fn folders_inside_folders_are_kept() {
        let parsed = parse(
            "<!DOCTYPE NETSCAPE-Bookmark-file-1>\n<TITLE>Bookmarks</TITLE>\n<H1>Bookmarks</H1>\n<DL><p>\n\
             <DT><A HREF=\"https://top.example/\">Top &amp; more</A>\n\
             <DT><H3>Work</H3>\n<DL><p>\n<DT><A HREF=\"https://mail.example/\">Mail</A>\n\
             <DT><H3>Projects</H3>\n<DL><p>\n<DT><A HREF=\"https://board.example/\">Board</A>\n</DL><p>\n\
             </DL><p>\n<DT><H3>Empty</H3>\n<DL><p>\n</DL><p>\n</DL><p>\n",
        );
        assert_eq!(parsed.pages, 3);
        assert_eq!(
            titles(&parsed.bookmarks),
            ["page Top & more", "folder Work (1 pages, 1 folders)"]
        );
        let paths: Vec<_> = browser_core::bookmark_tree::folder_paths(&parsed.bookmarks)
            .into_iter()
            .map(|(_, name)| name)
            .collect();
        assert_eq!(paths, ["Work", "Work › Projects"]);
    }

    #[test]
    fn what_browsers_really_export_is_read() {
        // Chrome: attributes on the heading, the folder of the bookmarks bar, and a huge icon.
        // Firefox: lowercase tags, single quotes and a description line. Safari: a bare FOLDED.
        let icon = "A".repeat(5000);
        let html = format!(
            "<!DOCTYPE NETSCAPE-Bookmark-file-1>\n<!-- This is an automatically generated file. -->\n\
             <META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">\n<TITLE>Bookmarks</TITLE>\n<H1>Bookmarks</H1>\n\
             <DL><p>\n    <DT><H3 ADD_DATE=\"1\" LAST_MODIFIED=\"2\" PERSONAL_TOOLBAR_FOLDER=\"true\">Bookmarks bar</H3>\n    <DL><p>\n\
             <DT><A HREF=\"https://a.example/?x=1&amp;y=2\" ADD_DATE=\"3\" ICON=\"data:image/png;base64,{icon}>\">Chrome   page</A>\n\
             </DL><p>\n    <dt><h3 FOLDED>Reading</h3>\n    <dl><p>\n\
             <dt><a href='https://b.example/' icon_uri='x'>Firefox\n page</a>\n<dd>A description\n\
             <DT><A NAME=\"anchor\">no address</A>\n<DT><A HREF=https://c.example/>Plain value</A>\n</dl><p>\n</DL><p>"
        );
        let parsed = parse(&html);
        assert_eq!(parsed.pages, 3);
        assert_eq!(
            titles(&parsed.bookmarks),
            [
                "folder Bookmarks bar (1 pages, 0 folders)",
                "folder Reading (2 pages, 0 folders)"
            ]
        );
        let Bookmark::Folder { pages, .. } = &parsed.bookmarks[0] else {
            panic!("a folder");
        };
        assert_eq!(pages[0].url, "https://a.example/?x=1&y=2");
        assert_eq!(pages[0].title, "Chrome page");
        let Bookmark::Folder { pages, .. } = &parsed.bookmarks[1] else {
            panic!("a folder");
        };
        assert_eq!(pages[0].title, "Firefox page");
        assert_eq!(pages[1].url, "https://c.example/");
    }

    #[test]
    fn character_references_are_resolved_and_the_rest_left_alone() {
        let mut out = String::new();
        decode(
            "a &amp; b &lt;c&gt; &quot;d&quot; &#39;e&#39; &#x2019; &#xD55C; &unknown; & x &",
            &mut out,
        );
        assert_eq!(out, "a & b <c> \"d\" 'e' \u{2019} 한 &unknown; & x &");
        assert_eq!(attribute("A HREF=\"x\"", "href").as_deref(), Some("x"));
        assert_eq!(
            attribute("A DATA-HREF=\"y\" HREF = 'x'", "href").as_deref(),
            Some("x")
        );
        assert_eq!(attribute("A NAME=\"n\"", "href"), None);
    }

    #[test]
    fn a_file_that_is_no_bookmarks_file_has_no_pages() {
        assert_eq!(parse("<html><body><p>Hello</p></body></html>").pages, 0);
        assert_eq!(parse("").pages, 0);
        assert!(
            parse("<DL><DT><A HREF=\"https://x.example/\">broken")
                .bookmarks
                .is_empty()
        );
    }

    #[test]
    fn very_deep_folders_are_folded_into_the_one_above() {
        let mut html = String::from("<DL>");
        for depth in 0..20 {
            html.push_str(&format!("<DT><H3>level {depth}</H3><DL>"));
        }
        html.push_str("<DT><A HREF=\"https://deep.example/\">Deep</A>");
        html.push_str(&"</DL>".repeat(21));
        let parsed = parse(&html);
        assert_eq!(parsed.pages, 1);
        let paths = browser_core::bookmark_tree::folder_paths(&parsed.bookmarks);
        assert_eq!(paths.len(), DEEPEST);
    }
}
