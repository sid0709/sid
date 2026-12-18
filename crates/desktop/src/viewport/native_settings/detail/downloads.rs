//! The downloads of this session: each with its name, where it is or why it waits, how far it got,
//! and what can be done with it (keep or discard one held for an answer, pause or resume and
//! cancel one under way, retry one that failed, open or show a finished one, and always open its
//! type). A finished file can be dragged out to another app by the file at its start. Its rows
//! and words are the page's (`pages/settings/library.rs`).

use std::path::Path;

use browser_core::{DownloadPreferences, automatic_download_type};
use design_ui::{Row, Ui, Value, icon};
use engine_cef::{Download, DownloadState};
use gpui::{AnyElement, Context, IntoElement, Render, SharedString, Window, div, prelude::*, px};

use super::super::{
    Look,
    parts::{button, card, group, link_row, plain, row},
    wire::{confirm_sheet, go, open_sheet, set},
};
use crate::{
    locale::{phrase, t},
    pages::PageSnapshot,
    window::BrowserWindow,
};

/// The sheet that asks before a type of file is always opened: the word before the type.
const AUTO_OPEN: &str = "download-auto-open:";

/// What the system calls showing a file in its folder.
const REVEAL: &str = if cfg!(target_os = "macos") {
    "Show in Finder"
} else {
    "Show in Folder"
};

pub(super) fn render(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    let (tk, medium) = (look.tk, look.medium);
    let items = look.browser.session_downloads();
    let rows = if items.is_empty() {
        vec![row(tk, medium, t("No downloads yet"), None, Vec::new())]
    } else {
        items
            .iter()
            .map(|item| download(look, cx, item, &snap.preferences.downloads))
            .collect()
    };
    vec![
        card(
            tk,
            vec![link_row(
                tk,
                medium,
                "download-settings",
                (t("Download settings").into(), None),
                None,
                go(cx, "sid://settings/downloads"),
            )],
        )
        .into_any_element(),
        group(tk, t("Downloads this session"), "", card(tk, rows)).into_any_element(),
    ]
}

/// The sheet that asks before the type of a download is always opened.
pub(super) fn sheet(
    _: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Option<AnyElement> {
    let open: &str = look.browser.settings_sheet.as_ref()?;
    let kind = open.strip_prefix(AUTO_OPEN)?;
    Some(confirm_sheet(
        look,
        cx,
        ("download-auto-open", kind.to_owned()),
        (
            "Always open this type",
            "Future downloads of this type will open in the system’s default app.",
        ),
    ))
}

fn download(
    look: &Look,
    cx: &Context<BrowserWindow>,
    item: &Download,
    preferences: &DownloadPreferences,
) -> AnyElement {
    let (tk, medium) = (look.tk, look.medium);
    let (name, status) = summary(item);
    let detail = match item.warning {
        Some(warning) => t(warning.reason()).to_owned(),
        None => item.path.clone(),
    };
    let mut controls = vec![Value::new(plain(tk), status).into_any_element()];
    for (verb, label) in buttons(item) {
        controls.push(
            button(
                tk,
                medium,
                SharedString::from(format!("download-{verb}-{}", item.id)),
                t(label),
                set(cx, "download", format!("{verb}:{}", item.id)),
            )
            .into_any_element(),
        );
    }
    if let Some(kind) = always_opens(item, preferences) {
        controls.push(
            button(
                tk,
                medium,
                SharedString::from(format!("download-auto-open-{}", item.id)),
                t("Always open this type"),
                open_sheet(cx, format!("{AUTO_OPEN}{kind}")),
            )
            .into_any_element(),
        );
    }
    let shown = Row::new(Ui { tk, medium }, name)
        .detail(detail)
        .controls(controls);
    if draggable(item) {
        shown.lead(handle(look, cx, item.id)).into_any_element()
    } else {
        shown.into_any_element()
    }
}

/// What a download is called, and how it stands.
fn summary(item: &Download) -> (String, String) {
    let status = match item.state {
        _ if item.warning.is_some() => t("Waiting for your answer").to_owned(),
        DownloadState::Pending | DownloadState::Receiving(_) if item.paused => {
            t("Paused").to_owned()
        }
        DownloadState::Pending => t("Waiting").to_owned(),
        DownloadState::Receiving(percent) if percent >= 0 => phrase("{}% downloaded", &[&percent]),
        DownloadState::Receiving(_) => t("Downloading").to_owned(),
        DownloadState::Complete => t("Complete").to_owned(),
        DownloadState::Canceled => t("Canceled").to_owned(),
        DownloadState::Interrupted => t("Interrupted").to_owned(),
    };
    let name = if item.name.is_empty() {
        t("File").to_owned()
    } else {
        item.name.clone()
    };
    (name, status)
}

/// The buttons a download has for its state, each as the verb it sends and what it says: keep or
/// discard one held for an answer, pause or resume and cancel one under way, retry a failed one,
/// open or show a finished one.
fn buttons(item: &Download) -> Vec<(&'static str, &'static str)> {
    if item.warning.is_some() {
        return vec![("discard", "Discard"), ("keep", "Keep")];
    }
    match item.state {
        DownloadState::Pending | DownloadState::Receiving(_) => vec![
            if item.paused {
                ("resume", "Resume")
            } else {
                ("pause", "Pause")
            },
            ("cancel", "Cancel"),
        ],
        DownloadState::Canceled | DownloadState::Interrupted if !item.url.is_empty() => {
            vec![("retry", "Retry")]
        }
        DownloadState::Complete => vec![("open", "Open"), ("reveal", REVEAL)],
        _ => Vec::new(),
    }
}

/// The type of a finished download that is not always opened yet, when it is one that can be.
fn always_opens(item: &Download, preferences: &DownloadPreferences) -> Option<&'static str> {
    if item.state != DownloadState::Complete {
        return None;
    }
    automatic_download_type(Path::new(&item.path))
        .filter(|kind| !preferences.auto_open_types.contains(*kind))
}

/// Whether the file can be dragged out to another app: a finished one the system lets Sid drag.
fn draggable(item: &Download) -> bool {
    cfg!(any(target_os = "macos", target_os = "windows"))
        && item.state == DownloadState::Complete
        && item.warning.is_none()
        && Path::new(&item.path).is_absolute()
}

/// What a finished file is dragged by.
struct Dragged;

/// What follows the pointer while a file is dragged out: nothing, the system shows the file.
struct Nothing;

impl Render for Nothing {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

/// The icon at the start of a finished file, which it is dragged out by.
fn handle(look: &Look, cx: &Context<BrowserWindow>, id: u32) -> AnyElement {
    let browser = cx.entity();
    div()
        .id(("download-drag", id as usize))
        .cursor_grab()
        .child(icon("settings/download", px(16.), look.tk.ink_icon))
        .on_drag(Dragged, move |_, _, window, cx| {
            browser.update(cx, |view, cx| view.drag_download_out(id, window, cx));
            cx.new(|_| Nothing)
        })
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn download(state: DownloadState) -> Download {
        Download::new(
            7,
            "report.pdf",
            "/Users/me/Downloads/report.pdf",
            "https://example.com/report.pdf",
            state,
        )
    }

    #[test]
    fn a_download_has_the_buttons_its_state_calls_for() {
        let verbs = |item: &Download| -> Vec<&str> {
            buttons(item).into_iter().map(|button| button.0).collect()
        };
        assert_eq!(
            verbs(&download(DownloadState::Receiving(40))),
            ["pause", "cancel"]
        );
        let mut paused = download(DownloadState::Receiving(40));
        paused.paused = true;
        assert_eq!(verbs(&paused), ["resume", "cancel"]);
        assert_eq!(
            verbs(&download(DownloadState::Pending)),
            ["pause", "cancel"]
        );
        assert_eq!(
            verbs(&download(DownloadState::Complete)),
            ["open", "reveal"]
        );
        assert_eq!(verbs(&download(DownloadState::Canceled)), ["retry"]);
        assert_eq!(verbs(&download(DownloadState::Interrupted)), ["retry"]);
        // With nowhere to fetch it again, a stopped one has none.
        let mut gone = download(DownloadState::Canceled);
        gone.url.clear();
        assert!(verbs(&gone).is_empty());
    }

    #[test]
    fn a_download_held_for_an_answer_is_kept_or_discarded_and_nothing_else() {
        let mut held = download(DownloadState::Complete);
        held.warning = Some(browser_core::DownloadWarning::Dangerous);
        let verbs: Vec<&str> = buttons(&held).into_iter().map(|button| button.0).collect();
        assert_eq!(verbs, ["discard", "keep"]);
        assert_eq!(summary(&held).1, "Waiting for your answer");
        assert!(!draggable(&held));
    }

    #[test]
    fn a_download_says_how_far_it_got() {
        assert_eq!(
            summary(&download(DownloadState::Receiving(40))).1,
            "40% downloaded"
        );
        assert_eq!(
            summary(&download(DownloadState::Receiving(-1))).1,
            "Downloading"
        );
        assert_eq!(summary(&download(DownloadState::Pending)).1, "Waiting");
        assert_eq!(summary(&download(DownloadState::Complete)).1, "Complete");
        let mut paused = download(DownloadState::Receiving(10));
        paused.paused = true;
        assert_eq!(summary(&paused).1, "Paused");
        let mut nameless = download(DownloadState::Complete);
        nameless.name.clear();
        assert_eq!(summary(&nameless).0, "File");
    }

    #[test]
    fn only_a_finished_file_of_a_type_not_yet_opened_always_offers_to() {
        let mut preferences = DownloadPreferences::default();
        let item = download(DownloadState::Complete);
        assert_eq!(always_opens(&item, &preferences), Some("pdf"));
        preferences.auto_open_types.insert("pdf".into());
        assert_eq!(always_opens(&item, &preferences), None);
        assert_eq!(
            always_opens(
                &download(DownloadState::Receiving(10)),
                &DownloadPreferences::default()
            ),
            None
        );
        let mut other = download(DownloadState::Complete);
        other.path = "/Users/me/Downloads/archive.zip".into();
        assert_eq!(always_opens(&other, &DownloadPreferences::default()), None);
    }

    #[test]
    fn what_a_download_says_is_told_in_korean() {
        let (_, missing) = crate::locale::testing::drawn_in(true, || {
            let mut said = Vec::new();
            for state in [
                DownloadState::Pending,
                DownloadState::Receiving(5),
                DownloadState::Receiving(-1),
                DownloadState::Complete,
                DownloadState::Canceled,
                DownloadState::Interrupted,
            ] {
                let item = download(state);
                said.push(summary(&item).1);
                said.extend(
                    buttons(&item)
                        .into_iter()
                        .map(|button| t(button.1).to_owned()),
                );
            }
            let mut held = download(DownloadState::Complete);
            held.warning = Some(browser_core::DownloadWarning::Insecure);
            said.push(summary(&held).1);
            said.push(t(held.warning.unwrap().reason()).to_owned());
            said.extend(
                buttons(&held)
                    .into_iter()
                    .map(|button| t(button.1).to_owned()),
            );
            said
        });
        assert!(missing.is_empty(), "no Korean for {missing:?}");
    }
}
