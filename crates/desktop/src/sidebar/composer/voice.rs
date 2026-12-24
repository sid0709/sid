use std::{
    sync::mpsc::TryRecvError,
    time::{Duration, Instant},
};

use browser_core::TabId;
use gpui::{Context, Div, Focusable as _, PromptLevel, Timer, Window, div, prelude::*, px, rgb};

use crate::{
    agent_settings::AgentHub,
    app::{permission_guide, system_pane::SystemPane},
    lively::Palette,
    locale::{is_korean, t},
    speech::{self, Event, Mode},
    window::BrowserWindow,
};

use super::super::tools::SideTool;

const POLL: Duration = Duration::from_millis(40);
const MAX_STARTING: Duration = Duration::from_secs(60);
const MAX_LISTENING: Duration = Duration::from_secs(60);
const MAX_FINISHING: Duration = Duration::from_secs(3);
/// Where Windows turns Online speech recognition on, which its dictation needs.
const SPEECH_SETTINGS: &str = "ms-settings:privacy-speech";
/// Kept once the person has allowed online voice input, so that they are asked once.
const CONSENT: &str = "voice-online-allowed";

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

    /// Whether it listens, or is about to or was just told to stop.
    pub(super) fn listens(&self) -> bool {
        self.capture.is_some()
    }

    /// What the microphone does, or why it does not, for a line of its own.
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
                .px(px(10.))
                .pt(px(4.))
                .text_size(px(12.))
                .line_height(px(16.))
                .text_color(rgb(palette.muted))
                .child(label),
        )
    }
}

impl BrowserWindow {
    pub(super) fn toggle_voice(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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
        let consent = cx.global::<AgentHub>().root().join(CONSENT);
        if mode == Mode::OnDevice || consent.exists() {
            self.start_voice(language, mode, id, window, cx);
            return;
        }
        self.sidebar.composer.voice.confirming = true;
        let message = if cfg!(target_os = "windows") {
            t(
                "Microsoft processes the audio from your microphone to turn it into text. You are asked this once.",
            )
        } else {
            t(
                "On-device recognition is unavailable. Apple processes the audio from your microphone to turn it into text. You are asked this once.",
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
                    // Not kept: the person is asked again the next time.
                    let _ = std::fs::write(&consent, "");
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
                    if cfg!(target_os = "windows")
                        && let Some(address) = SystemPane::Microphone.address()
                    {
                        cx.open_url(address);
                    }
                    break Some(if guided {
                        t("Let Sid in as the card under System Settings shows, then try again.")
                    } else {
                        t("Allow microphone and speech access in system settings.")
                    });
                }
                Ok(Event::PrivacyOff) => {
                    cx.open_url(SPEECH_SETTINGS);
                    break Some(t(
                        "Turn on Online speech recognition in Windows Settings, then try again.",
                    ));
                }
                Ok(Event::Unavailable) => {
                    break Some(if cfg!(target_os = "windows") {
                        t(
                            "Windows has no speech recognition for this language. Add its speech pack in Settings > Time & language > Language & region.",
                        )
                    } else {
                        t("Voice input is unavailable for this language or device.")
                    });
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
