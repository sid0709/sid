use std::{
    sync::mpsc::TryRecvError,
    time::{Duration, Instant},
};

use browser_core::TabId;
use gpui::{
    Context, Div, Focusable as _, PromptLevel, Stateful, Timer, Window, div, prelude::*, px, rgb,
};

use crate::{
    app::{permission_guide, system_pane::SystemPane},
    icons::icon,
    lively::Palette,
    locale::{is_korean, t},
    speech::{self, Event, Mode},
    window::BrowserWindow,
};

use super::{super::tools::SideTool, tip};

const POLL: Duration = Duration::from_millis(40);
const MAX_STARTING: Duration = Duration::from_secs(60);
const MAX_LISTENING: Duration = Duration::from_secs(60);
const MAX_FINISHING: Duration = Duration::from_secs(3);

#[derive(Default)]
pub(super) struct Voice {
    serial: u64,
    confirming: bool,
    capture: Option<Capture>,
    notice: Option<&'static str>,
}

struct Capture {
    tab: Option<TabId>,
    phase: Phase,
    draft: Draft,
    session: speech::Session,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Starting(Instant),
    Listening(Instant),
    Finishing(Instant),
}

impl Phase {
    fn listen(&mut self, now: Instant) -> bool {
        if matches!(self, Self::Starting(_)) {
            *self = Self::Listening(now);
            return true;
        }
        false
    }

    fn finish(&mut self, now: Instant) -> bool {
        if matches!(self, Self::Finishing(_)) {
            return false;
        }
        *self = Self::Finishing(now);
        true
    }
}

struct Draft {
    original: String,
    displayed: String,
}

impl Draft {
    fn new(text: &str) -> Self {
        Self {
            original: text.into(),
            displayed: text.into(),
        }
    }

    /// Replace the last hypothesis, keeping anything the person typed before recording.
    fn update(&mut self, text: &str) -> Option<String> {
        let text = text.trim();
        if text.is_empty() {
            return None;
        }
        let separator = if self.original.is_empty() || self.original.ends_with(char::is_whitespace)
        {
            ""
        } else {
            " "
        };
        let displayed = format!("{}{separator}{text}", self.original);
        if self.displayed == displayed {
            return None;
        }
        self.displayed.clone_from(&displayed);
        Some(displayed)
    }
}

pub(super) fn can_dictate(browser: &BrowserWindow) -> bool {
    !browser.kind.is_private() && browser.uses_ai() && speech::available()
}

impl Voice {
    pub(super) fn cancel(&mut self) {
        self.capture = None;
        self.notice = None;
        self.confirming = false;
    }

    pub(super) fn button(&self, palette: Palette, cx: &Context<BrowserWindow>) -> Stateful<Div> {
        let recording = self.capture.is_some();
        let label = if recording {
            t("Stop voice input")
        } else {
            t("Start voice input")
        };
        div()
            .id("sid-composer-voice")
            .size(px(28.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(9.))
            .cursor_pointer()
            .hover(move |button| button.bg(design_tokens::Tokens::of(palette.dark).hover_ghost))
            .when(recording, |button| {
                button.bg(design_tokens::Tokens::of(palette.dark).fill_hover)
            })
            .child(icon(
                "mic",
                16.,
                if recording {
                    palette.amber
                } else {
                    palette.muted
                },
            ))
            .tooltip(tip(label, palette))
            .on_click(cx.listener(|browser, _, window, cx| browser.toggle_voice(window, cx)))
    }

    pub(super) fn status(&self, palette: Palette) -> Option<Div> {
        let label = self
            .capture
            .as_ref()
            .map(|capture| match capture.phase {
                Phase::Starting(_) => t("Getting the microphone ready…"),
                Phase::Listening(_) => t("Listening…"),
                Phase::Finishing(_) => t("Finishing voice input…"),
            })
            .or(self.notice)?;
        Some(
            div()
                .px(px(2.))
                .text_size(px(11.))
                .text_color(rgb(palette.muted))
                .child(label),
        )
    }
}

impl BrowserWindow {
    fn toggle_voice(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !can_dictate(self) || !self.sidebar.open || self.sidebar.tool != SideTool::Chat {
            return;
        }
        let voice = &mut self.sidebar.composer.voice;
        if let Some(capture) = &mut voice.capture {
            capture.stop();
            cx.notify();
            return;
        }
        if voice.confirming {
            return;
        }
        voice.notice = None;
        let language = speech::language(is_korean());
        let Some(mode) = speech::mode(language) else {
            voice.notice = Some(t("Voice input is unavailable for this language or device."));
            cx.notify();
            return;
        };
        voice.serial = voice.serial.wrapping_add(1);
        let id = voice.serial;
        if mode == Mode::OnDevice {
            self.start_voice(language, mode, id, window, cx);
            return;
        }
        voice.confirming = true;
        let message = if cfg!(target_os = "windows") {
            t(
                "Microsoft processes the audio from your microphone to turn it into text for this draft.",
            )
        } else {
            t(
                "On-device recognition is unavailable. Apple processes the audio from your microphone for this draft.",
            )
        };
        let answer = window.prompt(
            PromptLevel::Info,
            t("Use online voice input?"),
            Some(message),
            &[t("Start recording"), t("Cancel")],
            cx,
        );
        cx.spawn_in(window, async move |view, cx| {
            let accepted = matches!(answer.await, Ok(0));
            let _ = view.update_in(cx, |browser, window, cx| {
                let voice = &mut browser.sidebar.composer.voice;
                if voice.serial != id || !voice.confirming {
                    return;
                }
                voice.confirming = false;
                if accepted {
                    browser.start_voice(language, mode, id, window, cx);
                }
            });
        })
        .detach();
    }

    fn start_voice(
        &mut self,
        language: &str,
        mode: Mode,
        id: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !can_dictate(self)
            || !self.sidebar.open
            || self.sidebar.tool != SideTool::Chat
            || self.full_agent
        {
            return;
        }
        self.dismiss_popup();
        self.engine.focus(false);
        window.focus(&self.sidebar.input.read(cx).focus_handle(cx));
        let voice = &mut self.sidebar.composer.voice;
        let Some(session) = speech::start(language, mode) else {
            voice.notice = Some(t("Could not start voice input. Try again."));
            cx.notify();
            return;
        };
        voice.capture = Some(Capture {
            tab: self.tabs.active().map(|tab| tab.id),
            phase: Phase::Starting(Instant::now()),
            draft: Draft::new(self.sidebar.input.read(cx).text()),
            session,
        });
        cx.spawn_in(window, async move |view, cx| {
            loop {
                Timer::after(POLL).await;
                if !view
                    .update_in(cx, |browser, window, cx| browser.poll_voice(id, window, cx))
                    .unwrap_or(false)
                {
                    break;
                }
            }
        })
        .detach();
        cx.notify();
    }

    fn poll_voice(&mut self, id: u64, window: &Window, cx: &mut Context<Self>) -> bool {
        if self.sidebar.composer.voice.serial != id {
            return false;
        }
        let allowed = can_dictate(self)
            && self.sidebar.open
            && self.sidebar.tool == SideTool::Chat
            && !self.full_agent;
        let voice = &mut self.sidebar.composer.voice;
        let Some(capture) = &mut voice.capture else {
            return false;
        };
        if !allowed
            || capture.tab != self.tabs.active().map(|tab| tab.id)
            || (matches!(capture.phase, Phase::Listening(_)) && !window.is_window_active())
            || capture.draft.displayed != self.sidebar.input.read(cx).text()
        {
            voice.cancel();
            cx.notify();
            return false;
        }
        match capture.phase {
            Phase::Starting(start) if start.elapsed() > MAX_STARTING => {
                voice.cancel();
                voice.notice = Some(t("Could not start voice input. Try again."));
                cx.notify();
                return false;
            }
            Phase::Listening(start) if start.elapsed() > MAX_LISTENING => {
                capture.stop();
                cx.notify();
            }
            Phase::Finishing(start) if start.elapsed() > MAX_FINISHING => {
                voice.cancel();
                cx.notify();
                return false;
            }
            _ => {}
        }
        let notice = loop {
            match capture.session.event() {
                Ok(Event::Listening) => {
                    if capture.phase.listen(Instant::now()) {
                        cx.notify();
                    }
                }
                Ok(Event::Transcript { text, finished }) => {
                    if let Some(text) = capture.draft.update(&text) {
                        self.sidebar
                            .input
                            .update(cx, |input, cx| input.set_text(text, cx));
                        cx.notify();
                    }
                    if finished {
                        break None;
                    }
                }
                Ok(Event::PermissionDenied) => {
                    // macOS asks for speech recognition first, then the microphone: the card guides Sid into
                    // each list it is kept out of, in that order.
                    let guided = permission_guide::guide_denied(
                        &[SystemPane::SpeechRecognition, SystemPane::Microphone],
                        cx,
                    );
                    break Some(if guided {
                        t("Let Sid in as the card under System Settings shows, then try again.")
                    } else {
                        t("Allow microphone and speech access in system settings.")
                    });
                }
                Ok(Event::Unavailable) => {
                    break Some(t("Voice input is unavailable for this language or device."));
                }
                Ok(Event::DictationOff) => {
                    break Some(t(
                        "Voice input needs Dictation: turn it on in System Settings > Keyboard > Dictation, then try again.",
                    ));
                }
                Ok(Event::Failed) | Err(TryRecvError::Disconnected) => {
                    break Some(t("Voice input stopped. Try again."));
                }
                Err(TryRecvError::Empty) => return true,
            }
        };
        voice.capture = None;
        voice.notice = notice;
        cx.notify();
        false
    }
}

impl Capture {
    fn stop(&mut self) {
        if self.phase.finish(Instant::now()) {
            self.session.stop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Draft, Instant, Phase};

    #[test]
    fn a_late_listening_event_cannot_restart_a_stopping_capture() {
        let now = Instant::now();
        let mut phase = Phase::Starting(now);
        assert!(phase.finish(now));
        assert!(!phase.listen(now));
        assert!(!phase.finish(now));
        assert!(matches!(phase, Phase::Finishing(_)));
    }

    #[test]
    fn dictation_replaces_its_hypothesis_and_preserves_the_typed_draft() {
        let mut draft = Draft::new("Please check");
        assert_eq!(
            draft.update("this ar").as_deref(),
            Some("Please check this ar")
        );
        assert_eq!(
            draft.update("this article").as_deref(),
            Some("Please check this article")
        );
        assert_eq!(draft.update("this article"), None);
        assert_eq!(draft.update(""), None);
        assert_eq!(draft.displayed, "Please check this article");
    }

    #[test]
    fn a_korean_hypothesis_can_start_on_a_new_line() {
        let mut draft = Draft::new("다음 내용을 찾아줘.\n");
        assert_eq!(
            draft.update("육아 휴직").as_deref(),
            Some("다음 내용을 찾아줘.\n육아 휴직")
        );
    }
}
