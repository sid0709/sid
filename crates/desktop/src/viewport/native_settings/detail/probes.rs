//! Graphics and Media codecs: what the engine says it renders with and plays. Only a page can ask
//! it, so a page behind these shows nothing and tells each answer to Settings (`pages/probe.rs`);
//! until an answer comes the row says it is checking. Its rows and words are the pages'
//! (`pages/settings/diagnostics.rs`).

use design_ui::Value;
use gpui::{AnyElement, prelude::*};

use super::super::{
    Look,
    parts::{card, plain, row},
};
use crate::{
    locale::t,
    pages::{PROBED_FORMATS, PROBED_RENDERING, ProbeAnswer},
};

/// What a row of Graphics says: the renderer, or that the engine has none.
fn rendering(answer: Option<&ProbeAnswer>) -> String {
    match answer {
        None => t("Checking…").to_owned(),
        Some(answer) if !answer.yes => t("Unavailable").to_owned(),
        Some(answer) if answer.text.is_empty() => t("Available").to_owned(),
        Some(answer) => answer.text.clone(),
    }
}

/// The rendering APIs, and the renderer each answered with.
pub(super) fn graphics(look: &Look) -> Vec<AnyElement> {
    let (tk, medium) = (look.tk, look.medium);
    let rows = PROBED_RENDERING
        .iter()
        .map(|&(name, title)| {
            let said = rendering(look.browser.probe(name).as_ref());
            row(
                tk,
                medium,
                t(title),
                None,
                vec![Value::new(plain(tk), said).into_any_element()],
            )
        })
        .collect();
    vec![card(tk, rows).into_any_element()]
}

/// What a row of Media codecs says: waiting for the engine, or its answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Plays {
    Waiting,
    Yes,
    No,
}

impl Plays {
    fn of(answer: Option<&ProbeAnswer>) -> Self {
        match answer {
            None => Self::Waiting,
            Some(answer) if answer.yes => Self::Yes,
            Some(_) => Self::No,
        }
    }

    fn said(self) -> &'static str {
        match self {
            Self::Waiting => "Checking…",
            Self::Yes => "Supported",
            Self::No => "Not supported by this build",
        }
    }
}

/// The formats in order, each with its container and codecs, and whether the engine plays it;
/// then protected video, which this build does not include.
pub(super) fn codecs(look: &Look) -> Vec<AnyElement> {
    let (tk, medium) = (look.tk, look.medium);
    let mut rows: Vec<AnyElement> = PROBED_FORMATS
        .iter()
        .map(|&(name, title, container, codecs)| {
            let plays = Plays::of(look.browser.probe(name).as_ref());
            let said = Value::new(plain(tk), t(plays.said()));
            row(
                tk,
                medium,
                t(title),
                Some(format!("{container} · {}", codecs.join(", ")).into()),
                vec![
                    if plays == Plays::Yes {
                        said.good()
                    } else {
                        said
                    }
                    .into_any_element(),
                ],
            )
        })
        .collect();
    rows.push(row(
        tk,
        medium,
        t("Protected video (DRM)"),
        Some(
            t("Widevine is not included in this build, so services that need it do not play.")
                .into(),
        ),
        Vec::new(),
    ));
    vec![card(tk, rows).into_any_element()]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(yes: bool, text: &str) -> ProbeAnswer {
        ProbeAnswer {
            yes,
            text: text.into(),
        }
    }

    #[test]
    fn a_renderer_says_what_it_is_until_it_is_asked_and_after() {
        assert_eq!(rendering(None), "Checking…");
        assert_eq!(rendering(Some(&answer(false, "ignored"))), "Unavailable");
        assert_eq!(rendering(Some(&answer(true, ""))), "Available");
        assert_eq!(rendering(Some(&answer(true, "Apple M3"))), "Apple M3");
    }

    #[test]
    fn a_format_waits_for_its_answer_and_then_plays_or_not() {
        assert_eq!(Plays::of(None), Plays::Waiting);
        assert_eq!(Plays::of(Some(&answer(true, ""))), Plays::Yes);
        assert_eq!(Plays::of(Some(&answer(false, ""))), Plays::No);
        assert_eq!(Plays::Waiting.said(), "Checking…");
        assert_eq!(Plays::Yes.said(), "Supported");
        assert_eq!(Plays::No.said(), "Not supported by this build");
    }

    #[test]
    fn the_formats_are_the_five_asked_about_in_order() {
        let names: Vec<&str> = PROBED_FORMATS.iter().map(|format| format.0).collect();
        assert_eq!(names, ["h264", "aac", "vp9", "av1", "opus"]);
        let titles: Vec<&str> = PROBED_FORMATS.iter().map(|format| format.1).collect();
        assert_eq!(
            titles,
            [
                "H.264 video",
                "AAC audio",
                "VP9 video",
                "AV1 video",
                "Opus audio"
            ]
        );
        // The row says the container and the codec strings, whatever the language.
        let (_, _, container, codecs) = PROBED_FORMATS[0];
        assert_eq!(
            format!("{container} · {}", codecs.join(", ")),
            "video/mp4 · avc1.42E01E, avc1.640028"
        );
    }
}
