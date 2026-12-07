//! What finds a control again.

use super::*;

/// What finds a control again: what it is, what it is called and where it was, in the order they
/// are trusted.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Target {
    /// What the page says it is: `button`, `link`, `textbox`, `checkbox`, `select`.
    pub role: String,
    /// Its accessible name: label, aria-label, placeholder or text.
    pub name: String,
    /// The text it shows.
    pub text: String,
    /// A selector that found it when it was recorded; the last resort.
    pub css: String,
    /// `input`, `button`, `a`.
    pub tag: String,
    /// An input's type and its autocomplete hint, which say whether it holds a secret.
    pub input: String,
    pub autocomplete: String,
}

impl Target {
    /// What the person would call the control.
    pub fn label(&self) -> &str {
        [&self.name, &self.text, &self.css]
            .into_iter()
            .map(String::as_str)
            .find(|text| !text.is_empty())
            .unwrap_or_default()
    }

    /// Whether it is a field that holds a secret.
    pub fn is_secret(&self) -> bool {
        sensitive::is_secret_field(
            &self.input,
            &self.autocomplete,
            &[&self.name, &self.text, &self.css],
        )
    }

    pub(super) fn tidy(&mut self) {
        for field in [
            &mut self.role,
            &mut self.name,
            &mut self.text,
            &mut self.css,
            &mut self.tag,
            &mut self.input,
            &mut self.autocomplete,
        ] {
            *field = clip(field.trim(), FIELD_CHARS);
        }
    }
}
