//! Toast notifications from a program that is not a packaged app: Windows shows them once the
//! app's AppUserModelID has a name under `HKEY_CURRENT_USER\Software\Classes\AppUserModelId`.

use std::path::Path;

use crate::{APP_USER_MODEL_ID, Error, Result, default_browser::RegistryValue};

/// The longest title and body shown, in characters; a page may send far more.
const MAX_TITLE: usize = 200;
const MAX_BODY: usize = 1000;

/// One notification.
#[derive(Debug, Clone, Copy)]
pub struct Toast<'a> {
    pub title: &'a str,
    pub body: &'a str,
    /// Who it is from, in small letters under the text.
    pub source: &'a str,
    /// A later toast with the same tag takes this one's place.
    pub tag: Option<&'a str>,
}

/// Gives the app its name for toasts, with `icon` (a PNG) as the picture beside them.
pub fn register(name: &str, icon: Option<&Path>) -> Result<()> {
    if name.trim().is_empty() {
        return Err(Error::invalid("The app has no name."));
    }
    imp::write(&registry_values(name, icon.and_then(Path::to_str)))
}

/// Shows a toast. [`register`] comes first, once; without it Windows shows nothing.
pub fn show(toast: &Toast) -> Result<()> {
    if toast.title.trim().is_empty() && toast.body.trim().is_empty() {
        return Err(Error::invalid("The notification says nothing."));
    }
    imp::show(&xml(toast), toast.tag.map(short_tag).as_deref())
}

fn registry_values(name: &str, icon: Option<&str>) -> Vec<RegistryValue> {
    let key = format!(r"Software\Classes\AppUserModelId\{APP_USER_MODEL_ID}");
    let value = |value_name: &str, value: &str| RegistryValue {
        key: key.clone(),
        name: Some(value_name.to_owned()),
        value: value.to_owned(),
    };
    let mut values = vec![value("DisplayName", name)];
    values.extend(icon.map(|icon| value("IconUri", icon)));
    values
}

/// The toast as Windows reads it. The source is its own line, so that a page cannot pass its text
/// off as another's.
fn xml(toast: &Toast) -> String {
    let title = escape(toast.title, MAX_TITLE);
    let body = escape(toast.body, MAX_BODY);
    let source = escape(toast.source, MAX_TITLE);
    let mut lines = format!("<text>{title}</text>");
    if !body.is_empty() {
        lines.push_str(&format!("<text>{body}</text>"));
    }
    lines.push_str(&format!("<text placement=\"attribution\">{source}</text>"));
    format!("<toast><visual><binding template=\"ToastGeneric\">{lines}</binding></visual></toast>")
}

/// `text`, cut to `limit` characters, as XML character data: without the control characters XML
/// does not allow.
fn escape(text: &str, limit: usize) -> String {
    let mut out = String::new();
    let allowed = |c: &char| matches!(c, '\t' | '\n' | '\r') || (!c.is_control() && *c < '\u{fffe}');
    for c in text.trim().chars().filter(allowed).take(limit) {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(c),
        }
    }
    out
}

/// A tag of the length Windows takes, the same for the same `tag` (FNV-1a).
fn short_tag(tag: &str) -> String {
    let hash = tag.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
    });
    format!("{hash:016x}")
}

#[cfg(windows)]
mod imp {
    use windows::{
        Data::Xml::Dom::XmlDocument,
        UI::Notifications::{ToastNotification, ToastNotificationManager},
        core::HSTRING,
    };

    use crate::{APP_USER_MODEL_ID, Result, default_browser::RegistryValue, native};

    pub(super) fn write(values: &[RegistryValue]) -> Result<()> {
        for value in values {
            crate::default_browser::set_value(value)?;
        }
        Ok(())
    }

    pub(super) fn show(xml: &str, tag: Option<&str>) -> Result<()> {
        let failed = |error: windows::core::Error| native::os("ToastNotification", &error);
        let document = XmlDocument::new().map_err(failed)?;
        document.LoadXml(&HSTRING::from(xml)).map_err(failed)?;
        let toast = ToastNotification::CreateToastNotification(&document).map_err(failed)?;
        if let Some(tag) = tag {
            toast.SetTag(&HSTRING::from(tag)).map_err(failed)?;
            toast.SetGroup(&HSTRING::from("web")).map_err(failed)?;
        }
        ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(APP_USER_MODEL_ID))
            .map_err(failed)?
            .Show(&toast)
            .map_err(failed)
    }
}

#[cfg(not(windows))]
mod imp {
    use crate::{Error, Result, default_browser::RegistryValue};

    pub(super) fn write(_values: &[RegistryValue]) -> Result<()> {
        Err(Error::Unsupported)
    }

    pub(super) fn show(_xml: &str, _tag: Option<&str>) -> Result<()> {
        Err(Error::Unsupported)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn toast<'a>(title: &'a str, body: &'a str) -> Toast<'a> {
        Toast {
            title,
            body,
            source: "example.com",
            tag: None,
        }
    }

    #[test]
    fn a_pages_words_stay_words() {
        let text = xml(&toast("<b>&\"'", "a\u{0}b\u{8}c\nd"));
        assert!(text.contains("<text>&lt;b&gt;&amp;&quot;&apos;</text>"));
        assert!(text.contains("<text>abc\nd</text>"));
        assert!(text.contains("<text placement=\"attribution\">example.com</text>"));
    }

    #[test]
    fn an_empty_body_takes_no_line_and_a_long_one_is_cut() {
        assert_eq!(xml(&toast("Ping", "  ")).matches("<text").count(), 2);
        let long = "z".repeat(5_000);
        let text = xml(&toast(&long, &long));
        assert_eq!(text.matches('z').count(), MAX_TITLE + MAX_BODY);
    }

    #[test]
    fn a_tag_keeps_its_short_form() {
        assert_eq!(short_tag("chat"), short_tag("chat"));
        assert_ne!(short_tag("chat"), short_tag("mail"));
        assert_eq!(short_tag(&"t".repeat(500)).len(), 16);
    }

    #[test]
    fn the_app_is_named_under_its_own_id() {
        let values = registry_values("Sid", Some(r"C:\Data\icon.png"));
        assert_eq!(values.len(), 2);
        assert_eq!(values[0].key, r"Software\Classes\AppUserModelId\Sid.Browser");
        assert_eq!(values[0].name.as_deref(), Some("DisplayName"));
        assert_eq!(values[1].value, r"C:\Data\icon.png");
        assert_eq!(registry_values("Sid", None).len(), 1);
    }

    #[test]
    fn a_toast_that_says_nothing_is_refused() {
        assert!(matches!(show(&toast("", " ")), Err(Error::Invalid(_))));
        assert!(matches!(register(" ", None), Err(Error::Invalid(_))));
    }
}
