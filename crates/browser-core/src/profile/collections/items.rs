//! Making the items of a collection and adding, editing and moving them.

use super::*;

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
