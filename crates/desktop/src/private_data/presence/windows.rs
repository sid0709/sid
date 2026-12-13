//! Windows Hello (face, fingerprint or PIN) before a saved card is filled, saved passwords are
//! shown, copied or exported, or a private window is unlocked: the counterpart of Touch ID on
//! the Mac. The prompt is `UserConsentVerifier`, which also takes a PIN, through
//! `platform_windows::hello`.
//!
//! The prompt waits for the person, so it runs on a thread of its own and the window's task
//! waits for the answer.
#![cfg_attr(not(target_os = "windows"), allow(dead_code))]

use futures::channel::oneshot;
use platform_windows::hello::{self, Outcome};

use crate::locale;

/// What to say for each way a check can end.
struct Words {
    /// The line the Windows prompt shows.
    prompt: String,
    /// When this PC has no Windows Hello and no PIN.
    unusable: &'static str,
    /// When the person closed the prompt, or the tries ran out.
    cancelled: &'static str,
}

pub(super) async fn confirm_card_use() -> Result<(), String> {
    confirm(Words {
        prompt: locale::t("Fill a saved card in Sid.").to_owned(),
        unusable: locale::t(
            "Windows Hello or a PIN is needed to fill a saved card, and this PC has neither set up.",
        ),
        cancelled: locale::t("Card autofill was cancelled."),
    })
    .await
}

pub(super) async fn confirm_password_access(reason: &str) -> Result<(), String> {
    confirm(Words {
        prompt: sid_is_trying_to(reason),
        unusable: locale::t(
            "Windows Hello or a PIN is needed to see saved passwords, and this PC has neither set up.",
        ),
        cancelled: locale::t("Cancelled: saved passwords stay hidden."),
    })
    .await
}

pub(super) async fn confirm_unlock() -> Result<(), String> {
    confirm(Words {
        prompt: sid_is_trying_to("unlock a private window"),
        unusable: locale::t(
            "Windows Hello or a PIN is needed to unlock a private window, and this PC has neither set up.",
        ),
        cancelled: locale::t("The private window stays locked."),
    })
    .await
}

pub(super) async fn confirm_device_approval() -> Result<(), String> {
    confirm(Words {
        prompt: sid_is_trying_to("let a new device into your Sid account"),
        unusable: locale::t(
            "Windows Hello or a PIN is needed to let a new device into your Sid account, and this PC has neither set up.",
        ),
        cancelled: locale::t("The new device was not let in."),
    })
    .await
}

pub(super) async fn confirm_account_deletion() -> Result<(), String> {
    confirm(Words {
        prompt: sid_is_trying_to("delete your Sid account"),
        unusable: locale::t(
            "Windows Hello or a PIN is needed to delete your Sid account, and this PC has neither set up.",
        ),
        cancelled: locale::t("The account was not deleted."),
    })
    .await
}

/// The prompt line for something Sid is about to do, in the language of Sid's screens. The whole
/// sentence is looked up, so each Korean sentence is its own and keeps its grammar.
fn sid_is_trying_to(reason: &str) -> String {
    locale::message(format!("Sid is trying to {reason}."))
}

/// Asks Windows Hello, on a thread, and turns what the person did into an answer.
async fn confirm(words: Words) -> Result<(), String> {
    let (sender, receiver) = oneshot::channel();
    let prompt = words.prompt.clone();
    let started = std::thread::Builder::new()
        .name("windows-hello".into())
        .spawn(move || {
            // `0`: the foreground window of this process, or its first visible one.
            let _ = sender.send(hello::verify(0, &prompt));
        });
    if started.is_err() {
        return Err(words.cancelled.to_owned());
    }
    match receiver.await {
        Ok(Ok(outcome)) => decide(outcome, &words),
        Ok(Err(error)) => Err(format!("{} ({error})", words.cancelled)),
        Err(_) => Err(words.cancelled.to_owned()),
    }
}

/// What a finished prompt allows: only a verified person goes on.
fn decide(outcome: Outcome, words: &Words) -> Result<(), String> {
    match outcome {
        Outcome::Verified => Ok(()),
        Outcome::Canceled => Err(words.cancelled.to_owned()),
        // Nothing is set up or it is switched off: the sentence says what is needed, then what
        // Windows said.
        Outcome::Unavailable(reason) => {
            Err(format!("{} {}", words.unusable, locale::message(reason)))
        }
        Outcome::Failed(reason) => Err(format!("{} {}", words.cancelled, locale::message(reason))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words() -> Words {
        Words {
            prompt: "Prompt.".into(),
            unusable: "Hello is needed.",
            cancelled: "Cancelled.",
        }
    }

    #[test]
    fn only_a_verified_person_goes_on() {
        assert_eq!(decide(Outcome::Verified, &words()), Ok(()));
        assert_eq!(
            decide(Outcome::Canceled, &words()),
            Err("Cancelled.".to_owned())
        );
    }

    #[test]
    fn a_pc_without_hello_or_a_pin_says_what_is_needed_and_what_windows_said() {
        assert_eq!(
            decide(
                Outcome::Unavailable(
                    "This PC has no Windows Hello device and no PIN is set up.".into()
                ),
                &words()
            ),
            Err(
                "Hello is needed. This PC has no Windows Hello device and no PIN is set up."
                    .to_owned()
            )
        );
    }

    #[test]
    fn too_many_wrong_tries_keep_the_secret_hidden() {
        let answer = decide(Outcome::Failed("Too many wrong tries.".into()), &words());
        assert_eq!(answer, Err("Cancelled. Too many wrong tries.".to_owned()));
    }

    #[test]
    fn the_prompt_names_what_sid_is_about_to_do() {
        assert_eq!(
            sid_is_trying_to("export saved passwords"),
            "Sid is trying to export saved passwords."
        );
    }

    #[test]
    fn other_systems_cannot_ask_windows_hello() {
        // The platform crate answers Unsupported off Windows, which is an error, not a pass.
        #[cfg(not(target_os = "windows"))]
        {
            let answer =
                futures::executor::block_on(confirm_password_access("show a saved password"));
            assert!(answer.is_err());
        }
    }
}
