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

/// The HTML of an error page for `address`, drawn as the design's error page: a picture, the words
/// and the buttons, left aligned. `proceed_link` is where the proceed link goes (what
/// `MobileHttps::offer_http` made); without one the page has no such link, and with one the page is
/// the warning about a site without a secure connection (going back is the main button). `dark`
/// draws the page for a dark theme.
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
    let warning = proceed_link.is_some() && !text.proceed.is_empty();
    format!(
        r#"<!DOCTYPE html>
<html class="{theme}"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">
<meta name="color-scheme" content="light dark">
<title>{title}</title>
<style>
:root {{ --ink: #0E1624; --muted: #586478; --bg: #EEF1F7; --wash: #F1F4F9; --accent: #2750D6; --on-accent: #FFFFFF;
  --warn: #9A5200; --warn-wash: rgba(154, 82, 0, .16); }}
html.dark {{ --ink: #E9EDF5; --muted: #9AA6BA; --bg: #0B0F16; --wash: #1A202D; --accent: #8FADFF; --on-accent: #0B1226;
  --warn: #F0B35C; --warn-wash: rgba(240, 179, 92, .16); }}
* {{ box-sizing: border-box; }}
html, body {{ margin: 0; }}
body {{ min-height: 100vh; background: var(--bg); color: var(--ink); -webkit-text-size-adjust: 100%; -webkit-font-smoothing: antialiased;
  padding: 54px max(24px, env(safe-area-inset-right)) max(28px, env(safe-area-inset-bottom)) max(24px, env(safe-area-inset-left));
  font: 14px/1.45 -apple-system, BlinkMacSystemFont, "SF Pro Text", "Apple SD Gothic Neo", "Segoe UI", "Malgun Gothic", Roboto, "Noto Sans KR", system-ui, sans-serif; }}
main {{ display: flex; flex-direction: column; align-items: flex-start; gap: 14px; max-width: 480px; margin: 0 auto; }}
.big {{ width: 72px; height: 72px; border-radius: 24px; background: var(--wash); color: var(--accent); display: grid; place-items: center; margin-bottom: 6px; }}
.big svg {{ width: 38px; height: 38px; fill: none; stroke: currentColor; stroke-width: 1.8; stroke-linecap: round; stroke-linejoin: round; }}
main.warn .big {{ background: var(--warn-wash); color: var(--warn); }}
h1 {{ margin: 0; font-size: 26px; line-height: 1.25; letter-spacing: -.025em; text-wrap: balance; }}
p {{ margin: 0; color: var(--muted); font-size: 15.5px; line-height: 1.6; }}
p.address, p.detail {{ font: 12.5px ui-monospace, "SF Mono", Menlo, Consolas, monospace; word-break: break-all; }}
.actions {{ display: flex; flex-direction: column; gap: 10px; width: 100%; margin-top: 10px; }}
a.button, button {{ display: flex; align-items: center; justify-content: center; width: 100%; height: 52px; padding: 0 16px; border: 0; border-radius: 15px;
  font: inherit; font-weight: 700; text-decoration: none; cursor: pointer; -webkit-tap-highlight-color: transparent; }}
a.button {{ background: var(--accent); color: var(--on-accent); }}
button.secondary {{ background: var(--wash); color: var(--ink); }}
a.button:active, button:active {{ filter: brightness(.94); }}
main.warn a.button {{ background: var(--wash); color: var(--ink); }}
main.warn button.secondary {{ order: -1; background: var(--accent); color: var(--on-accent); }}
.proceed {{ font-size: 14px; line-height: 1.45; }}
.proceed a {{ display: inline-block; padding: 10px 0; color: var(--muted); font-weight: 600; text-decoration: underline; text-underline-offset: 4px; }}
</style></head>
<body><main{warning_class}>
<div class="big"><svg viewBox="0 0 24 24" aria-hidden="true">{icon}</svg></div>
<h1>{title}</h1>
<p>{message}</p>
<p class="address">{address}</p>
{detail}
<div class="actions"><a class="button" href="{retry_address}">{retry}</a>{back}</div>
{proceed}
</main></body></html>"#,
        theme = if dark { "dark" } else { "light" },
        warning_class = if warning { r#" class="warn""# } else { "" },
        icon = if warning { WARNING_ICON } else { GLOBE_ICON },
        title = escape(&text.title),
        message = escape(&text.message),
        address = escape(&shown),
        retry_address = escape(&address),
        retry = escape(&text.retry),
    )
}

/// The picture on the page, as the design draws its icons (24 by 24, drawn with lines).
const GLOBE_ICON: &str = r#"<circle cx="12" cy="12" r="8.5"/><path d="M3.5 12h17M12 3.5c2.4 2.4 3.5 5.2 3.5 8.5s-1.1 6.1-3.5 8.5C9.6 18.1 8.5 15.3 8.5 12S9.6 5.9 12 3.5z"/>"#;
const WARNING_ICON: &str = r#"<path d="M12 4.5l8.5 14.5h-17z"/><path d="M12 10v4M12 16.8v.2"/>"#;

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
    fn a_site_without_a_secure_connection_gets_the_warning_look() {
        let mut words = text();
        words.proceed = "Continue over HTTP".into();
        let html = error_page_html(
            words,
            "http://plain.example/".into(),
            Some("sid-proceed://abc".into()),
            false,
        );
        assert!(html.contains(r#"<main class="warn">"#));
        assert!(html.contains(WARNING_ICON));
        let plain = error_page_html(text(), "https://x.example/".into(), None, false);
        assert!(plain.contains("<main>"));
        assert!(plain.contains(GLOBE_ICON));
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
