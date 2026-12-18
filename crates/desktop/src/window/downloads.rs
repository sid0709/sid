//! What the window does with downloads beyond starting them: it asks before keeping a program
//! or a plain-HTTP file, and carries out the downloads page's buttons.

use std::time::{Duration, Instant};

use engine_cef::{DownloadAction, DownloadQuestion, DownloadState};
use gpui::{Context, PromptLevel, Window};
#[cfg(target_os = "macos")]
use raw_window_handle::HasWindowHandle;

use super::BrowserWindow;
use crate::viewport::native_settings::{Detail, Shown};

/// How often the page of downloads is drawn again while a download is under way.
const REDRAW: Duration = Duration::from_millis(500);

/// A button of the downloads page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DownloadCommand {
    Keep,
    Discard,
    Pause,
    Resume,
    Cancel,
    Retry,
    Open,
    Reveal,
}

impl DownloadCommand {
    /// A button's value on the downloads page: `verb:id`.
    pub(crate) fn parse(value: &str) -> Option<(Self, u32)> {
        let (verb, id) = value.split_once(':')?;
        let command = match verb {
            "keep" => Self::Keep,
            "discard" => Self::Discard,
            "pause" => Self::Pause,
            "resume" => Self::Resume,
            "cancel" => Self::Cancel,
            "retry" => Self::Retry,
            "open" => Self::Open,
            "reveal" => Self::Reveal,
            _ => return None,
        };
        Some((command, id.parse().ok()?))
    }
}

impl BrowserWindow {
    pub(super) fn poll_download_drag(&self, _window: &Window, _cx: &mut Context<Self>) {
        let Some(_id) = self.internal_pages.take_download_drag() else {
            return;
        };
        if self.full_agent || self.private_lock.locked() {
            return;
        }
        #[cfg(target_os = "macos")]
        self.engine.begin_download_drag(_id);
        #[cfg(target_os = "windows")]
        if _window.is_window_active()
            && let Some(path) = self.engine.download_drag_path(_id)
        {
            // The native drag has a nested message loop. Do not hold the window's borrow.
            _cx.spawn(async move |_, _| {
                let _ = platform_windows::download_drag::begin(&path);
            })
            .detach();
        }
    }

    /// Whether the window shows the page of downloads, which draws what the engine keeps.
    fn shows_downloads(&self) -> bool {
        matches!(
            self.native_settings(),
            Some(Shown::Detail(Detail::Downloads))
        )
    }

    /// The page of downloads shows how far each one is: it is drawn again twice a second while
    /// one is under way, and once more when the last one stops.
    pub(super) fn watch_downloads_page(&mut self, cx: &mut Context<Self>) {
        if !self.shows_downloads() {
            self.downloads_page_active = false;
            return;
        }
        let active = self.engine.session_downloads().iter().any(|item| {
            matches!(
                item.state,
                DownloadState::Pending | DownloadState::Receiving(_)
            )
        });
        let was = std::mem::replace(&mut self.downloads_page_active, active);
        if !active && !was {
            return;
        }
        if active
            && self
                .downloads_page_drawn
                .is_some_and(|at| at.elapsed() < REDRAW)
        {
            return;
        }
        self.downloads_page_drawn = Some(Instant::now());
        cx.notify();
    }

    /// Drags a finished download out of the page of downloads into another app. Only what that
    /// page shows may be dragged, and not while the window is locked or shows the Full Agent.
    pub(crate) fn drag_download_out(&self, _id: u32, _window: &Window, _cx: &mut Context<Self>) {
        if !self.shows_downloads() || self.full_agent || self.private_lock.locked() {
            return;
        }
        #[cfg(target_os = "macos")]
        if let Ok(parent) = HasWindowHandle::window_handle(_window) {
            self.engine.begin_download_drag_from(_id, parent);
        }
        #[cfg(target_os = "windows")]
        if _window.is_window_active()
            && let Some(path) = self.engine.download_drag_file(_id)
        {
            // The native drag has a nested message loop. Do not hold the window's borrow.
            _cx.spawn(async move |_, _| {
                let _ = platform_windows::download_drag::begin(&path);
            })
            .detach();
        }
    }

    /// Asks whether to keep each download of this window's pages that waits for an answer.
    pub(super) fn ask_about_downloads(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for question in self.engine.take_download_questions() {
            self.ask_about_download(question, window, cx);
        }
    }

    fn ask_about_download(
        &mut self,
        question: DownloadQuestion,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let name = if question.name.is_empty() {
            "this file".to_owned()
        } else {
            format!("“{}”", question.name)
        };
        // Discard comes first, so that Return does not keep it.
        let title = crate::locale::menu_title(format!("Keep {name}?").into());
        let answer = window.prompt(
            PromptLevel::Warning,
            &title,
            Some(crate::locale::t(question.warning.reason())),
            &[crate::locale::t("Discard"), crate::locale::t("Keep")],
            cx,
        );
        let id = question.id;
        cx.spawn_in(window, async move |view, cx| {
            let keep = answer.await.is_ok_and(|choice| choice == 1);
            let _ = view.update(cx, |view, _| view.engine.answer_download(id, keep));
        })
        .detach();
    }

    /// Carries out a button of the downloads page.
    pub(crate) fn run_download_command(
        &mut self,
        command: DownloadCommand,
        id: u32,
        cx: &mut Context<Self>,
    ) {
        match command {
            DownloadCommand::Keep => self.engine.answer_download(id, true),
            DownloadCommand::Discard => self.engine.answer_download(id, false),
            DownloadCommand::Pause => {
                self.engine.control_download(id, DownloadAction::Pause);
            }
            DownloadCommand::Resume => {
                self.engine.control_download(id, DownloadAction::Resume);
            }
            DownloadCommand::Cancel => {
                self.engine.control_download(id, DownloadAction::Cancel);
            }
            DownloadCommand::Retry => {
                if !self.engine.retry_download(id) {
                    self.internal_pages
                        .status("The download could not be started again.", true);
                }
            }
            DownloadCommand::Open => {
                if let Some(address) = self
                    .engine
                    .download_path(id)
                    .filter(|path| path.exists())
                    .and_then(|path| url::Url::from_file_path(path).ok())
                {
                    cx.open_url(address.as_str());
                }
            }
            DownloadCommand::Reveal => {
                if let Some(path) = self.engine.download_path(id).filter(|path| path.exists()) {
                    cx.reveal_path(&path);
                }
            }
        }
        self.refresh_settings_page();
    }
}

#[cfg(test)]
mod tests {
    use super::DownloadCommand;

    #[test]
    fn page_buttons_name_a_command_and_a_download() {
        assert_eq!(
            DownloadCommand::parse("pause:12"),
            Some((DownloadCommand::Pause, 12))
        );
        assert_eq!(
            DownloadCommand::parse("keep:3"),
            Some((DownloadCommand::Keep, 3))
        );
        assert_eq!(DownloadCommand::parse("pause"), None);
        assert_eq!(DownloadCommand::parse("explode:1"), None);
        assert_eq!(DownloadCommand::parse("open:-1"), None);
    }
}
