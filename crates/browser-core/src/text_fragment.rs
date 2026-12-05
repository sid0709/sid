//! Links to a highlight: the page's address with a text fragment (`#:~:text=`), which a
//! browser that follows it scrolls to and marks.

/// Above this many words, the link names the selection's first and last words only.
const WHOLE_WORDS: usize = 8;
/// The words a long selection's start and end are named by.
const END_WORDS: usize = 4;

/// A link to `selection` on the web page `page`, or None when the page is no web page or
/// nothing is selected.
pub fn text_fragment_link(page: &str, selection: &str) -> Option<String> {
    let mut url = url::Url::parse(page).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    let words: Vec<&str> = selection.split_whitespace().collect();
    if words.is_empty() {
        return None;
    }
    let directive = if words.len() <= WHOLE_WORDS {
        encode(&words.join(" "))
    } else {
        format!(
            "{},{}",
            encode(&words[..END_WORDS].join(" ")),
            encode(&words[words.len() - END_WORDS..].join(" "))
        )
    };
    url.set_fragment(None);
    Some(format!("{url}#:~:text={directive}"))
}

/// Percent-encodes everything but letters, digits and `._~`: the directive's own signs
/// (`-`, `,`, `&`) and spaces among them.
fn encode(text: &str) -> String {
    let mut encoded = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'~') {
            encoded.push(char::from(byte));
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

#[cfg(test)]
mod tests {
    use super::text_fragment_link;

    #[test]
    fn a_link_names_the_selection_or_its_ends() {
        assert_eq!(
            text_fragment_link("https://example.org/a#old", "  sloths  are slow ").as_deref(),
            Some("https://example.org/a#:~:text=sloths%20are%20slow")
        );
        assert_eq!(
            text_fragment_link("https://example.org/", "co-op, A&B").as_deref(),
            Some("https://example.org/#:~:text=co%2Dop%2C%20A%26B")
        );
        let long = "one two three four five six seven eight nine ten";
        assert_eq!(
            text_fragment_link("https://example.org/", long).as_deref(),
            Some(
                "https://example.org/#:~:text=one%20two%20three%20four,seven%20eight%20nine%20ten"
            )
        );
        assert_eq!(
            text_fragment_link("https://example.org/", "한글").as_deref(),
            Some("https://example.org/#:~:text=%ED%95%9C%EA%B8%80")
        );
        assert_eq!(text_fragment_link("sid://settings", "text"), None);
        assert_eq!(text_fragment_link("https://example.org/", "   "), None);
    }
}
