//! WinRT dictation for a process with package identity. The first-party Speech API handles
//! microphone access and audio. Only transcribed text crosses this adapter.

use crate::{Error, Result};

#[derive(Debug)]
pub enum Event {
    Listening,
    Partial(String),
    Finished(String),
    PermissionDenied,
    Unavailable,
    Failed,
}

pub struct Dictation(imp::Capture);

impl Dictation {
    pub fn stop(&self) {
        self.0.stop();
    }
}

pub fn available() -> bool {
    imp::available()
}

/// Call after the user has allowed cloud dictation for this capture. Windows also checks its
/// microphone and online speech privacy settings before opening the device.
pub fn start(language: &str, report: impl Fn(Event) + Send + Sync + 'static) -> Result<Dictation> {
    if !matches!(language, "en-US" | "ko-KR") {
        return Err(Error::invalid("Unsupported Sid dictation language."));
    }
    imp::start(language, report).map(Dictation)
}

#[cfg(windows)]
mod imp {
    use std::{
        sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
            mpsc::{self, Receiver, RecvTimeoutError, Sender},
        },
        time::{Duration, Instant},
    };

    use windows::{
        Foundation::TypedEventHandler,
        Globalization::Language,
        Media::SpeechRecognition::{
            SpeechRecognitionHypothesisGeneratedEventArgs, SpeechRecognitionResultStatus,
            SpeechRecognizer,
        },
        Win32::{
            Foundation::{E_ACCESSDENIED, ERROR_INSUFFICIENT_BUFFER},
            Storage::Packaging::Appx::GetCurrentPackageFullName,
            System::Com::COINIT_MULTITHREADED,
        },
        core::{HSTRING, Ref},
    };

    use super::Event;
    use crate::{Error, Result, native};

    static ACTIVE: AtomicBool = AtomicBool::new(false);

    enum Command {
        Stop,
        Cancel,
    }

    pub(super) struct Capture(Sender<Command>);

    impl Capture {
        pub(super) fn stop(&self) {
            let _ = self.0.send(Command::Stop);
        }
    }

    impl Drop for Capture {
        fn drop(&mut self) {
            let _ = self.0.send(Command::Cancel);
        }
    }

    pub(super) fn available() -> bool {
        let mut length = 0;
        // SAFETY: a zero capacity with a null buffer is the supported length query.
        unsafe { GetCurrentPackageFullName(&mut length, None) == ERROR_INSUFFICIENT_BUFFER }
    }

    pub(super) fn start(
        language: &str,
        report: impl Fn(Event) + Send + Sync + 'static,
    ) -> Result<Capture> {
        if !available() {
            return Err(Error::Unsupported);
        }
        if ACTIVE.swap(true, Ordering::AcqRel) {
            return Err(Error::invalid("Windows dictation is already active."));
        }
        let activity = Activity;
        let language = language.to_owned();
        let (commands, receiver) = mpsc::channel();
        std::thread::Builder::new()
            .name("sid-windows-dictation".into())
            .spawn(move || {
                let _activity = activity;
                let _com = native::Com::init(COINIT_MULTITHREADED);
                let report = Arc::new(report);
                match recognize(&language, &receiver, report.clone()) {
                    Ok(event) => report(event),
                    Err(error) if error.code() == E_ACCESSDENIED => report(Event::PermissionDenied),
                    Err(_) => report(Event::Failed),
                }
            })
            .map_err(|_| Error::invalid("Could not start the Windows dictation worker."))?;
        Ok(Capture(commands))
    }

    struct Activity;

    impl Drop for Activity {
        fn drop(&mut self) {
            ACTIVE.store(false, Ordering::Release);
        }
    }

    fn recognize(
        language: &str,
        receiver: &Receiver<Command>,
        report: Arc<impl Fn(Event) + Send + Sync + 'static>,
    ) -> windows::core::Result<Event> {
        let supported = SpeechRecognizer::SupportedTopicLanguages()?;
        if !supported.into_iter().any(|candidate| {
            candidate
                .LanguageTag()
                .is_ok_and(|tag| tag.to_string().eq_ignore_ascii_case(language))
        }) {
            return Ok(Event::Unavailable);
        }
        let language = Language::CreateLanguage(&HSTRING::from(language))?;
        let recognizer = SpeechRecognizer::Create(&language)?;
        let result = capture(&recognizer, receiver, report);
        let _ = recognizer.Close();
        result
    }

    fn capture(
        recognizer: &SpeechRecognizer,
        receiver: &Receiver<Command>,
        report: Arc<impl Fn(Event) + Send + Sync + 'static>,
    ) -> windows::core::Result<Event> {
        let compilation = recognizer.CompileConstraintsAsync()?;
        let expires = Instant::now() + Duration::from_secs(30);
        while compilation.Status()?.0 == 0 {
            match receiver.recv_timeout(Duration::from_millis(35)) {
                Err(RecvTimeoutError::Timeout) if Instant::now() < expires => {}
                Err(RecvTimeoutError::Timeout) => {
                    let _ = compilation.Cancel();
                    return Ok(Event::Failed);
                }
                _ => {
                    let _ = compilation.Cancel();
                    return Ok(Event::Finished(String::new()));
                }
            }
        }
        if compilation.get()?.Status()? != SpeechRecognitionResultStatus::Success {
            return Ok(Event::Unavailable);
        }
        if !matches!(receiver.try_recv(), Err(mpsc::TryRecvError::Empty)) {
            return Ok(Event::Finished(String::new()));
        }
        let update = report.clone();
        let listener = TypedEventHandler::new(
            move |_, arguments: Ref<'_, SpeechRecognitionHypothesisGeneratedEventArgs>| {
                let text = arguments.ok()?.Hypothesis()?.Text()?.to_string();
                update(Event::Partial(text.chars().take(4_096).collect()));
                Ok(())
            },
        );
        let id = recognizer.HypothesisGenerated(&listener)?;
        let result = listen(recognizer, receiver, &*report);
        let _ = recognizer.RemoveHypothesisGenerated(id);
        result
    }

    fn listen(
        recognizer: &SpeechRecognizer,
        receiver: &Receiver<Command>,
        report: &impl Fn(Event),
    ) -> windows::core::Result<Event> {
        let operation = recognizer.RecognizeAsync()?;
        report(Event::Listening);
        let mut expires = Instant::now() + Duration::from_secs(60);
        let mut stopping = false;
        // IAsyncInfo.Status reports 0 while an operation is Started.
        while operation.Status()?.0 == 0 {
            match receiver.recv_timeout(Duration::from_millis(35)) {
                Ok(Command::Stop) if !stopping => {
                    stopping = true;
                    expires = Instant::now() + Duration::from_secs(2);
                    let _ = recognizer.StopRecognitionAsync();
                }
                Ok(Command::Cancel) | Err(RecvTimeoutError::Disconnected) => {
                    let _ = operation.Cancel();
                    return Ok(Event::Finished(String::new()));
                }
                _ if Instant::now() >= expires => {
                    let _ = operation.Cancel();
                    return Ok(Event::Finished(String::new()));
                }
                _ => {}
            }
        }
        let result = operation.get()?;
        let event = match result.Status()? {
            SpeechRecognitionResultStatus::Success => {
                Event::Finished(result.Text()?.to_string().chars().take(4_096).collect())
            }
            SpeechRecognitionResultStatus::MicrophoneUnavailable
            | SpeechRecognitionResultStatus::TopicLanguageNotSupported => Event::Unavailable,
            SpeechRecognitionResultStatus::UserCanceled
            | SpeechRecognitionResultStatus::TimeoutExceeded => Event::Finished(String::new()),
            _ => Event::Failed,
        };
        Ok(event)
    }
}

#[cfg(not(windows))]
mod imp {
    use super::{Error, Event, Result};

    pub(super) struct Capture;

    impl Capture {
        pub(super) fn stop(&self) {}
    }

    pub(super) fn available() -> bool {
        false
    }

    pub(super) fn start(_: &str, _: impl Fn(Event) + Send + Sync + 'static) -> Result<Capture> {
        Err(Error::Unsupported)
    }
}
