//! The page a tab shows when a load fails, or when a site has no secure connection: one layout
//! for both platforms, in the words the platform hands over (the apps translate them).

/// The words of an error page. Each platform writes its own, in the person's language.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct MobileErrorText {
    pub title: String,
    pub message: String,
    /// What the system reported, for a person who looks for it. May be empty.
    pub detail: String,
    /// The button that asks for the page again.
    pub retry: String,
    /// The button that goes back a page; empty for none.
    pub back: String,
    /// The link that goes on over HTTP; empty for none.
    pub proceed: String,
}

/// The HTML of an error page for `address`. `proceed_link` is where the proceed link goes (what
/// `MobileHttps::offer_http` made); without one the page has no such link. `dark` draws the
/// page for a dark theme.
#[uniffi::export]
pub fn error_page_html(
    text: MobileErrorText,
    address: String,
    proceed_link: Option<String>,
    dark: bool,
) -> String {
    let host = crate::omnibox::display_host(address.clone());
    let shown = if host.is_empty() {
        address.clone()
    } else {
        host
    };
    let back = if text.back.is_empty() {
        String::new()
    } else {
        format!(
            r#"<button type="button" class="secondary" onclick="history.back()">{}</button>"#,
            escape(&text.back)
        )
    };
    let proceed = match (&proceed_link, text.proceed.is_empty()) {
        (Some(link), false) => format!(
            r#"<p class="proceed"><a href="{}">{}</a></p>"#,
            escape(link),
            escape(&text.proceed)
        ),
        _ => String::new(),
    };
    let detail = if text.detail.is_empty() {
        String::new()
    } else {
        format!(r#"<p class="detail">{}</p>"#, escape(&text.detail))
    };
    format!(
        r#"<!DOCTYPE html>
<html class="{theme}"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">
<meta name="color-scheme" content="light dark">
<title>{title}</title>
<style>
:root {{ --text: #1c1c1e; --muted: #6c6c70; --background: #f2f2f7; --accent: #0a60ff; --card: #ffffff; }}
html.dark {{ --text: #f2f2f7; --muted: #98989f; --background: #000000; --accent: #4d8dff; --card: #1c1c1e; }}
* {{ box-sizing: border-box; }}
body {{ margin: 0; min-height: 100vh; display: flex; align-items: center; justify-content: center; padding: 24px;
  background: var(--background); color: var(--text); font: -apple-system-body; font-family: -apple-system, system-ui, Roboto, "Noto Sans KR", sans-serif; }}
main {{ width: 100%; max-width: 440px; background: var(--card); border-radius: 18px; padding: 28px 24px; text-align: center; }}
h1 {{ font-size: 1.35rem; margin: 0 0 12px; }}
p {{ margin: 0 0 14px; line-height: 1.45; }}
.address {{ color: var(--muted); word-break: break-all; font-size: 0.95rem; }}
.detail {{ color: var(--muted); font-size: 0.8rem; }}
.actions {{ display: flex; flex-direction: column; gap: 10px; margin-top: 18px; }}
a.button, button {{ display: block; width: 100%; padding: 13px 16px; border-radius: 12px; border: 0; font: inherit; font-weight: 600; text-decoration: none; cursor: pointer; }}
a.button {{ background: var(--accent); color: #fff; }}
button.secondary {{ background: transparent; color: var(--accent); }}
.proceed {{ margin-top: 18px; font-size: 0.9rem; }}
.proceed a {{ color: var(--muted); }}
</style></head>
<body><main>
<h1>{title}</h1>
<p>{message}</p>
<p class="address">{address}</p>
{detail}
<div class="actions"><a class="button" href="{retry_address}">{retry}</a>{back}</div>
{proceed}
</main></body></html>"#,
        theme = if dark { "dark" } else { "light" },
        title = escape(&text.title),
        message = escape(&text.message),
        address = escape(&shown),
        retry_address = escape(&address),
        retry = escape(&text.retry),
    )
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            other => out.push(other),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text() -> MobileErrorText {
        MobileErrorText {
            title: "Can't open the page".into(),
            message: "The server is not answering.".into(),
            detail: "NSURLErrorDomain -1004".into(),
            retry: "Try again".into(),
            back: "Go back".into(),
            proceed: String::new(),
        }
    }

    #[test]
    fn the_page_says_what_failed_and_offers_a_new_try() {
        let html = error_page_html(
            text(),
            "https://www.example.org/a?b=1&c=2".into(),
            None,
            false,
        );
        assert!(html.contains("<title>Can&#39;t open the page</title>"));
        assert!(html.contains("<p class=\"address\">example.org</p>"));
        assert!(html.contains("NSURLErrorDomain -1004"));
        assert!(html.contains(
            r#"<a class="button" href="https://www.example.org/a?b=1&amp;c=2">Try again</a>"#
        ));
        assert!(html.contains("history.back()"));
        assert!(html.contains(r#"<html class="light">"#));
        assert!(
            !html.contains(r#"class="proceed""#),
            "no proceed link without one"
        );
        assert!(
            error_page_html(text(), "https://x.example/".into(), None, true)
                .contains(r#"<html class="dark">"#)
        );
    }

    #[test]
    fn nothing_from_the_address_or_the_words_can_become_markup() {
        let mut words = text();
        words.title = "<script>alert(1)</script>".into();
        words.proceed = "Go on \"anyway\"".into();
        let html = error_page_html(
            words,
            "https://evil.example/\"><script>x()</script>".into(),
            Some("sid-proceed://abc/?u=http%3A%2F%2Fevil.example%2F".into()),
            false,
        );
        assert!(!html.contains("<script>"));
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(html.contains(r#"<p class="proceed"><a href="sid-proceed://abc/?u=http%3A%2F%2Fevil.example%2F">Go on &quot;anyway&quot;</a></p>"#));
    }

    #[test]
    fn a_page_without_words_for_a_button_has_no_button() {
        let mut words = text();
        words.back = String::new();
        words.detail = String::new();
        let html = error_page_html(words, "not an address".into(), None, false);
        assert!(!html.contains("history.back()"));
        assert!(!html.contains("class=\"detail\""));
        assert!(html.contains("<p class=\"address\">not an address</p>"));
    }
}
