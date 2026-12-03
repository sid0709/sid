use std::{
    fs::File,
    io::{self, BufReader},
    path::Path,
};

use browser_core::Link;
use quick_xml::{Reader, escape::resolve_xml_entity, events::Event};

pub(super) fn is_export(path: &Path) -> bool {
    path.extension().is_some_and(|extension| {
        extension.eq_ignore_ascii_case("html") || extension.eq_ignore_ascii_case("htm")
    })
}

pub(super) fn read(path: &Path) -> io::Result<Vec<Link>> {
    let mut reader = Reader::from_reader(BufReader::new(File::open(path)?));
    // The Netscape bookmarks format uses HTML-style unclosed DT, DD and META tags.
    reader.config_mut().check_end_names = false;
    reader.config_mut().allow_unmatched_ends = true;
    let mut buffer = Vec::new();
    let mut current = None;
    let mut links = Vec::new();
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
            Event::Text(text) => {
                if let Some(link) = &mut current {
                    link.title
                        .push_str(&text.xml_content().map_err(io::Error::other)?);
                }
            }
            Event::GeneralRef(reference) => {
                if let Some(link) = &mut current {
                    if let Some(character) =
                        reference.resolve_char_ref().map_err(io::Error::other)?
                    {
                        link.title.push(character);
                    } else if let Some(value) =
                        entity(&reference.decode().map_err(io::Error::other)?)
                    {
                        link.title.push_str(value);
                    }
                }
            }
            Event::End(tag) if tag.name().as_ref().eq_ignore_ascii_case(b"a") => {
                if let Some(mut link) = current.take() {
                    link.title = link.title.trim().to_owned();
                    links.push(link);
                }
            }
            Event::Eof => break,
            _ => {}
        }
        buffer.clear();
    }
    if !export && links.is_empty() {
        return Err(io::Error::other("Choose a browser bookmarks export"));
    }
    Ok(links)
}

fn entity(name: &str) -> Option<&'static str> {
    match name {
        "nbsp" => Some(" "),
        _ => resolve_xml_entity(name),
    }
}
