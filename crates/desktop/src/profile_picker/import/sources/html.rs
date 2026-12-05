use std::{
    fs::File,
    io::{self, BufReader},
    path::Path,
};

use browser_core::{Bookmark, Link};
use quick_xml::{Reader, escape::resolve_xml_entity, events::Event};

pub(super) fn is_export(path: &Path) -> bool {
    path.extension().is_some_and(|extension| {
        extension.eq_ignore_ascii_case("html") || extension.eq_ignore_ascii_case("htm")
    })
}

/// A folder being read: its title (none for a list of no folder), and what it holds.
struct Frame {
    title: Option<String>,
    entries: Vec<Bookmark>,
}

/// Reads a Netscape bookmarks file: each `<H3>` names the folder whose `<DL>` follows it, so
/// folders inside folders stay so.
pub(super) fn read(path: &Path) -> io::Result<Vec<Bookmark>> {
    let mut reader = Reader::from_reader(BufReader::new(File::open(path)?));
    // The Netscape bookmarks format uses HTML-style unclosed DT, DD and META tags.
    reader.config_mut().check_end_names = false;
    reader.config_mut().allow_unmatched_ends = true;
    let mut buffer = Vec::new();
    let mut current: Option<Link> = None;
    let mut heading: Option<String> = None;
    let mut named: Option<String> = None;
    let mut frames = vec![Frame {
        title: None,
        entries: Vec::new(),
    }];
    let mut count = 0;
    let mut export = false;
    loop {
        match reader
            .read_event_into(&mut buffer)
            .map_err(io::Error::other)?
        {
            Event::DocType(doctype) => {
                export = doctype.eq_ignore_ascii_case(b"NETSCAPE-Bookmark-file-1")
            }
            Event::Start(tag) if tag.name().as_ref().eq_ignore_ascii_case(b"a") => {
                current = tag
                    .html_attributes()
                    .flatten()
                    .find(|attr| attr.key.as_ref().eq_ignore_ascii_case(b"href"))
                    .and_then(|attr| {
                        attr.decode_and_unescape_value_with(reader.decoder(), entity)
                            .ok()
                    })
                    .map(|url| Link::new("", url.into_owned()));
            }
            Event::Start(tag) if tag.name().as_ref().eq_ignore_ascii_case(b"h3") => {
                heading = Some(String::new());
            }
            Event::End(tag) if tag.name().as_ref().eq_ignore_ascii_case(b"h3") => {
                named = heading.take().map(|title| title.trim().to_owned());
            }
            Event::Start(tag) if tag.name().as_ref().eq_ignore_ascii_case(b"dl") => {
                frames.push(Frame {
                    title: named.take(),
                    entries: Vec::new(),
                });
            }
            Event::End(tag) if tag.name().as_ref().eq_ignore_ascii_case(b"dl") => {
                close(&mut frames);
            }
            Event::Text(text) => {
                let text = text.xml_content().map_err(io::Error::other)?;
                if let Some(link) = &mut current {
                    link.title.push_str(&text);
                } else if let Some(title) = &mut heading {
                    title.push_str(&text);
                }
            }
            Event::GeneralRef(reference) => {
                let resolved = match reference.resolve_char_ref().map_err(io::Error::other)? {
                    Some(character) => Some(character.to_string()),
                    None => {
                        entity(&reference.decode().map_err(io::Error::other)?).map(str::to_owned)
                    }
                };
                if let Some(value) = resolved {
                    if let Some(link) = &mut current {
                        link.title.push_str(&value);
                    } else if let Some(title) = &mut heading {
                        title.push_str(&value);
                    }
                }
            }
            Event::End(tag) if tag.name().as_ref().eq_ignore_ascii_case(b"a") => {
                if let Some(mut link) = current.take() {
                    link.title = link.title.trim().to_owned();
                    count += 1;
                    if let Some(frame) = frames.last_mut() {
                        frame.entries.push(Bookmark::Page(link));
                    }
                }
            }
            Event::Eof => break,
            _ => {}
        }
        buffer.clear();
    }
    while frames.len() > 1 {
        close(&mut frames);
    }
    if !export && count == 0 {
        return Err(io::Error::other("Choose a browser bookmarks export"));
    }
    Ok(frames.pop().map(|frame| frame.entries).unwrap_or_default())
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
    let deep_enough = frames.len() >= 13;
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

fn entity(name: &str) -> Option<&'static str> {
    match name {
        "nbsp" => Some(" "),
        _ => resolve_xml_entity(name),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_inside_folders_are_kept() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("bookmarks.html");
        std::fs::write(
            &path,
            "<!DOCTYPE NETSCAPE-Bookmark-file-1>\n<TITLE>Bookmarks</TITLE>\n<H1>Bookmarks</H1>\n<DL><p>\n\
             <DT><A HREF=\"https://top.example/\">Top &amp; more</A>\n\
             <DT><H3>Work</H3>\n<DL><p>\n<DT><A HREF=\"https://mail.example/\">Mail</A>\n\
             <DT><H3>Projects</H3>\n<DL><p>\n<DT><A HREF=\"https://board.example/\">Board</A>\n</DL><p>\n\
             </DL><p>\n<DT><H3>Empty</H3>\n<DL><p>\n</DL><p>\n</DL><p>\n",
        )
        .unwrap();
        let read = read(&path).unwrap();
        assert!(matches!(&read[0], Bookmark::Page(page) if page.title == "Top & more"));
        let paths: Vec<_> = browser_core::bookmark_tree::folder_paths(&read)
            .into_iter()
            .map(|(_, name)| name)
            .collect();
        assert_eq!(paths, ["Work", "Work › Projects"]);
    }
}
