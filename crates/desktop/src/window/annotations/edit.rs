use super::*;

/// What the Highlights page asks for.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum AnnotationEdit {
    /// A new note and colour for a highlight.
    Edit {
        id: u64,
        note: String,
        color: HighlightColor,
    },
    Delete(u64),
    /// Every highlight of a page, by its address.
    DeletePage(String),
    /// Opens the page of a highlight and scrolls to it.
    GoTo(u64),
    /// Writes every highlight to a Markdown file.
    Export,
    /// Puts every highlight on the clipboard as Markdown.
    Copy,
}

impl AnnotationEdit {
    pub(crate) fn parse<'a>(action: &str, field: &'a dyn Fn(&str) -> &'a str) -> Option<Self> {
        let value = field("value").trim();
        let id = |text: &str| text.trim().parse::<u64>().ok();
        Some(match action {
            "annotation-edit" => Self::Edit {
                id: id(field("id"))?,
                note: field("note")
                    .trim()
                    .chars()
                    .take(browser_core::ANNOTATION_NOTE_LIMIT)
                    .collect(),
                color: HighlightColor::from_key(field("color"))?,
            },
            "annotation-delete" => Self::Delete(id(value)?),
            "annotation-delete-page" => {
                Self::DeletePage(annotation_key(value).filter(|key| key == value)?)
            }
            "annotation-goto" => Self::GoTo(id(value)?),
            "annotation-export" => Self::Export,
            "annotation-copy" => Self::Copy,
            _ => return None,
        })
    }
}

impl BrowserWindow {
    /// Carries out a change asked for on the Highlights page.
    pub(crate) fn edit_annotations(
        &mut self,
        edit: AnnotationEdit,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.kind.is_private() {
            return;
        }
        let done = match edit {
            AnnotationEdit::Edit { id, note, color } => {
                let annotations = &mut self.profile.annotations;
                annotations.set_color(id, color) && annotations.set_note(id, &note)
            }
            AnnotationEdit::Delete(id) => self.profile.annotations.remove(id),
            AnnotationEdit::DeletePage(address) => self.profile.annotations.remove_page(&address),
            AnnotationEdit::GoTo(id) => {
                let address = self
                    .profile
                    .annotations
                    .find(id)
                    .map(|(page, _)| page.url.clone());
                if let Some(address) = address {
                    self.jump_to_annotation(id);
                    self.open_url(address, true, window, cx);
                    return;
                }
                false
            }
            AnnotationEdit::Export => {
                self.export_annotations(cx);
                return;
            }
            AnnotationEdit::Copy => {
                let text = browser_core::annotations_markdown(&self.profile.annotations.pages);
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
                self.internal_pages
                    .status("The highlights are on the clipboard as Markdown.", false);
                self.refresh_settings_page();
                return;
            }
        };
        if done {
            self.save_profile();
            self.repaint_annotations();
            self.internal_pages.status("Highlights updated.", false);
        } else {
            self.internal_pages
                .status("The highlights changed meanwhile: nothing was done.", true);
        }
        self.publish_internal_pages(cx);
        self.refresh_settings_page();
        cx.notify();
    }

    fn export_annotations(&mut self, cx: &mut Context<Self>) {
        let text = browser_core::annotations_markdown(&self.profile.annotations.pages);
        let folder = dirs::download_dir()
            .or_else(dirs::home_dir)
            .unwrap_or_else(|| std::path::PathBuf::from("."));
        let chosen = cx.prompt_for_new_path(&folder, Some("Sid highlights.md"));
        cx.spawn(async move |view, cx| {
            let Ok(Ok(Some(path))) = chosen.await else {
                return;
            };
            let saved = std::fs::write(&path, text);
            let _ = view.update(cx, |browser, _| {
                match saved {
                    Ok(()) => browser
                        .internal_pages
                        .status(format!("Highlights exported to {}.", path.display()), false),
                    Err(error) => browser.internal_pages.status(
                        format!("The highlights could not be exported: {error}"),
                        true,
                    ),
                }
                browser.refresh_settings_page();
            });
        })
        .detach();
    }
}
