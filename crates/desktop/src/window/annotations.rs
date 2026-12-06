//! Highlights and notes on the page that is open. The profile keeps them (`browser_core::Annotations`)
//! by the text they cover; the page script (`annotate.js`) reads the page's text, this window
//! finds each highlight in it (in Rust, off the main thread) and sends the places back to be
//! painted. The page cannot send anything to Sid, so the window asks: it asks again a few times
//! after a page loads, because pages change after they load, and gives up quietly. A private
//! window keeps none and paints none.

use std::time::Duration;

use browser_core::{
    Annotation, AnnotationFound, HighlightColor, TabId, annotation_key, locate_annotations,
};
use engine_cef::{AnnotateRequest, PageRequest};
use gpui::{AsyncWindowContext, Context, Timer, WeakEntity, Window};
use serde_json::{Value, json};

use super::{BrowserWindow, page_interaction::PageInteraction};

/// What the window remembers of highlights between one poll and the next.
#[derive(Default)]
pub(crate) struct AnnotationState {
    /// The tab and address the highlights were last painted for, so that each page is looked at
    /// once.
    handled: Option<(TabId, String)>,
    /// A highlight to scroll to once its page shows: where a click in the list leads.
    jump: Option<u64>,
}

/// How long the page is given to answer the script, and how long a note may be written.
const ANSWER: Duration = Duration::from_secs(8);
const NOTE_TIME: Duration = Duration::from_secs(600);

/// When the page is looked at again after its first painting: pages go on changing.
const LOOK_AGAIN: [Duration; 2] = [Duration::from_secs(2), Duration::from_secs(6)];

fn data(reply: &Value) -> Option<&Value> {
    reply
        .pointer("/result/value")
        .filter(|value| !value.is_null())
}

fn now_seconds() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

async fn command(
    page: &PageInteraction,
    world: i64,
    name: &'static str,
    arg: Value,
    timeout: Duration,
    cx: &mut AsyncWindowContext,
) -> Result<Value, String> {
    page.request(
        PageRequest::Annotate(AnnotateRequest::new(world, name, arg)),
        timeout,
        cx,
    )
    .await
}

/// What the script said the page's text was, and what it was at the time.
struct Read {
    text: String,
    version: u64,
}

fn read(reply: &Value) -> Option<Read> {
    let value = data(reply)?;
    Some(Read {
        text: value.get("text")?.as_str()?.to_owned(),
        version: value.get("version")?.as_u64()?,
    })
}

/// The payload that paints the annotations found in the text.
fn painting(version: u64, annotations: &[Annotation], found: &[(u64, AnnotationFound)]) -> Value {
    let items: Vec<Value> = found
        .iter()
        .filter_map(|(id, place)| {
            let annotation = annotations.iter().find(|annotation| annotation.id == *id)?;
            Some(json!({
                "id": id,
                "start": place.start,
                "end": place.end,
                "color": annotation.color.key(),
                "note": annotation.note,
            }))
        })
        .collect();
    json!({ "version": version, "items": items })
}

/// Reads the page, finds the highlights in its text and paints them, until the page holds still.
async fn paint(
    page: &PageInteraction,
    view: &WeakEntity<BrowserWindow>,
    cx: &mut AsyncWindowContext,
) -> Result<(), String> {
    let world = page.world(cx).await?;
    let mut painted_version = None;
    // The first painting, then a look again after each pause: the page may have changed.
    for pause in std::iter::once(Duration::ZERO).chain(LOOK_AGAIN) {
        if !pause.is_zero() {
            Timer::after(pause).await;
            let now = command(page, world, "version", Value::Null, ANSWER, cx).await?;
            let current = data(&now)
                .and_then(|value| value.get("version"))
                .and_then(Value::as_u64);
            if current.is_none() || current == painted_version {
                continue;
            }
        }
        for _ in 0..3 {
            let reply = command(page, world, "text", Value::Null, ANSWER, cx).await?;
            let Some(page_text) = read(&reply) else {
                return Ok(());
            };
            let address = page.address.clone();
            let annotations: Vec<Annotation> = view
                .update_in(cx, |browser, _, _| {
                    browser.profile.annotations.for_page(&address).to_vec()
                })
                .map_err(|error| error.to_string())?;
            if annotations.is_empty() {
                command(page, world, "clear", Value::Null, ANSWER, cx).await?;
                return Ok(());
            }
            let version = page_text.version;
            let found = {
                let annotations = annotations.clone();
                cx.background_executor()
                    .spawn(async move { locate_annotations(&page_text.text, &annotations) })
                    .await
            };
            let reply = command(
                page,
                world,
                "paint",
                painting(version, &annotations, &found),
                ANSWER,
                cx,
            )
            .await?;
            match data(&reply) {
                Some(answer) if answer["ok"] == json!(true) => {
                    painted_version = Some(version);
                    break;
                }
                // The page changed while the text was being matched: read it again.
                Some(answer) if answer["stale"] == json!(true) => {
                    Timer::after(Duration::from_millis(400)).await;
                }
                // A page that cannot paint highlights has nothing more to try.
                _ => return Ok(()),
            }
        }
        // A highlight asked for from the list: scroll to it once it is painted.
        let jump = view
            .update_in(cx, |browser, _, _| browser.annotations.jump.take())
            .map_err(|error| error.to_string())?;
        if let Some(id) = jump {
            command(page, world, "jump", json!(id), ANSWER, cx).await?;
        }
    }
    Ok(())
}

impl BrowserWindow {
    /// Paints the highlights of the page that is open, once for each page and tab: called as
    /// often as the window polls, and quick when there is nothing to do.
    pub(super) fn sync_annotations(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.kind.is_private() || self.full_agent {
            return;
        }
        let Some(tab) = self.tabs.active() else {
            return;
        };
        if tab.navigation.loading
            || self
                .annotations
                .handled
                .as_ref()
                .is_some_and(|(id, address)| *id == tab.id && *address == tab.address)
        {
            return;
        }
        let (id, address) = (tab.id, tab.address.clone());
        self.annotations.handled = Some((id, address.clone()));
        if !self.profile.annotations.has_page(&address) || !self.engine.has_page(id) {
            return;
        }
        self.paint_annotations(id, address, window, cx);
    }

    fn paint_annotations(
        &mut self,
        tab: TabId,
        address: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let page = PageInteraction {
            view: cx.entity().downgrade(),
            tab,
            address,
        };
        cx.spawn_in(window, async move |view, cx| {
            // A page that cannot be read or painted stays as it is.
            let _ = paint(&page, &view, cx).await;
        })
        .detach();
    }

    /// Makes the page be looked at again: after a highlight is added, changed or taken away.
    pub(crate) fn repaint_annotations(&mut self) {
        self.annotations.handled = None;
    }

    /// Asks that the highlight with this id be scrolled to when its page shows.
    pub(crate) fn jump_to_annotation(&mut self, id: u64) {
        self.annotations.jump = Some(id);
        self.annotations.handled = None;
    }

    /// Highlights the text selected on the page that is open, in a colour, and with a note when
    /// asked to: a small editor opens on the page for it. `fallback` is the text the page menu
    /// saw selected, for when the page script cannot read the selection itself.
    pub(crate) fn highlight_selection(
        &mut self,
        color: HighlightColor,
        with_note: bool,
        fallback: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.kind.is_private() {
            return;
        }
        let Some((tab, address, title)) = self
            .tabs
            .active()
            .map(|tab| (tab.id, tab.address.clone(), tab.title.clone()))
        else {
            return;
        };
        if annotation_key(&address).is_none() {
            return;
        }
        let page = PageInteraction {
            view: cx.entity().downgrade(),
            tab,
            address: address.clone(),
        };
        let labels = json!({
            "title": crate::locale::t("Note"),
            "save": crate::locale::t("Save"),
            "cancel": crate::locale::t("Cancel"),
        });
        cx.spawn_in(window, async move |view, cx| {
            let Ok(world) = page.world(cx).await else {
                return;
            };
            let anchor = command(&page, world, "anchor", Value::Null, ANSWER, cx)
                .await
                .ok()
                .and_then(|reply| data(&reply).cloned());
            let text = |name: &str| {
                anchor
                    .as_ref()
                    .and_then(|anchor| anchor.get(name))
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned()
            };
            let (exact, prefix, suffix) = match &anchor {
                Some(_) => (text("exact"), text("prefix"), text("suffix")),
                // The page menu's own reading of the selection, with nothing around it.
                None => (fallback, String::new(), String::new()),
            };
            let added = view.update_in(cx, |browser, _, _| {
                let id = browser.profile.annotations.add(
                    &address,
                    &title,
                    (&exact, &prefix, &suffix),
                    color,
                    "",
                    now_seconds(),
                );
                if id.is_some() {
                    browser.save_profile();
                    browser.repaint_annotations();
                }
                id
            });
            let Ok(Some(id)) = added else {
                return;
            };
            if !with_note {
                return;
            }
            write_note(&page, &view, world, id, labels, cx).await;
        })
        .detach();
    }
}

/// Opens the note editor on the page and waits for it to be saved or cancelled, asking the
/// page how it is doing every half second, until the person leaves the page or ten minutes pass.
async fn write_note(
    page: &PageInteraction,
    view: &WeakEntity<BrowserWindow>,
    world: i64,
    id: u64,
    labels: Value,
    cx: &mut AsyncWindowContext,
) {
    let opened = command(
        page,
        world,
        "edit",
        json!({ "note": "", "labels": labels }),
        ANSWER,
        cx,
    )
    .await;
    if opened.is_err() {
        return;
    }
    let mut waited = Duration::ZERO;
    while waited < NOTE_TIME {
        Timer::after(Duration::from_millis(500)).await;
        waited += Duration::from_millis(500);
        let Ok(reply) = command(page, world, "poll", Value::Null, ANSWER, cx).await else {
            return;
        };
        let Some(state) = data(&reply) else {
            // The editor is gone without an answer: the page was reloaded.
            return;
        };
        match state["state"].as_str() {
            Some("saved") => {
                let note = state["note"].as_str().unwrap_or_default().to_owned();
                let _ = view.update_in(cx, |browser, _, _| {
                    if browser.profile.annotations.set_note(id, &note) {
                        browser.save_profile();
                        browser.repaint_annotations();
                    }
                });
                return;
            }
            Some("cancelled") => return,
            _ => {}
        }
    }
}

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

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(
        action: &str,
        pairs: &'static [(&'static str, &'static str)],
    ) -> Option<AnnotationEdit> {
        let field = move |name: &str| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map_or("", |(_, value)| *value)
        };
        AnnotationEdit::parse(action, &field)
    }

    #[test]
    fn page_forms_become_changes_to_highlights() {
        assert_eq!(
            parse(
                "annotation-edit",
                &[("id", "4"), ("note", "  remember "), ("color", "blue")]
            ),
            Some(AnnotationEdit::Edit {
                id: 4,
                note: "remember".into(),
                color: HighlightColor::Blue
            })
        );
        assert_eq!(
            parse("annotation-edit", &[("id", "4"), ("color", "red")]),
            None
        );
        assert_eq!(
            parse("annotation-edit", &[("id", "x"), ("color", "blue")]),
            None
        );
        assert_eq!(
            parse("annotation-delete", &[("value", "9")]),
            Some(AnnotationEdit::Delete(9))
        );
        assert_eq!(parse("annotation-delete", &[("value", "")]), None);
        assert_eq!(
            parse("annotation-goto", &[("value", "2")]),
            Some(AnnotationEdit::GoTo(2))
        );
        assert_eq!(
            parse("annotation-export", &[("value", "export")]),
            Some(AnnotationEdit::Export)
        );
        assert_eq!(
            parse("annotation-copy", &[("value", "copy")]),
            Some(AnnotationEdit::Copy)
        );
        assert_eq!(parse("annotation-other", &[("value", "1")]), None);
    }

    #[test]
    fn a_page_is_named_by_its_own_address_and_nothing_else() {
        assert_eq!(
            parse(
                "annotation-delete-page",
                &[("value", "https://example.com/a?x=1")]
            ),
            Some(AnnotationEdit::DeletePage(
                "https://example.com/a?x=1".into()
            ))
        );
        // An address with a fragment is not how pages are kept: it names nothing.
        assert_eq!(
            parse(
                "annotation-delete-page",
                &[("value", "https://example.com/a#x")]
            ),
            None
        );
        assert_eq!(
            parse("annotation-delete-page", &[("value", "about:blank")]),
            None
        );
    }

    #[test]
    fn the_script_is_told_where_each_highlight_is_and_how_to_paint_it() {
        let annotation = Annotation {
            id: 3,
            exact: "quick".into(),
            prefix: "The ".into(),
            suffix: " fox".into(),
            note: "a note".into(),
            color: HighlightColor::Pink,
            created_at: 1,
        };
        let found = [
            (
                3,
                AnnotationFound {
                    start: 4,
                    end: 9,
                    exact: true,
                },
            ),
            (
                8,
                AnnotationFound {
                    start: 0,
                    end: 1,
                    exact: true,
                },
            ),
        ];
        let payload = painting(12, &[annotation], &found);
        assert_eq!(payload["version"], json!(12));
        // One that is no longer in the profile is left out.
        assert_eq!(payload["items"].as_array().unwrap().len(), 1);
        assert_eq!(
            payload["items"][0],
            json!({"id": 3, "start": 4, "end": 9, "color": "pink", "note": "a note"})
        );
    }

    #[test]
    fn what_the_script_reads_comes_back_as_text_and_a_version() {
        let reply = json!({"result": {"type": "object", "value": {"text": "a b", "version": 2, "truncated": false}}});
        let read = read(&reply).unwrap();
        assert_eq!((read.text.as_str(), read.version), ("a b", 2));
        assert!(super::read(&json!({"result": {"type": "object", "value": null}})).is_none());
        assert!(super::read(&json!({})).is_none());
    }
}
