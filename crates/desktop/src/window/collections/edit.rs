use super::*;

/// A change asked for on the Collections page. A collection is named by its place among them,
/// an item by its place in its collection and, for the ones that destroy or change it, by its
/// address too, so that a page that is out of date changes nothing.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum CollectionEdit {
    Create(String),
    Rename {
        index: usize,
        name: String,
    },
    Delete(usize),
    MoveCollection {
        from: usize,
        to: usize,
    },
    EditItem {
        collection: usize,
        item: usize,
        url: String,
        title: String,
        note: String,
        /// Another collection to move it to.
        to: Option<usize>,
    },
    RemoveItem {
        collection: usize,
        item: usize,
        url: String,
    },
    MoveItem {
        collection: usize,
        from: usize,
        to: usize,
    },
    /// Writes a collection, or all of them (none), to a file.
    Export {
        collection: Option<usize>,
        format: ExportFormat,
    },
    /// Puts a collection, or all of them (none), on the clipboard as Markdown.
    Copy(Option<usize>),
    /// Shares the page of an item through the system's share UI.
    ShareItem {
        collection: usize,
        item: usize,
        url: String,
    },
}

pub(super) fn place(text: &str, limit: usize) -> Option<usize> {
    text.trim().parse().ok().filter(|place| *place < limit)
}

fn collection_place(text: &str) -> Option<usize> {
    place(text, collections::MAX_COLLECTIONS)
}

fn item_place(text: &str) -> Option<usize> {
    place(text, collections::MAX_ITEMS)
}

pub(super) fn address(text: &str) -> Option<String> {
    let text = text.trim();
    (!text.is_empty() && text.len() <= 4096).then(|| text.to_owned())
}

pub(super) fn name(text: &str) -> Option<String> {
    let text = text.trim();
    (!text.is_empty()).then(|| text.chars().take(collections::LONGEST_NAME).collect())
}

/// `all`, or the place of one collection.
fn target(text: &str) -> Option<Option<usize>> {
    match text.trim() {
        "all" => Some(None),
        other => collection_place(other).map(Some),
    }
}

impl CollectionEdit {
    pub(crate) fn parse<'a>(action: &str, field: &'a dyn Fn(&str) -> &'a str) -> Option<Self> {
        let value = field("value").trim();
        let trimmed = |name: &str, longest: usize| -> String {
            field(name).trim().chars().take(longest).collect()
        };
        Some(match action {
            "collection-create" => Self::Create(name(field("name"))?),
            "collection-rename" => Self::Rename {
                index: collection_place(field("index"))?,
                name: name(field("name"))?,
            },
            "collection-delete" => Self::Delete(collection_place(value)?),
            "collection-move" => {
                let (from, to) = value.split_once('/')?;
                Self::MoveCollection {
                    from: collection_place(from)?,
                    to: collection_place(to)?,
                }
            }
            "collection-item-edit" => Self::EditItem {
                collection: collection_place(field("collection"))?,
                item: item_place(field("item"))?,
                url: address(field("url"))?,
                title: trimmed("title", 400),
                note: trimmed("note", collections::LONGEST_NOTE),
                to: match field("to").trim() {
                    "" => None,
                    other => Some(collection_place(other)?),
                },
            },
            "collection-item-remove" => Self::RemoveItem {
                collection: collection_place(field("collection"))?,
                item: item_place(field("item"))?,
                url: address(field("url"))?,
            },
            "collection-item-move" => {
                let mut parts = value.split('/');
                let moved = Self::MoveItem {
                    collection: collection_place(parts.next()?)?,
                    from: item_place(parts.next()?)?,
                    to: item_place(parts.next()?)?,
                };
                if parts.next().is_some() {
                    return None;
                }
                moved
            }
            "collection-item-share" => Self::ShareItem {
                collection: collection_place(field("collection"))?,
                item: item_place(field("item"))?,
                url: address(field("url"))?,
            },
            "collection-export" => {
                let (which, format) = value.split_once(':')?;
                Self::Export {
                    collection: target(which)?,
                    format: ExportFormat::parse(format)?,
                }
            }
            "collection-copy" => Self::Copy(target(value)?),
            _ => return None,
        })
    }
}
