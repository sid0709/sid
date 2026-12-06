//! Collections in the window: what the Collections page asks for (a collection made, renamed,
//! deleted or reordered, an item edited, moved or removed, a file written, text copied), and what
//! the page menu adds. The model is `browser_core::collections`; the collections live in the
//! bookmarks, so a change is saved like any other change to them.

use std::{
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

use browser_core::collections;
use gpui::{ClipboardItem, Context, Window};

use super::BrowserWindow;

/// The files a collection can be exported to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ExportFormat {
    Markdown,
    Html,
    Csv,
}

impl ExportFormat {
    fn parse(word: &str) -> Option<Self> {
        match word {
            "markdown" => Some(Self::Markdown),
            "html" => Some(Self::Html),
            "csv" => Some(Self::Csv),
            _ => None,
        }
    }

    fn extension(self) -> &'static str {
        match self {
            Self::Markdown => "md",
            Self::Html => "html",
            Self::Csv => "csv",
        }
    }
}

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

fn place(text: &str, limit: usize) -> Option<usize> {
    text.trim().parse().ok().filter(|place| *place < limit)
}

fn collection_place(text: &str) -> Option<usize> {
    place(text, collections::MAX_COLLECTIONS)
}

fn item_place(text: &str) -> Option<usize> {
    place(text, collections::MAX_ITEMS)
}

fn address(text: &str) -> Option<String> {
    let text = text.trim();
    (!text.is_empty() && text.len() <= 4096).then(|| text.to_owned())
}

fn name(text: &str) -> Option<String> {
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

/// What the page menu clips.
pub(crate) enum Clipping {
    /// The page that is open.
    Page,
    /// A link on it, by its address.
    Link(String),
    /// The text selected on it.
    Selection(String),
    /// A picture on it, by its address.
    Image(String),
}

fn now_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

/// A file name that is safe on every system, from a collection's name.
fn file_stem(name: &str) -> String {
    let stem: String = name
        .chars()
        .map(|character| {
            if character.is_control() || "/\\:*?\"<>|".contains(character) {
                '_'
            } else {
                character
            }
        })
        .collect();
    let stem = stem.trim().trim_matches('.');
    if stem.is_empty() {
        "Sid collection".to_owned()
    } else {
        stem.chars().take(80).collect()
    }
}

impl BrowserWindow {
    /// The name a collection made from the page menu gets: one no other has.
    fn new_collection_name(&self) -> String {
        collections::unique_name(&self.profile.bookmarks, crate::locale::t("New collection"))
    }

    /// Names a collection for the page menu, with how many it holds.
    pub(crate) fn collection_names(&self) -> Vec<(usize, String)> {
        collections::list(&self.profile.bookmarks)
            .into_iter()
            .map(|collection| (collection.index, collection.title.to_owned()))
            .collect()
    }

    /// Adds what the page menu clips to a collection; a new one, named for the purpose, when
    /// none is given. Private windows keep nothing, so they add nothing.
    pub(crate) fn clip_to_collection(
        &mut self,
        clipping: Clipping,
        collection: Option<usize>,
        cx: &mut Context<Self>,
    ) {
        if self.kind.is_private() {
            return;
        }
        let Some((title, page)) = self
            .tabs
            .active()
            .map(|tab| (tab.title.clone(), tab.address.clone()))
        else {
            return;
        };
        let now = now_seconds();
        let item = match &clipping {
            Clipping::Page => collections::page_item(&title, &page, "", now),
            Clipping::Link(link) => collections::page_item(link, link, "", now),
            Clipping::Selection(text) => collections::text_item(&title, &page, text, now),
            Clipping::Image(image) => collections::image_item(&title, &page, image, now),
        };
        let Some(item) = item else {
            self.internal_pages
                .status("Only web pages can be added to a collection.", true);
            return;
        };
        let index = match collection {
            Some(index) => Some(index),
            None => {
                let name = self.new_collection_name();
                collections::create(
                    &mut self.profile.bookmarks,
                    crate::locale::t("Collections"),
                    &name,
                )
            }
        };
        let added = index
            .and_then(|index| collections::add(&mut self.profile.bookmarks, index, item))
            .is_some();
        if added {
            self.save_profile();
            self.internal_pages
                .status("Added to the collection.", false);
        } else {
            self.internal_pages.status(
                "The collection could not take it: it is full, or it was changed meanwhile.",
                true,
            );
        }
        self.publish_internal_pages(cx);
        self.refresh_settings_page();
        cx.notify();
    }

    /// Carries out a change asked for on the Collections page.
    pub(crate) fn edit_collections(
        &mut self,
        edit: CollectionEdit,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.kind.is_private() {
            return;
        }
        let root_title = crate::locale::t("Collections");
        let bookmarks = &mut self.profile.bookmarks;
        let done = match edit {
            CollectionEdit::Create(name) => {
                collections::create(bookmarks, root_title, &name).is_some()
            }
            CollectionEdit::Rename { index, name } => collections::rename(bookmarks, index, &name),
            CollectionEdit::Delete(index) => collections::delete(bookmarks, index),
            CollectionEdit::MoveCollection { from, to } => {
                collections::move_collection(bookmarks, from, to)
            }
            CollectionEdit::EditItem {
                collection,
                item,
                url,
                title,
                note,
                to,
            } => {
                collections::edit_item(bookmarks, collection, item, &url, &title, &note)
                    && to.is_none_or(|to| {
                        to == collection
                            || collections::transfer_item(bookmarks, collection, item, &url, to)
                    })
            }
            CollectionEdit::RemoveItem {
                collection,
                item,
                url,
            } => collections::remove_item(bookmarks, collection, item, &url),
            CollectionEdit::MoveItem {
                collection,
                from,
                to,
            } => collections::move_item(bookmarks, collection, from, to),
            CollectionEdit::Export { collection, format } => {
                self.export_collections(collection, format, cx);
                return;
            }
            CollectionEdit::Copy(collection) => {
                self.copy_collections(collection, cx);
                return;
            }
            CollectionEdit::ShareItem {
                collection,
                item,
                url,
            } => {
                self.share_collection_item(collection, item, &url, window, cx);
                return;
            }
        };
        if done {
            self.save_profile();
            self.internal_pages.status("Collections updated.", false);
        } else {
            self.internal_pages
                .status("The collections changed meanwhile: nothing was done.", true);
        }
        self.publish_internal_pages(cx);
        self.refresh_settings_page();
        cx.notify();
    }

    /// A collection (or all, with none) as text in a format, and a name for its file.
    fn collection_text(
        &self,
        collection: Option<usize>,
        format: ExportFormat,
    ) -> Option<(String, String)> {
        let bookmarks = &self.profile.bookmarks;
        Some(match collection {
            None => (
                "Sid collections".to_owned(),
                match format {
                    ExportFormat::Markdown => collections::markdown_all(bookmarks),
                    ExportFormat::Html => collections::html_all(bookmarks),
                    ExportFormat::Csv => collections::csv_all(bookmarks),
                },
            ),
            Some(index) => {
                let found = collections::get(bookmarks, index)?;
                (
                    found.title.to_owned(),
                    match format {
                        ExportFormat::Markdown => collections::markdown(found.title, found.items),
                        ExportFormat::Html => collections::html(found.title, found.items),
                        ExportFormat::Csv => collections::csv(found.title, found.items),
                    },
                )
            }
        })
    }

    fn export_collections(
        &mut self,
        collection: Option<usize>,
        format: ExportFormat,
        cx: &mut Context<Self>,
    ) {
        let Some((name, mut text)) = self.collection_text(collection, format) else {
            self.internal_pages
                .status("The collections changed meanwhile: nothing was done.", true);
            self.refresh_settings_page();
            return;
        };
        if format == ExportFormat::Csv {
            // A spreadsheet reads a file as the system's own text unless it is told otherwise.
            text.insert(0, '\u{feff}');
        }
        let folder = dirs::download_dir()
            .or_else(dirs::home_dir)
            .unwrap_or_else(|| PathBuf::from("."));
        let suggested = format!("{}.{}", file_stem(&name), format.extension());
        let chosen = cx.prompt_for_new_path(&folder, Some(suggested.as_str()));
        cx.spawn(async move |view, cx| {
            let Ok(Ok(Some(path))) = chosen.await else {
                return;
            };
            let saved = std::fs::write(&path, text);
            let _ = view.update(cx, |browser, _| {
                match saved {
                    Ok(()) => browser
                        .internal_pages
                        .status(format!("Collection exported to {}.", path.display()), false),
                    Err(error) => browser.internal_pages.status(
                        format!("The collection could not be exported: {error}"),
                        true,
                    ),
                }
                browser.refresh_settings_page();
            });
        })
        .detach();
    }

    fn copy_collections(&mut self, collection: Option<usize>, cx: &mut Context<Self>) {
        match self.collection_text(collection, ExportFormat::Markdown) {
            Some((_, text)) => {
                cx.write_to_clipboard(ClipboardItem::new_string(text));
                self.internal_pages
                    .status("The collection is on the clipboard as Markdown.", false);
            }
            None => self
                .internal_pages
                .status("The collections changed meanwhile: nothing was done.", true),
        }
        self.refresh_settings_page();
    }

    fn share_collection_item(
        &mut self,
        collection: usize,
        item: usize,
        url: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let found = collections::get(&self.profile.bookmarks, collection)
            .and_then(|found| found.items.get(item))
            .filter(|link| link.url == url)
            .map(|link| (link.title.clone(), link.url.clone()));
        let Some((title, address)) = found else {
            self.internal_pages
                .status("The collections changed meanwhile: nothing was done.", true);
            self.refresh_settings_page();
            return;
        };
        if let Err(error) = crate::app::share::show(window, &title, &address, cx) {
            self.internal_pages
                .status(format!("Could not share this page: {error}"), true);
            self.refresh_settings_page();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(
        action: &str,
        pairs: &'static [(&'static str, &'static str)],
    ) -> Option<CollectionEdit> {
        let field = move |name: &str| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map_or("", |(_, value)| *value)
        };
        CollectionEdit::parse(action, &field)
    }

    #[test]
    fn page_forms_become_collection_changes() {
        assert_eq!(
            parse("collection-create", &[("name", "  Trips ")]),
            Some(CollectionEdit::Create("Trips".into()))
        );
        assert_eq!(parse("collection-create", &[("name", "   ")]), None);
        assert_eq!(
            parse("collection-rename", &[("index", "2"), ("name", "Food")]),
            Some(CollectionEdit::Rename {
                index: 2,
                name: "Food".into()
            })
        );
        assert_eq!(
            parse("collection-delete", &[("value", "3")]),
            Some(CollectionEdit::Delete(3))
        );
        assert_eq!(parse("collection-delete", &[("value", "x")]), None);
        assert_eq!(
            parse("collection-move", &[("value", "3/0")]),
            Some(CollectionEdit::MoveCollection { from: 3, to: 0 })
        );
        assert_eq!(parse("collection-move", &[("value", "3")]), None);
        assert_eq!(
            parse("collection-item-move", &[("value", "1/4/2")]),
            Some(CollectionEdit::MoveItem {
                collection: 1,
                from: 4,
                to: 2
            })
        );
        assert_eq!(parse("collection-item-move", &[("value", "1/4/2/9")]), None);
        assert_eq!(parse("collection-item-move", &[("value", "1/4")]), None);
    }

    #[test]
    fn an_item_is_named_by_its_place_and_its_address_and_limits_are_kept() {
        let edit = parse(
            "collection-item-edit",
            &[
                ("collection", "1"),
                ("item", "2"),
                ("url", "https://example.com/a"),
                ("title", " T "),
                ("note", " n "),
                ("to", ""),
            ],
        );
        assert_eq!(
            edit,
            Some(CollectionEdit::EditItem {
                collection: 1,
                item: 2,
                url: "https://example.com/a".into(),
                title: "T".into(),
                note: "n".into(),
                to: None
            })
        );
        assert!(matches!(
            parse(
                "collection-item-edit",
                &[
                    ("collection", "1"),
                    ("item", "2"),
                    ("url", "https://example.com/a"),
                    ("to", "0"),
                ],
            ),
            Some(CollectionEdit::EditItem { to: Some(0), .. })
        ));
        // No address: no change, and a place past the limits is no place.
        assert_eq!(
            parse(
                "collection-item-remove",
                &[("collection", "1"), ("item", "2")]
            ),
            None
        );
        assert_eq!(
            parse(
                "collection-item-remove",
                &[
                    ("collection", "1"),
                    ("item", "500"),
                    ("url", "https://example.com/")
                ]
            ),
            None
        );
        assert_eq!(
            parse(
                "collection-item-remove",
                &[
                    ("collection", "1"),
                    ("item", "499"),
                    ("url", "https://example.com/")
                ]
            ),
            Some(CollectionEdit::RemoveItem {
                collection: 1,
                item: 499,
                url: "https://example.com/".into()
            })
        );
        assert!(matches!(
            parse(
                "collection-item-edit",
                &[
                    ("collection", "1"),
                    ("item", "2"),
                    ("url", "https://example.com/"),
                    ("to", "nope")
                ]
            ),
            None
        ));
    }

    #[test]
    fn exports_name_one_collection_or_all_and_a_known_format() {
        assert_eq!(
            parse("collection-export", &[("value", "all:markdown")]),
            Some(CollectionEdit::Export {
                collection: None,
                format: ExportFormat::Markdown
            })
        );
        assert_eq!(
            parse("collection-export", &[("value", "4:csv")]),
            Some(CollectionEdit::Export {
                collection: Some(4),
                format: ExportFormat::Csv
            })
        );
        assert_eq!(parse("collection-export", &[("value", "4:pdf")]), None);
        assert_eq!(parse("collection-export", &[("value", "markdown")]), None);
        assert_eq!(
            parse("collection-copy", &[("value", "all")]),
            Some(CollectionEdit::Copy(None))
        );
        assert_eq!(
            parse("collection-copy", &[("value", "2")]),
            Some(CollectionEdit::Copy(Some(2)))
        );
        assert_eq!(parse("collection-copy", &[("value", "")]), None);
        assert_eq!(parse("collection-unknown", &[("value", "1")]), None);
    }

    #[test]
    fn a_file_is_named_from_the_collection_without_anything_a_system_refuses() {
        assert_eq!(file_stem("Trips"), "Trips");
        assert_eq!(file_stem("a/b\\c:d*e?f\"g<h>i|j"), "a_b_c_d_e_f_g_h_i_j");
        assert_eq!(file_stem("  ..  "), "Sid collection");
        assert_eq!(file_stem(""), "Sid collection");
        assert_eq!(file_stem(&"x".repeat(300)).chars().count(), 80);
        assert_eq!(ExportFormat::Html.extension(), "html");
    }
}
