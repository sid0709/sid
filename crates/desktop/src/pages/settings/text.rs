//! The text of a settings page. Sid's own words are written in English as string literals and come
//! out in the language of Sid's screens; names, addresses, page titles and everything a person or
//! a site wrote are data and are never translated. The two cannot be mixed up: only a
//! `&'static str` is taken for Sid's words, so a text built at run time has to say what it is, with
//! [`data`] or [`phrase`].

use std::{borrow::Cow, fmt::Display};

use super::esc;
use crate::locale;

/// A text on a settings page.
#[derive(Clone)]
pub(super) enum Text<'a> {
    /// Sid's own words, as written in English; shown in the language of Sid's screens.
    Words(&'static str),
    /// Data, or a sentence that is already in the language of Sid's screens: shown as it is.
    Data(Cow<'a, str>),
}

/// What a helper of the settings pages takes for a title, a detail, a label or a placeholder.
#[diagnostic::on_unimplemented(
    message = "`{Self}` is neither a string literal nor a `Text`",
    label = "not Sid's own words",
    note = "write Sid's own words as a string literal; wrap names, addresses and other data in `data(..)`, and build a sentence with data in it with `phrase(..)`"
)]
pub(super) trait IntoText<'a> {
    fn into_text(self) -> Text<'a>;
}

impl<'a> IntoText<'a> for &'static str {
    fn into_text(self) -> Text<'a> {
        Text::Words(self)
    }
}

/// A `String` is made at run time, so it is data (or a sentence `phrase` made).
impl<'a> IntoText<'a> for &'a String {
    fn into_text(self) -> Text<'a> {
        Text::Data(Cow::Borrowed(self))
    }
}

impl<'a> IntoText<'a> for String {
    fn into_text(self) -> Text<'a> {
        Text::Data(Cow::Owned(self))
    }
}

impl<'a> IntoText<'a> for Text<'a> {
    fn into_text(self) -> Text<'a> {
        self
    }
}

/// `text` as it is: a name, an address, a title, anything that is not Sid's own words.
pub(super) fn data(text: &str) -> Text<'_> {
    Text::Data(Cow::Borrowed(text))
}

/// A sentence of Sid's with parts in it that vary (`{}` in the template, `{0}` and `{1}` when the
/// parts change places in another language), in the language of Sid's screens. The parts are
/// data and stay as they are.
pub(super) fn phrase(template: &'static str, parts: &[&dyn Display]) -> Text<'static> {
    Text::Data(Cow::Owned(locale::phrase(template, parts)))
}

/// Sentences of Sid's one after another, each in the language of Sid's screens.
pub(super) fn join(sentences: &[&'static str]) -> Text<'static> {
    let translated: Vec<&str> = sentences
        .iter()
        .map(|sentence| locale::t(sentence))
        .collect();
    Text::Data(Cow::Owned(translated.join(" ")))
}

impl Text<'_> {
    /// The text in the language of Sid's screens, as plain text.
    pub(super) fn plain(&self) -> &str {
        match self {
            Self::Words(words) => locale::t(words),
            Self::Data(text) => text,
        }
    }

    /// The text as HTML text or as the value of an attribute.
    pub(super) fn html(&self) -> String {
        esc(self.plain())
    }

    pub(super) fn is_empty(&self) -> bool {
        self.plain().is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_data_and_phrases_read_in_english_as_they_are_written() {
        assert_eq!(Text::Words("Reduce motion").html(), "Reduce motion");
        assert_eq!(
            data("A <b> & \"c\"").html(),
            "A &lt;b&gt; &amp; &quot;c&quot;"
        );
        let count = 3;
        assert_eq!(
            phrase("{} of {} requests", &[&count, &"7"]).plain(),
            "3 of 7 requests"
        );
        assert!("".into_text().is_empty());
        assert!(!String::from("x").into_text().is_empty());
    }
}
