pub(crate) mod sources;
mod view;

use gpui::{Context, PathPromptOptions, SharedString, Window};

use crate::app;

use super::{PickerMode, ProfilePicker, error_message};

struct Choices {
    bookmarks: bool,
    history: bool,
}

impl Default for Choices {
    fn default() -> Self {
        Self {
            bookmarks: true,
            history: true,
        }
    }
}

#[derive(Default)]
pub(super) struct Imports {
    generation: u64,
    choices: Choices,
    sources: Option<Vec<sources::Source>>,
    /// The source chosen in the list, which Import reads.
    selected: Option<usize>,
    busy: bool,
    report: Option<SharedString>,
}

impl Imports {
    pub(super) fn reset(&mut self) {
        *self = Self {
            generation: self.generation + 1,
            ..Default::default()
        };
    }
}

impl ProfilePicker {
    pub(super) fn discover_import_sources(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let task = cx
            .background_executor()
            .spawn(async { sources::discover() });
        let generation = self.imports.generation;
        cx.spawn_in(window, async move |view, cx| {
            let sources = task.await;
            let _ = view.update_in(cx, |picker, _, cx| {
                if picker.imports.generation == generation {
                    // The first source that has something to bring is chosen to begin with.
                    picker.imports.selected = sources
                        .iter()
                        .position(|source| source.bookmarks.is_some() || source.history.is_some());
                    picker.imports.sources = Some(sources);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn select_import_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let selected = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(
                crate::locale::t("Choose a browser bookmarks export or bookmarks data file").into(),
            ),
        });
        let generation = self.imports.generation;
        cx.spawn_in(window, async move |view, cx| {
            let Ok(result) = selected.await else { return };
            let _ = view.update_in(cx, |picker, window, cx| {
                if picker.imports.generation != generation {
                    return;
                }
                match result {
                    Ok(Some(paths)) => {
                        if let Some(path) = paths.into_iter().next() {
                            picker.import_source(
                                sources::Source::from_file(path),
                                true,
                                false,
                                window,
                                cx,
                            );
                        }
                    }
                    Ok(None) => {}
                    Err(error) => picker.show_error(std::io::Error::other(error.to_string()), cx),
                }
            });
        })
        .detach();
    }

    fn import_source(
        &mut self,
        source: sources::Source,
        bookmarks: bool,
        history: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let PickerMode::Import(id) = self.mode else {
            return;
        };
        if self.imports.busy {
            return;
        }
        self.imports.busy = true;
        self.imports.report = None;
        self.error = None;
        cx.notify();
        let generation = self.imports.generation;
        let folder = app::profile_folder(id, cx);
        let done = cx.background_executor().spawn(async move {
            let imported = source.read(bookmarks, history);
            crate::icons::bring_site_icons(&folder, &imported.icons);
            imported
        });
        cx.spawn_in(window, async move |view, cx| {
            let imported = done.await;
            let _ = view.update_in(cx, |picker, _, cx| {
                if picker.imports.generation != generation {
                    return;
                }
                picker.finish_import(id, imported, cx);
            });
        })
        .detach();
    }

    fn finish_import(&mut self, id: u64, imported: sources::Imported, cx: &mut Context<Self>) {
        self.imports.busy = false;
        let sources::Imported {
            name,
            bookmarks,
            history,
            errors,
            ..
        } = imported;
        if bookmarks.is_empty() && history.is_empty() && !errors.is_empty() {
            self.error = Some(errors.join("\n").into());
        } else {
            match app::import_profile_data(id, name, bookmarks, history, cx) {
                Ok((bookmarks, history)) => {
                    self.imports.report = Some(
                        format!("Added {bookmarks} bookmarks and {history} history entries.")
                            .into(),
                    );
                    if !errors.is_empty() {
                        self.error = Some(errors.join("\n").into());
                    }
                }
                Err(error) => self.show_error(error, cx),
            }
        }
        cx.notify();
    }
}
