mod settings;

use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};

pub use settings::{ImportMode, ProfileSettings, TransferCounts};

use crate::{Bookmark, HISTORY_LIMIT, Link, NEW_TAB, Profile, web_address};

/// What a profile's archive holds. A sync carries the library alone; a copy a person exports
/// carries the settings and the keys they gave the browser's commands as well, and an archive
/// without them is read as one that has none.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ProfileTransfer {
    bookmarks: Vec<Bookmark>,
    history: Vec<Link>,
    reading_list: Vec<Link>,
    shortcuts: Vec<Link>,
    #[serde(skip_serializing_if = "Option::is_none")]
    settings: Option<ProfileSettings>,
    /// Command name → keys. They are the app's, one set for every profile.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    key_shortcuts: BTreeMap<String, String>,
}

impl ProfileTransfer {
    pub fn capture(profile: &Profile) -> Self {
        let mut transfer = Self::default();
        transfer.merge(&Self {
            bookmarks: profile.bookmarks.clone(),
            history: profile.history.clone(),
            reading_list: profile.reading_list.clone(),
            shortcuts: profile.shortcuts.clone(),
            ..Self::default()
        });
        transfer
    }

    pub fn merge(&mut self, other: &Self) {
        merge_bookmarks(&mut self.bookmarks, &other.bookmarks);
        merge_links(&mut self.history, &other.history, HISTORY_LIMIT);
        merge_links(&mut self.reading_list, &other.reading_list, 1_000);
        merge_links(&mut self.shortcuts, &other.shortcuts, 100);
    }

    pub fn apply(&self, profile: &mut Profile) {
        merge_bookmarks(&mut profile.bookmarks, &self.bookmarks);
        merge_links(&mut profile.history, &self.history, HISTORY_LIMIT);
        merge_links(&mut profile.reading_list, &self.reading_list, 1_000);
        merge_links(&mut profile.shortcuts, &self.shortcuts, 100);
    }
}

fn merge_bookmarks(target: &mut Vec<Bookmark>, incoming: &[Bookmark]) {
    for bookmark in incoming.iter().take(2_000) {
        match bookmark {
            Bookmark::Page(link) => {
                let Some(link) = validate(link) else {
                    continue;
                };
                if target
                    .iter()
                    .any(|entry| matches!(entry, Bookmark::Page(page) if page.url == link.url))
                {
                    continue;
                }
                if target.len() < 2_000 {
                    target.push(Bookmark::Page(link));
                }
            }
            Bookmark::Folder {
                title,
                pages,
                folders,
            } => {
                if title.is_empty() || title.len() > 400 {
                    continue;
                }
                if let Some(Bookmark::Folder {
                    pages: existing,
                    folders: existing_folders,
                    ..
                }) = target.iter_mut().find(
                    |entry| matches!(entry, Bookmark::Folder { title: name, .. } if name == title),
                ) {
                    merge_links(existing, pages, 2_000);
                    // Folders inside merge the same way, by title.
                    merge_bookmarks(existing_folders, folders);
                } else if target.len() < 2_000 {
                    let mut folder = Vec::new();
                    merge_links(&mut folder, pages, 2_000);
                    let mut inside = Vec::new();
                    merge_bookmarks(&mut inside, folders);
                    if !folder.is_empty() || !inside.is_empty() {
                        target.push(Bookmark::Folder {
                            title: title.clone(),
                            pages: folder,
                            folders: inside,
                        });
                    }
                }
            }
        }
    }
}

/// What makes a link the same as another: its address, and for a text or a picture clipped from
/// the page, which text or picture, so that two clips of one page are two links.
fn link_key(link: &Link) -> String {
    match &link.clip {
        Some(clip) if clip.kind != super::ClipKind::Page => {
            format!(
                "{}\n{}\n{}\n{}",
                link.url,
                clip.kind.key(),
                clip.text,
                clip.image
            )
        }
        _ => link.url.clone(),
    }
}

fn merge_links(target: &mut Vec<Link>, source: &[Link], limit: usize) {
    let mut seen: HashSet<String> = target.iter().map(link_key).collect();
    for link in source.iter().filter_map(validate) {
        if target.len() >= limit {
            break;
        }
        if seen.insert(link_key(&link)) {
            target.push(link);
        }
    }
}

fn validate(link: &Link) -> Option<Link> {
    if link.url.len() > 4096 || link.title.len() > 1000 {
        return None;
    }
    let url = web_address(&link.url)?;
    // A clip is data of the library like the title: a picture's address must be a web address,
    // and the text and the note stay within the limits a collection keeps.
    let clip = match &link.clip {
        Some(clip) => Some(super::collections::validated(clip)?),
        None => None,
    };
    (url != NEW_TAB).then(|| Link {
        title: link.title.clone(),
        url,
        visited_at: link.visited_at,
        clip,
    })
}
