//! What only a page can ask the engine: whether it renders with WebGL and WebGPU, and which audio
//! and video formats it plays. Settings draws Graphics and Media codecs itself; behind them is
//! this page, which shows nothing. It asks, and tells each answer to Settings
//! (`sid://settings/apply/probe`), which keeps it for as long as the window lives.

use std::collections::HashMap;

use super::frame::esc;

/// What the Media codecs page asks the engine about: the name an answer is told by, what the row
/// says, the container and the codec strings that are tried with it. A build made without
/// proprietary codecs says no to the first two (docs/cef-codecs.md); VP9, AV1 and Opus are in
/// every Chromium.
pub(crate) const FORMATS: [(&str, &str, &str, &[&str]); 5] = [
    (
        "h264",
        "H.264 video",
        "video/mp4",
        &["avc1.42E01E", "avc1.640028"],
    ),
    ("aac", "AAC audio", "audio/mp4", &["mp4a.40.2"]),
    ("vp9", "VP9 video", "video/webm", &["vp9"]),
    ("av1", "AV1 video", "video/mp4", &["av01.0.05M.08"]),
    ("opus", "Opus audio", "audio/webm", &["opus"]),
];

/// The rendering APIs Graphics asks about.
pub(crate) const RENDERING: [(&str, &str); 3] = [
    ("webgl2", "WebGL 2"),
    ("webgl", "WebGL"),
    ("webgpu", "WebGPU"),
];

/// Which of the two pages asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Graphics,
    Codecs,
}

impl Kind {
    /// The page an address of Settings is, when it is one of these.
    pub(super) fn of(path: &str) -> Option<Self> {
        match path {
            "system/gpu" => Some(Self::Graphics),
            "system/codecs" => Some(Self::Codecs),
            _ => None,
        }
    }

    /// The page: no text, a token to tell the answers with, and the script that asks.
    pub(super) fn page(self, light: bool) -> String {
        let (script, formats) = match self {
            Self::Graphics => (include_str!("probe/graphics.js"), "[]".to_owned()),
            Self::Codecs => (include_str!("probe/codecs.js"), formats()),
        };
        format!(
            r#"<!doctype html><html lang="{lang}" data-theme="{theme}"><head><meta charset="utf-8"><title>{title}</title></head><body><!--sid-form-token--><script id="formats" type="application/json">{formats}</script><script>{script}</script></body></html>"#,
            lang = crate::locale::html_lang(),
            theme = if light { "light" } else { "dark" },
            title = esc(crate::locale::t("Settings")),
            formats = formats.replace("</", "<\\/"),
        )
    }
}

/// The formats and the types each is asked about, as the script reads them.
fn formats() -> String {
    let formats: Vec<_> = FORMATS
        .iter()
        .map(|(name, _, container, codecs)| {
            let types: Vec<String> = codecs
                .iter()
                .map(|codec| format!(r#"{container}; codecs="{codec}""#))
                .collect();
            (*name, types)
        })
        .collect();
    serde_json::to_string(&formats).unwrap_or_else(|_| "[]".to_owned())
}

/// What the engine said of one of them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Answer {
    pub yes: bool,
    /// What it renders with, as it says, for the rendering APIs.
    pub text: String,
}

/// The answers told so far, by name.
#[derive(Default)]
pub(super) struct Answers {
    told: HashMap<&'static str, Answer>,
    /// An answer came since the window last looked.
    fresh: bool,
}

impl Answers {
    /// Keeps what the page told as a form, when it is an answer to something asked.
    pub(super) fn tell(&mut self, form: &str) {
        let fields: HashMap<_, _> = url::form_urlencoded::parse(form.as_bytes()).collect();
        let Some(name) = FORMATS
            .iter()
            .map(|format| format.0)
            .chain(RENDERING.iter().map(|api| api.0))
            .find(|name| fields.get("name").is_some_and(|told| told == name))
        else {
            return;
        };
        let answer = Answer {
            yes: fields.get("yes").is_some_and(|yes| yes == "1"),
            text: fields
                .get("text")
                .map(|text| text.chars().take(200).collect())
                .unwrap_or_default(),
        };
        if self.told.insert(name, answer.clone()) != Some(answer) {
            self.fresh = true;
        }
    }

    pub(super) fn get(&self, name: &str) -> Option<Answer> {
        self.told.get(name).cloned()
    }

    /// Whether an answer came since this was last called.
    pub(super) fn take_fresh(&mut self) -> bool {
        std::mem::take(&mut self.fresh)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pages_are_found_by_their_paths_and_ask_what_they_are_for() {
        assert_eq!(Kind::of("system/gpu"), Some(Kind::Graphics));
        assert_eq!(Kind::of("system/codecs"), Some(Kind::Codecs));
        assert_eq!(Kind::of("system/tasks"), None);
        let graphics = Kind::Graphics.page(true);
        assert!(graphics.contains("getContext") && graphics.contains("requestAdapter"));
        let codecs = Kind::Codecs.page(false);
        assert!(codecs.contains("canPlayType"), "{codecs}");
        // The types are in the page, with their quotes kept.
        assert!(
            codecs.contains(r#"video/mp4; codecs=\"avc1.42E01E\""#),
            "{codecs}"
        );
        // Neither shows a word of its own, and each has the form token's place.
        for page in [graphics, codecs] {
            assert!(page.contains("<!--sid-form-token-->"));
            assert!(!page.contains("<h1") && !page.contains("<p>"));
        }
    }

    #[test]
    fn an_answer_is_kept_by_the_name_asked_and_a_stranger_is_not() {
        let mut answers = Answers::default();
        answers.tell("name=webgl2&yes=1&text=Apple+M3&sid_form_token=ab");
        answers.tell("name=h264&yes=0&text=");
        answers.tell("name=../etc&yes=1&text=x");
        assert_eq!(
            answers.get("webgl2"),
            Some(Answer {
                yes: true,
                text: "Apple M3".into()
            })
        );
        assert_eq!(answers.get("h264"), Some(Answer::default()));
        assert_eq!(answers.get("../etc"), None);
        assert!(answers.take_fresh());
        assert!(!answers.take_fresh());
        // The same answer again is not news.
        answers.tell("name=h264&yes=0&text=");
        assert!(!answers.take_fresh());
        // A long renderer name is cut.
        answers.tell(&format!("name=webgl&yes=1&text={}", "x".repeat(500)));
        assert_eq!(answers.get("webgl").unwrap().text.len(), 200);
    }
}
