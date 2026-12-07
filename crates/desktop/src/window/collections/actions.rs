use super::*;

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
}
