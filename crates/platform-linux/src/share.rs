//! Sharing a page on Linux, where there is no system share sheet: Sid sends the link by mail
//! (the person's mail client opens a new message), and the desktop crate offers copying it.

use crate::{Error, Result};

/// A `mailto:` link with a subject and a body, percent-encoded as RFC 6068 asks: every byte
/// that is not an unreserved character (`A-Z a-z 0-9 - . _ ~`) is written as `%XX` of its UTF-8
/// form, and every line break as `%0D%0A`. The result holds no space, `&`, `#` or line break
/// that would end or split a field.
pub fn mailto_url(subject: &str, body: &str) -> String {
    format!("mailto:?subject={}&body={}", encode(subject), encode(body))
}

fn encode(text: &str) -> String {
    let mut encoded = String::with_capacity(text.len());
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            'A'..='Z' | 'a'..='z' | '0'..='9' | '-' | '.' | '_' | '~' => encoded.push(character),
            '\r' => {
                // CR LF is one line break, as is a lone CR or LF.
                if characters.peek() == Some(&'\n') {
                    characters.next();
                }
                encoded.push_str("%0D%0A");
            }
            '\n' => encoded.push_str("%0D%0A"),
            other => {
                let mut buffer = [0; 4];
                for byte in other.encode_utf8(&mut buffer).bytes() {
                    encoded.push_str(&format!("%{byte:02X}"));
                }
            }
        }
    }
    encoded
}

/// Opens the person's mail client with a new message that has `subject` and `body`, through
/// `xdg-open`.
pub fn send_by_mail(subject: &str, body: &str) -> Result<()> {
    open_with_desktop(&mailto_url(subject, body))
}

/// Opens a web address in the person's default application for it, through `xdg-open`. Only
/// `http` and `https` addresses without spaces or control characters are opened.
pub fn open_url(url: &str) -> Result<()> {
    if !is_web_address(url) {
        return Err(Error::Invalid(
            "Only web addresses (http or https) can be opened.".into(),
        ));
    }
    open_with_desktop(url)
}

fn is_web_address(url: &str) -> bool {
    let lower = url.get(..8).unwrap_or(url).to_ascii_lowercase();
    (lower.starts_with("http://") || lower.starts_with("https://"))
        && !url
            .chars()
            .any(|character| character.is_control() || character.is_whitespace())
}

#[cfg(unix)]
fn open_with_desktop(target: &str) -> Result<()> {
    use std::{
        io,
        process::{Command, Stdio},
        thread,
    };

    // The target is one argument, never part of a shell line.
    match Command::new("xdg-open")
        .arg(target)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(mut child) => {
            // Reaps the child when it ends, so that it does not stay as a zombie.
            thread::spawn(move || {
                let _ = child.wait();
            });
            Ok(())
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Err(Error::Unavailable(
            "xdg-open is not installed, so Sid cannot hand this to another application.".into(),
        )),
        Err(error) => Err(Error::Io(error.to_string())),
    }
}

#[cfg(not(unix))]
fn open_with_desktop(_target: &str) -> Result<()> {
    Err(Error::Unsupported)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mailto_link_holds_no_raw_separator() {
        let url = mailto_url(
            "Kim & Lee: a #1 page",
            "https://example.com/a?b=c&d=e#f\nSecond line",
        );
        assert_eq!(
            url,
            "mailto:?subject=Kim%20%26%20Lee%3A%20a%20%231%20page&body=https%3A%2F%2Fexample.com%2Fa%3Fb%3Dc%26d%3De%23f%0D%0ASecond%20line"
        );
        let (_, fields) = url.split_once('?').unwrap();
        assert_eq!(fields.matches('&').count(), 1, "only the field separator");
        assert!(!url.contains([' ', '\n', '\r', '#']));
    }

    #[test]
    fn text_is_written_as_utf8_and_line_breaks_as_crlf() {
        assert_eq!(
            mailto_url("한글", ""),
            "mailto:?subject=%ED%95%9C%EA%B8%80&body="
        );
        assert_eq!(encode("a\r\nb\rc\nd"), "a%0D%0Ab%0D%0Ac%0D%0Ad");
        assert_eq!(encode("-._~AZaz09"), "-._~AZaz09");
        assert_eq!(encode("é"), "%C3%A9");
    }

    #[test]
    fn only_plain_web_addresses_are_opened() {
        assert!(is_web_address("https://example.com/a?b=c"));
        assert!(is_web_address("HTTP://example.com"));
        assert!(!is_web_address("file:///etc/passwd"));
        assert!(!is_web_address("javascript:alert(1)"));
        assert!(!is_web_address("https://example.com/a b"));
        assert!(!is_web_address("https://example.com/\n--help"));
        assert!(!is_web_address("-https://example.com"));
        assert!(!is_web_address(""));
        assert_eq!(
            open_url("file:///etc/passwd"),
            Err(Error::Invalid(
                "Only web addresses (http or https) can be opened.".into()
            ))
        );
    }
}
