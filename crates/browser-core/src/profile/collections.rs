//! Collections: named sets of pages, text snippets and pictures, each with a note. There is one
//! storage model, the bookmarks: a collection is a folder inside one top-level folder called
//! "Collections", and an item is a `Link` whose `clip` says what was clipped. A page with no clip
//! is a plain bookmark, so the bookmark manager, the HTML export, the transfer between profiles
//! and the phones' library all carry collections without knowing about them. Renaming the top
//! folder only turns the collections into ordinary bookmark folders: nothing is lost.

use serde::{Deserialize, Serialize};

use super::{Bookmark, Link};
use crate::{NEW_TAB, web_address};

/// The titles the top-level folder is recognised by: English, and Korean for a profile made in
/// Korean. A new one is made with the title of the language of Sid's screens.
pub const ROOT_TITLES: [&str; 2] = ["Collections", "컬렉션"];
/// Collections in all, and items in a collection.
pub const MAX_COLLECTIONS: usize = 100;
pub const MAX_ITEMS: usize = 500;
/// The longest a collection's name, a clipped text and a note may be, in characters.
pub const LONGEST_NAME: usize = 120;
pub const LONGEST_TEXT: usize = 20_000;
pub const LONGEST_NOTE: usize = 4_000;
const LONGEST_TITLE: usize = 400;
const LONGEST_ADDRESS: usize = 4096;

/// What was clipped.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ClipKind {
    /// A page, with a note.
    #[default]
    Page,
    /// Text selected on a page.
    Text,
    /// A picture of a page.
    Image,
}

impl ClipKind {
    pub fn key(self) -> &'static str {
        match self {
            Self::Page => "page",
            Self::Text => "text",
            Self::Image => "image",
        }
    }
}

/// What a `Link` of a collection carries besides the page it came from.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Clip {
    pub kind: ClipKind,
    /// The selected text, for a text clip.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    /// The address of the picture, for an image clip.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub image: String,
    /// What the person wrote about it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// When it was added, in seconds since 1970.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub added_at: Option<u64>,
}

impl Link {
    /// What the link is: a plain bookmark is a page.
    pub fn clip_kind(&self) -> ClipKind {
        self.clip.as_ref().map_or(ClipKind::Page, |clip| clip.kind)
    }

    /// What was written about it, if anything.
    pub fn note(&self) -> &str {
        self.clip.as_ref().map_or("", |clip| clip.note.as_str())
    }
}

/// A collection and what it holds, as the Collections page lists them.
#[derive(Clone, Copy, Debug)]
pub struct Collection<'a> {
    /// Its place among the collections.
    pub index: usize,
    pub title: &'a str,
    pub items: &'a [Link],
}

fn is_root(bookmark: &Bookmark) -> bool {
    matches!(bookmark, Bookmark::Folder { title, .. } if ROOT_TITLES.contains(&title.trim()))
}

/// Where the top-level folder of the collections is among the bookmarks.
pub fn root(bookmarks: &[Bookmark]) -> Option<usize> {
    bookmarks.iter().position(is_root)
}

fn folders(bookmarks: &[Bookmark]) -> &[Bookmark] {
    match root(bookmarks).map(|at| &bookmarks[at]) {
        Some(Bookmark::Folder { folders, .. }) => folders,
        _ => &[],
    }
}

fn folders_mut(bookmarks: &mut [Bookmark]) -> Option<&mut Vec<Bookmark>> {
    let at = root(bookmarks)?;
    match &mut bookmarks[at] {
        Bookmark::Folder { folders, .. } => Some(folders),
        Bookmark::Page(_) => None,
    }
}

/// Every collection, in order.
pub fn list(bookmarks: &[Bookmark]) -> Vec<Collection<'_>> {
    folders(bookmarks)
        .iter()
        .enumerate()
        .filter_map(|(index, folder)| match folder {
            Bookmark::Folder { title, pages, .. } => Some(Collection {
                index,
                title,
                items: pages,
            }),
            Bookmark::Page(_) => None,
        })
        .collect()
}

pub fn get(bookmarks: &[Bookmark], index: usize) -> Option<Collection<'_>> {
    list(bookmarks)
        .into_iter()
        .find(|collection| collection.index == index)
}

fn pages_mut(bookmarks: &mut [Bookmark], index: usize) -> Option<&mut Vec<Link>> {
    match folders_mut(bookmarks)?.get_mut(index)? {
        Bookmark::Folder { pages, .. } => Some(pages),
        Bookmark::Page(_) => None,
    }
}

/// A collection's name as it is kept: trimmed, one line, at most `LONGEST_NAME` characters.
fn checked_name(name: &str) -> Option<String> {
    let name: String = name
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(LONGEST_NAME)
        .collect();
    (!name.is_empty()).then_some(name)
}

fn same_name(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// A name no collection has yet: `base`, else `base 2`, `base 3` and so on.
pub fn unique_name(bookmarks: &[Bookmark], base: &str) -> String {
    let taken = |name: &str| {
        list(bookmarks)
            .iter()
            .any(|collection| same_name(collection.title, name))
    };
    if !taken(base) {
        return base.to_owned();
    }
    (2..)
        .map(|number| format!("{base} {number}"))
        .find(|name| !taken(name))
        .unwrap_or_else(|| base.to_owned())
}

/// Makes a collection called `name`, making the top-level folder first (called `root_title`)
/// when there is none. Its index; none when the name is empty or taken, or there are too many.
pub fn create(bookmarks: &mut Vec<Bookmark>, root_title: &str, name: &str) -> Option<usize> {
    let name = checked_name(name)?;
    if list(bookmarks).len() >= MAX_COLLECTIONS
        || list(bookmarks)
            .iter()
            .any(|collection| same_name(collection.title, &name))
    {
        return None;
    }
    if root(bookmarks).is_none() {
        bookmarks.push(Bookmark::Folder {
            title: root_title.to_owned(),
            pages: Vec::new(),
            folders: Vec::new(),
        });
    }
    let folders = folders_mut(bookmarks)?;
    folders.push(Bookmark::Folder {
        title: name,
        pages: Vec::new(),
        folders: Vec::new(),
    });
    Some(folders.len() - 1)
}

pub fn rename(bookmarks: &mut [Bookmark], index: usize, name: &str) -> bool {
    let Some(name) = checked_name(name) else {
        return false;
    };
    if list(bookmarks)
        .iter()
        .any(|collection| collection.index != index && same_name(collection.title, &name))
    {
        return false;
    }
    match folders_mut(bookmarks).and_then(|folders| folders.get_mut(index)) {
        Some(Bookmark::Folder { title, .. }) => {
            *title = name;
            true
        }
        _ => false,
    }
}

/// Removes a collection with what it holds. The top-level folder stays, empty.
pub fn delete(bookmarks: &mut [Bookmark], index: usize) -> bool {
    match folders_mut(bookmarks) {
        Some(folders) if index < folders.len() => {
            folders.remove(index);
            true
        }
        _ => false,
    }
}

/// Moves a collection to another place among them.
pub fn move_collection(bookmarks: &mut [Bookmark], from: usize, to: usize) -> bool {
    match folders_mut(bookmarks) {
        Some(folders) if from < folders.len() && to < folders.len() => {
            let moved = folders.remove(from);
            folders.insert(to, moved);
            true
        }
        _ => false,
    }
}

fn clipped(text: &str, longest: usize) -> String {
    text.trim().chars().take(longest).collect()
}

fn page_title(title: &str, url: &str) -> String {
    let title = clipped(title, LONGEST_TITLE);
    if title.is_empty() {
        url.to_owned()
    } else {
        title
    }
}

fn source(url: &str) -> Option<String> {
    (url.len() <= LONGEST_ADDRESS)
        .then(|| web_address(url))
        .flatten()
        .filter(|address| address != NEW_TAB)
}

/// A page to put in a collection, with a note; none when it is not a web page.
pub fn page_item(title: &str, url: &str, note: &str, now: u64) -> Option<Link> {
    let url = source(url)?;
    Some(Link {
        title: page_title(title, &url),
        url,
        visited_at: None,
        clip: Some(Clip {
            kind: ClipKind::Page,
            note: clipped(note, LONGEST_NOTE),
            added_at: Some(now),
            ..Clip::default()
        }),
    })
}

/// Text selected on a page, with the page it came from; none when nothing is selected or the
/// page is not a web page. Long text is cut at `LONGEST_TEXT` characters.
pub fn text_item(page_title_: &str, url: &str, text: &str, now: u64) -> Option<Link> {
    let url = source(url)?;
    let text = clipped(text, LONGEST_TEXT);
    if text.is_empty() {
        return None;
    }
    Some(Link {
        title: page_title(page_title_, &url),
        url,
        visited_at: None,
        clip: Some(Clip {
            kind: ClipKind::Text,
            text,
            added_at: Some(now),
            ..Clip::default()
        }),
    })
}

/// A picture of a page, by its address; none when either is not a web address.
pub fn image_item(page_title_: &str, url: &str, image: &str, now: u64) -> Option<Link> {
    let url = source(url)?;
    let image = source(image)?;
    Some(Link {
        title: page_title(page_title_, &url),
        url,
        visited_at: None,
        clip: Some(Clip {
            kind: ClipKind::Image,
            image,
            added_at: Some(now),
            ..Clip::default()
        }),
    })
}

/// A clip as the library keeps it, for what comes from outside (another profile, a sync): a
/// picture's address must be a web address, the text and the note stay within their limits, and
/// a text or a picture clip has its text or its picture. None when it does not hold together.
pub(crate) fn validated(clip: &Clip) -> Option<Clip> {
    let image = if clip.image.is_empty() {
        String::new()
    } else {
        source(&clip.image)?
    };
    let text = clipped(&clip.text, LONGEST_TEXT);
    match clip.kind {
        ClipKind::Text if text.is_empty() => return None,
        ClipKind::Image if image.is_empty() => return None,
        _ => {}
    }
    Some(Clip {
        kind: clip.kind,
        text,
        image,
        note: clipped(&clip.note, LONGEST_NOTE),
        added_at: clip.added_at,
    })
}

/// Whether two items clip the same thing: the same page, and the same text or picture.
fn same_clip(a: &Link, b: &Link) -> bool {
    let (a_clip, b_clip) = (
        a.clip.clone().unwrap_or_default(),
        b.clip.clone().unwrap_or_default(),
    );
    a.url == b.url
        && a_clip.kind == b_clip.kind
        && a_clip.text == b_clip.text
        && a_clip.image == b_clip.image
}

/// Puts an item at the end of a collection. What is already there (the same page, the same text,
/// the same picture) is not added twice: its place is given. None when the collection is not
/// there or is full.
pub fn add(bookmarks: &mut [Bookmark], index: usize, item: Link) -> Option<usize> {
    let pages = pages_mut(bookmarks, index)?;
    if let Some(found) = pages.iter().position(|page| same_clip(page, &item)) {
        return Some(found);
    }
    if pages.len() >= MAX_ITEMS {
        return None;
    }
    pages.push(item);
    Some(pages.len() - 1)
}

/// The item at `item` when it is the one the person saw: its address is `url`.
fn item_mut<'a>(
    bookmarks: &'a mut [Bookmark],
    index: usize,
    item: usize,
    url: &str,
) -> Option<&'a mut Link> {
    pages_mut(bookmarks, index)?
        .get_mut(item)
        .filter(|link| link.url == url)
}

pub fn remove_item(bookmarks: &mut [Bookmark], index: usize, item: usize, url: &str) -> bool {
    if item_mut(bookmarks, index, item, url).is_none() {
        return false;
    }
    pages_mut(bookmarks, index).is_some_and(|pages| {
        pages.remove(item);
        true
    })
}

/// Gives an item a note, and a title of its own when `title` is not empty.
pub fn edit_item(
    bookmarks: &mut [Bookmark],
    index: usize,
    item: usize,
    url: &str,
    title: &str,
    note: &str,
) -> bool {
    let Some(link) = item_mut(bookmarks, index, item, url) else {
        return false;
    };
    let title = clipped(title, LONGEST_TITLE);
    if !title.is_empty() {
        link.title = title;
    }
    let note = clipped(note, LONGEST_NOTE);
    match &mut link.clip {
        Some(clip) => clip.note = note,
        None => {
            link.clip = Some(Clip {
                note,
                ..Clip::default()
            });
        }
    }
    // A page with nothing to say for itself goes back to being a plain bookmark.
    if link.clip.as_ref().is_some_and(|clip| {
        clip.kind == ClipKind::Page && clip.note.is_empty() && clip.added_at.is_none()
    }) {
        link.clip = None;
    }
    true
}

/// Moves an item to another place in its collection: `to` is its place once it is moved.
pub fn move_item(bookmarks: &mut [Bookmark], index: usize, from: usize, to: usize) -> bool {
    match pages_mut(bookmarks, index) {
        Some(pages) if from < pages.len() && to < pages.len() => {
            let moved = pages.remove(from);
            pages.insert(to, moved);
            true
        }
        _ => false,
    }
}

/// Moves an item to the end of another collection.
pub fn transfer_item(
    bookmarks: &mut [Bookmark],
    from: usize,
    item: usize,
    url: &str,
    to: usize,
) -> bool {
    if from == to || item_mut(bookmarks, from, item, url).is_none() {
        return false;
    }
    let Some(target) = pages_mut(bookmarks, to) else {
        return false;
    };
    if target.len() >= MAX_ITEMS {
        return false;
    }
    let Some(pages) = pages_mut(bookmarks, from) else {
        return false;
    };
    let moved = pages.remove(item);
    if let Some(target) = pages_mut(bookmarks, to) {
        target.push(moved);
    }
    true
}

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

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_796_515_200; // 2026-12-06

    fn with_collections() -> Vec<Bookmark> {
        let mut bookmarks = vec![Bookmark::Page(Link::new("Top", "https://top.example/"))];
        let reading = create(&mut bookmarks, "Collections", "Reading").unwrap();
        let research = create(&mut bookmarks, "Collections", "Research").unwrap();
        assert_eq!((reading, research), (0, 1));
        bookmarks
    }

    #[test]
    fn the_top_folder_is_found_by_its_english_or_korean_title() {
        let mut bookmarks = vec![Bookmark::Folder {
            title: "Collections".into(),
            pages: Vec::new(),
            folders: vec![Bookmark::Folder {
                title: "One".into(),
                pages: Vec::new(),
                folders: Vec::new(),
            }],
        }];
        assert_eq!(root(&bookmarks), Some(0));
        assert_eq!(list(&bookmarks)[0].title, "One");
        if let Bookmark::Folder { title, .. } = &mut bookmarks[0] {
            *title = " 컬렉션 ".into();
        }
        assert_eq!(root(&bookmarks), Some(0));
        // A folder renamed to anything else is an ordinary bookmark folder again.
        if let Bookmark::Folder { title, .. } = &mut bookmarks[0] {
            *title = "Mine".into();
        }
        assert_eq!(root(&bookmarks), None);
        assert!(list(&bookmarks).is_empty());
    }

    #[test]
    fn a_collection_is_made_in_the_top_folder_which_is_made_first_and_then_kept() {
        let mut bookmarks = vec![Bookmark::Page(Link::new("Top", "https://top.example/"))];
        assert_eq!(create(&mut bookmarks, "컬렉션", "  Trip   plans "), Some(0));
        assert_eq!(root(&bookmarks), Some(1));
        assert!(matches!(&bookmarks[1], Bookmark::Folder { title, .. } if title == "컬렉션"));
        // The next one goes to the folder that is there, whatever the language now.
        assert_eq!(create(&mut bookmarks, "Collections", "Recipes"), Some(1));
        assert_eq!(bookmarks.len(), 2);
        assert_eq!(list(&bookmarks)[0].title, "Trip plans");
        // Not an empty name, not one that is taken (whatever its case), not a name too long to keep.
        assert_eq!(create(&mut bookmarks, "Collections", "   "), None);
        assert_eq!(create(&mut bookmarks, "Collections", "recipes"), None);
        let long = "x".repeat(500);
        let made = create(&mut bookmarks, "Collections", &long).unwrap();
        assert_eq!(list(&bookmarks)[made].title.chars().count(), LONGEST_NAME);
    }

    #[test]
    fn there_are_never_too_many_collections_or_items() {
        let mut bookmarks = Vec::new();
        for number in 0..MAX_COLLECTIONS {
            assert!(create(&mut bookmarks, "Collections", &format!("C{number}")).is_some());
        }
        assert_eq!(create(&mut bookmarks, "Collections", "One more"), None);
        for number in 0..MAX_ITEMS {
            let item = page_item("P", &format!("https://example.com/{number}"), "", NOW).unwrap();
            assert!(add(&mut bookmarks, 0, item).is_some());
        }
        let extra = page_item("P", "https://example.com/extra", "", NOW).unwrap();
        assert_eq!(add(&mut bookmarks, 0, extra), None);
        assert_eq!(list(&bookmarks)[0].items.len(), MAX_ITEMS);
    }

    #[test]
    fn names_are_unique_and_renaming_to_a_taken_name_is_refused() {
        let mut bookmarks = with_collections();
        assert_eq!(unique_name(&bookmarks, "Fresh"), "Fresh");
        assert_eq!(unique_name(&bookmarks, "Reading"), "Reading 2");
        assert!(rename(&mut bookmarks, 1, "Papers"));
        assert!(!rename(&mut bookmarks, 1, "reading"));
        assert!(rename(&mut bookmarks, 1, "PAPERS"));
        assert!(!rename(&mut bookmarks, 9, "Nope"));
        assert_eq!(unique_name(&bookmarks, "Papers"), "Papers 2");
    }

    #[test]
    fn items_are_built_from_what_was_clipped_and_refuse_what_is_not_the_web() {
        let page = page_item(" A page ", "https://example.com/a", " why ", NOW).unwrap();
        assert_eq!(page.title, "A page");
        assert_eq!(page.note(), "why");
        assert_eq!(page.clip_kind(), ClipKind::Page);
        let untitled = page_item("", "https://example.com/b", "", NOW).unwrap();
        assert_eq!(untitled.title, "https://example.com/b");
        assert!(page_item("x", "javascript:alert(1)", "", NOW).is_none());
        assert!(page_item("x", "about:blank", "", NOW).is_none());
        assert!(page_item("x", "sid://settings", "", NOW).is_none());
        assert!(page_item("x", "https://user:pw@example.com/", "", NOW).is_none());

        let text = text_item(
            "Source",
            "https://example.com/s",
            "  Some words\nmore  ",
            NOW,
        )
        .unwrap();
        assert_eq!(text.clip.as_ref().unwrap().text, "Some words\nmore");
        assert_eq!(text.clip_kind(), ClipKind::Text);
        assert!(text_item("Source", "https://example.com/s", "   ", NOW).is_none());
        let long = "é".repeat(LONGEST_TEXT + 50);
        let cut = text_item("S", "https://example.com/s", &long, NOW).unwrap();
        assert_eq!(cut.clip.unwrap().text.chars().count(), LONGEST_TEXT);

        let image = image_item(
            "Source",
            "https://example.com/s",
            "https://img.example/a.png",
            NOW,
        )
        .unwrap();
        assert_eq!(
            image.clip.as_ref().unwrap().image,
            "https://img.example/a.png"
        );
        assert!(
            image_item(
                "S",
                "https://example.com/s",
                "data:image/png;base64,AAAA",
                NOW
            )
            .is_none()
        );
        assert!(image_item("S", "https://example.com/s", "file:///etc/passwd", NOW).is_none());
    }

    #[test]
    fn the_same_thing_is_not_added_twice_but_two_texts_of_one_page_are() {
        let mut bookmarks = with_collections();
        let page = page_item("P", "https://example.com/p", "", NOW).unwrap();
        assert_eq!(add(&mut bookmarks, 0, page.clone()), Some(0));
        assert_eq!(add(&mut bookmarks, 0, page), Some(0));
        let first = text_item("P", "https://example.com/p", "one", NOW).unwrap();
        let second = text_item("P", "https://example.com/p", "two", NOW).unwrap();
        assert_eq!(add(&mut bookmarks, 0, first.clone()), Some(1));
        assert_eq!(add(&mut bookmarks, 0, second), Some(2));
        assert_eq!(add(&mut bookmarks, 0, first), Some(1));
        assert_eq!(list(&bookmarks)[0].items.len(), 3);
        assert_eq!(
            add(
                &mut bookmarks,
                7,
                text_item("P", "https://x.example/", "t", NOW).unwrap()
            ),
            None
        );
    }

    #[test]
    fn an_item_is_edited_removed_and_moved_only_while_it_is_the_one_that_was_shown() {
        let mut bookmarks = with_collections();
        for number in 0..3 {
            let item = page_item(
                &format!("P{number}"),
                &format!("https://example.com/{number}"),
                "",
                NOW,
            )
            .unwrap();
            add(&mut bookmarks, 0, item);
        }
        // A stale address changes nothing.
        assert!(!edit_item(
            &mut bookmarks,
            0,
            1,
            "https://example.com/9",
            "T",
            "n"
        ));
        assert!(!remove_item(&mut bookmarks, 0, 1, "https://example.com/9"));
        assert!(edit_item(
            &mut bookmarks,
            0,
            1,
            "https://example.com/1",
            " Better ",
            " a note "
        ));
        let item = &list(&bookmarks)[0].items[1];
        assert_eq!((item.title.as_str(), item.note()), ("Better", "a note"));
        // An empty title keeps the old one.
        assert!(edit_item(
            &mut bookmarks,
            0,
            1,
            "https://example.com/1",
            "",
            ""
        ));
        assert_eq!(list(&bookmarks)[0].items[1].title, "Better");
        assert!(move_item(&mut bookmarks, 0, 0, 2));
        let urls: Vec<_> = list(&bookmarks)[0]
            .items
            .iter()
            .map(|item| item.url.clone())
            .collect();
        assert_eq!(
            urls,
            [
                "https://example.com/1",
                "https://example.com/2",
                "https://example.com/0"
            ]
        );
        assert!(!move_item(&mut bookmarks, 0, 0, 3));
        assert!(transfer_item(
            &mut bookmarks,
            0,
            0,
            "https://example.com/1",
            1
        ));
        assert_eq!(list(&bookmarks)[0].items.len(), 2);
        assert_eq!(list(&bookmarks)[1].items[0].url, "https://example.com/1");
        assert!(!transfer_item(
            &mut bookmarks,
            0,
            0,
            "https://example.com/2",
            0
        ));
        assert!(!transfer_item(
            &mut bookmarks,
            0,
            5,
            "https://example.com/2",
            1
        ));
        assert!(remove_item(&mut bookmarks, 0, 0, "https://example.com/2"));
        assert_eq!(list(&bookmarks)[0].items.len(), 1);
    }

    #[test]
    fn collections_are_reordered_and_deleted_and_the_top_folder_stays() {
        let mut bookmarks = with_collections();
        create(&mut bookmarks, "Collections", "Third");
        assert!(move_collection(&mut bookmarks, 2, 0));
        let titles: Vec<_> = list(&bookmarks)
            .iter()
            .map(|c| c.title.to_owned())
            .collect();
        assert_eq!(titles, ["Third", "Reading", "Research"]);
        assert!(!move_collection(&mut bookmarks, 0, 3));
        assert!(delete(&mut bookmarks, 1));
        assert!(delete(&mut bookmarks, 1));
        assert!(delete(&mut bookmarks, 0));
        assert!(!delete(&mut bookmarks, 0));
        assert_eq!(root(&bookmarks), Some(1));
        assert!(list(&bookmarks).is_empty());
    }

    #[test]
    fn a_plain_bookmark_is_a_page_and_a_clip_survives_a_save_and_an_older_file() {
        let plain = Link::new("Plain", "https://example.com/");
        assert_eq!(plain.clip_kind(), ClipKind::Page);
        assert_eq!(plain.note(), "");
        let text = serde_json::to_string(&plain).unwrap();
        assert!(
            !text.contains("clip"),
            "a bookmark keeps the shape it had: {text}"
        );
        let older: Link =
            serde_json::from_str(r#"{"title":"Old","url":"https://old.example/"}"#).unwrap();
        assert!(older.clip.is_none());
        let clipped = text_item("S", "https://example.com/s", "words", NOW).unwrap();
        let saved = serde_json::to_string(&clipped).unwrap();
        assert!(saved.contains("\"kind\":\"text\""));
        assert!(
            !saved.contains("\"image\""),
            "empty parts are left out: {saved}"
        );
        let back: Link = serde_json::from_str(&saved).unwrap();
        assert_eq!(back, clipped);
    }

    #[test]
    fn collections_travel_with_a_profile_and_a_clip_that_is_not_the_web_does_not() {
        let mut source = crate::Profile::default();
        create(&mut source.bookmarks, "Collections", "Reading");
        for item in [
            text_item("P", "https://example.com/p", "one", NOW).unwrap(),
            text_item("P", "https://example.com/p", "two", NOW).unwrap(),
            image_item(
                "P",
                "https://example.com/p",
                "https://img.example/a.png",
                NOW,
            )
            .unwrap(),
            page_item("P", "https://example.com/p", "a note", NOW).unwrap(),
        ] {
            add(&mut source.bookmarks, 0, item);
        }
        // A file that was edited by hand, or came from somewhere else, can name anything.
        if let Some(Bookmark::Folder { folders, .. }) = source.bookmarks.get_mut(0)
            && let Some(Bookmark::Folder { pages, .. }) = folders.get_mut(0)
        {
            pages.push(Link {
                clip: Some(Clip {
                    kind: ClipKind::Image,
                    image: "javascript:alert(1)".into(),
                    ..Clip::default()
                }),
                ..Link::new("Evil", "https://example.com/evil")
            });
        }
        let transfer = crate::ProfileTransfer::capture(&source);
        let mut target = crate::Profile::default();
        transfer.apply(&mut target);
        let items = &list(&target.bookmarks)[0].items;
        assert_eq!(
            items.len(),
            4,
            "two texts of one page, a picture and a page with a note"
        );
        assert_eq!(items[0].clip.as_ref().unwrap().text, "one");
        assert_eq!(items[1].clip.as_ref().unwrap().text, "two");
        assert_eq!(items[3].note(), "a note");
        assert!(items.iter().all(|item| item.title != "Evil"));
        // Applying it again adds nothing.
        transfer.apply(&mut target);
        assert_eq!(list(&target.bookmarks)[0].items.len(), 4);
    }

    #[test]
    fn dates_are_written_as_the_calendar_days_they_are() {
        assert_eq!(date_text(0), "1970-01-01");
        assert_eq!(date_text(951_782_400), "2000-02-29");
        assert_eq!(date_text(NOW), "2026-12-06");
        assert_eq!(date_text(NOW + 86_399), "2026-12-06");
        assert_eq!(date_text(NOW + 86_400), "2026-12-07");
    }

    fn sample_items() -> Vec<Link> {
        vec![
            page_item(
                "A [page] (1)",
                "https://example.com/a(1)",
                "Read *later*",
                NOW,
            )
            .unwrap(),
            text_item(
                "Source <b>",
                "https://example.com/s",
                "Line one\n\nLine [two]",
                NOW,
            )
            .unwrap(),
            image_item(
                "Pic",
                "https://example.com/p",
                "https://img.example/a.png",
                NOW,
            )
            .unwrap(),
        ]
    }

    #[test]
    fn markdown_quotes_text_escapes_brackets_and_keeps_addresses_whole() {
        let out = markdown("Trip *plans*", &sample_items());
        assert!(out.starts_with("# Trip \\*plans\\*\n\n"));
        assert!(out.contains("- [A \\[page\\] (1)](https://example.com/a%281%29)"));
        assert!(out.contains("  Read \\*later\\*"));
        assert!(out.contains(
            "> Line one\n>\n> Line \\[two\\]\n>\n> — [Source \\<b\\>](https://example.com/s)"
        ));
        assert!(out.contains("![Pic](https://img.example/a.png)"));
        // Nothing here can become a link or markup of its own.
        assert!(!out.contains("<b>"));
    }

    #[test]
    fn html_escapes_everything_and_only_links_web_addresses() {
        let mut items = sample_items();
        items.push(
            text_item(
                "<script>x</script>",
                "https://example.com/s",
                "a & b \"c\"",
                NOW,
            )
            .unwrap(),
        );
        let out = html("Plans <1>", &items);
        assert!(out.contains("<title>Plans &lt;1&gt;</title>"));
        assert!(out.contains("&lt;script&gt;x&lt;/script&gt;"));
        assert!(!out.contains("<script>"));
        assert!(out.contains("<blockquote>a &amp; b &quot;c&quot;</blockquote>"));
        assert!(out.contains("<img src=\"https://img.example/a.png\""));
        assert!(out.contains("<small>2026-12-06</small>"));
        assert_eq!(out.matches("<article>").count(), 4);
    }

    #[test]
    fn csv_quotes_fields_and_keeps_a_spreadsheet_from_running_a_cell() {
        let mut items = sample_items();
        items.push(
            text_item(
                "=HYPERLINK(\"http://evil.example\")",
                "https://example.com/s",
                "@SUM(1)\n\"q\"",
                NOW,
            )
            .unwrap(),
        );
        let out = csv("Plans", &items);
        let mut lines = out.split("\r\n");
        assert_eq!(
            lines.next(),
            Some("Collection,Type,Title,Address,Text,Image,Note,Added")
        );
        let first = lines.next().unwrap();
        assert!(first.starts_with("\"Plans\",\"page\",\"A [page] (1)\","));
        assert!(first.ends_with(",\"2026-12-06\""));
        assert!(out.contains("\"'=HYPERLINK(\"\"http://evil.example\"\")\""));
        assert!(out.contains("\"'@SUM(1)\n\"\"q\"\"\""));
        // The name of a collection is guarded like the rest.
        assert!(csv("=1+1", &items[..1]).contains("\"'=1+1\""));
    }

    #[test]
    fn all_the_collections_export_together() {
        let mut bookmarks = with_collections();
        add(
            &mut bookmarks,
            0,
            page_item("P", "https://example.com/p", "", NOW).unwrap(),
        );
        add(
            &mut bookmarks,
            1,
            text_item("Q", "https://example.com/q", "quoted", NOW).unwrap(),
        );
        let md = markdown_all(&bookmarks);
        assert!(md.starts_with("# Collections\n"));
        assert!(md.contains("## Reading") && md.contains("## Research"));
        let html = html_all(&bookmarks);
        assert!(html.contains("<h2>Reading</h2>") && html.contains("<h2>Research</h2>"));
        let csv = csv_all(&bookmarks);
        assert_eq!(csv.matches("\r\n").count(), 3);
        assert!(csv.contains("\"Research\",\"text\""));
    }
}
