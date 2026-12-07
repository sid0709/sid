//! The page a tab shows in place of a site the dangerous-site lists name: what the site is
//! known for, a way back, and, smaller, a way to go on. It holds nothing from the web: the
//! address of the site is text in it, and its one form posts to Sid's own page.

use browser_core::{InternalUrl, Threat, ThreatSource, ThreatWarning, warning_details};
use engine_cef::{InternalPage, InternalRequest};

use super::frame::esc;
use crate::locale::{html_lang, phrase, t};

pub(super) fn page(url: &InternalUrl, request: &InternalRequest, light: bool) -> InternalPage {
    let (status, body) = match warning_details(&url.query)
        .filter(|warning| url.path.is_empty() && current(warning.source))
    {
        Some(warning) => (200, document(&warning, &request.form_token, light)),
        None => (404, unknown(light)),
    };
    InternalPage {
        status,
        mime: "text/html".into(),
        body: body.into_bytes(),
        redirect: None,
    }
}

fn current(source: ThreatSource) -> bool {
    match source {
        ThreatSource::PublicFeeds => true,
        ThreatSource::WebRisk { expires_at } => std::time::UNIX_EPOCH
            .elapsed()
            .is_ok_and(|now| now.as_secs() < expires_at),
    }
}

const STYLE: &str = r#"
:root { color-scheme: light; --bg: #fbf6f5; --card: #fff; --ink: #2a1f1e; --muted: #6f5f5d; --line: #ead9d6; --danger: #b3261e; --on-danger: #fff; }
[data-theme="dark"] { color-scheme: dark; --bg: #1d1415; --card: #271b1c; --ink: #f6eceb; --muted: #bda9a6; --line: #43302f; --danger: #ff8a80; --on-danger: #2b0907; }
* { box-sizing: border-box; }
html, body { margin: 0; min-height: 100%; background: var(--bg); color: var(--ink); font: 15px/1.55 system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", Ubuntu, Cantarell, "Noto Sans", sans-serif; }
main { max-width: 600px; margin: 0 auto; padding: 11vh 24px 48px; }
.mark { width: 56px; height: 56px; color: var(--danger); }
h1 { margin: 18px 0 12px; font-size: 28px; line-height: 1.2; color: var(--danger); }
p { margin: 0 0 14px; }
.address { padding: 10px 12px; border: 1px solid var(--line); border-radius: 10px; background: var(--card); color: var(--muted); font: 13px/1.45 ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; overflow-wrap: anywhere; }
.actions { margin: 22px 0 6px; }
.back { display: inline-flex; align-items: center; justify-content: center; min-height: 38px; padding: 0 22px; border-radius: 999px; background: var(--danger); color: var(--on-danger); font-weight: 600; text-decoration: none; }
.small { margin-top: 26px; color: var(--muted); font-size: 13px; }
.small p { margin-bottom: 8px; }
.small a { color: inherit; }
.proceed { margin: 0; }
.proceed button { all: unset; color: var(--muted); font-size: 13px; text-decoration: underline; cursor: pointer; }
.back:focus-visible, .proceed button:focus-visible { outline: 2px solid var(--danger); outline-offset: 3px; }
"#;

const MARK: &str = r#"<svg class="mark" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 3.5 2.8 19.5h18.4L12 3.5z"/><path d="M12 10v4.5"/><circle cx="12" cy="17" r=".6" fill="currentColor"/></svg>"#;

/// Goes back when the tab has somewhere to go back to, else to the start page.
const SCRIPT: &str = "document.getElementById('back').addEventListener('click',function(e){if(history.length>1){e.preventDefault();history.back();}});";

fn document(warning: &ThreatWarning, token: &str, light: bool) -> String {
    let host = esc(&warning.host);
    let google = matches!(warning.source, ThreatSource::WebRisk { .. });
    let (title, lead) = match (warning.threat, google) {
        (Threat::Phishing, true) => (
            t("Potentially deceptive site"),
            phrase(
                "<strong>{}</strong> may try to trick you into sharing personal information or installing software.",
                &[&host],
            ),
        ),
        (Threat::Malware, true) => (
            t("Potentially harmful software"),
            phrase(
                "<strong>{}</strong> may contain software that can steal information or damage files.",
                &[&host],
            ),
        ),
        (Threat::Phishing, false) => (
            t("Deceptive site ahead"),
            phrase(
                "Attackers on <strong>{}</strong> may trick you into doing something dangerous, like installing software or revealing your personal information, such as passwords, phone numbers or credit cards.",
                &[&host],
            ),
        ),
        (Threat::Malware, false) => (
            t("Malware ahead"),
            phrase(
                "<strong>{}</strong> is known to spread harmful software. Attackers may install programs on your computer that steal your information or damage your files.",
                &[&host],
            ),
        ),
    };
    let shown = esc(warning.address.as_deref().unwrap_or(&warning.host));
    let proceed = match &warning.address {
        Some(address) => format!(
            r#"<form class="proceed" method="post" action="sid://warning/proceed"><input type="hidden" name="sid_form_token" value="{}"><input type="hidden" name="address" value="{}"><button type="submit">{}</button></form>"#,
            esc(token),
            esc(address),
            t("Visit this site anyway"),
        ),
        None => format!(
            "<p>{}</p>",
            t("This address is too long to open from here.")
        ),
    };
    let theme = if light { "light" } else { "dark" };
    let (lang, back) = (html_lang(), t("Back to safety"));
    let why = if google {
        let (learn, label) = match warning.threat {
            Threat::Phishing => (
                "https://www.antiphishing.org/",
                t("Learn more about deceptive sites"),
            ),
            Threat::Malware => (
                "https://developers.google.com/search/docs/monitor-debug/security/malware",
                t("Learn more about malicious software"),
            ),
        };
        format!(
            r#"<a href="https://docs.cloud.google.com/web-risk/docs/advisory" rel="noreferrer">{}</a> · <a href="{learn}" rel="noreferrer">{label}</a>"#,
            t("Advisory provided by Google"),
        )
    } else {
        t("Sid stopped this page because its address is on a public list of dangerous sites. The list is kept on this computer, and the addresses you visit are not sent anywhere. You can turn the warning off in Settings, under Privacy and Security.").to_owned()
    };
    format!(
        r#"<!doctype html><html lang="{lang}" data-theme="{theme}"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title}</title><style>{STYLE}</style></head><body><main>{MARK}
<h1>{title}</h1>
<p>{lead}</p>
<p class="address">{shown}</p>
<div class="actions"><a class="back" id="back" href="about:blank">{back}</a></div>
<div class="small"><p>{why}</p>{proceed}</div>
<script>{SCRIPT}</script></main></body></html>"#
    )
}

fn unknown(light: bool) -> String {
    let theme = if light { "light" } else { "dark" };
    let lang = html_lang();
    let (title, text, back) = (
        t("Page not available"),
        t("This is not a warning Sid can show."),
        t("Back to safety"),
    );
    format!(
        r#"<!doctype html><html lang="{lang}" data-theme="{theme}"><head><meta charset="utf-8"><title>Sid</title><style>{STYLE}</style></head><body><main><h1>{title}</h1><p>{text}</p><div class="actions"><a class="back" href="about:blank">{back}</a></div></main></body></html>"#
    )
}

#[cfg(test)]
mod tests {
    use browser_core::{InternalUrl, Threat, warning_address};
    use engine_cef::InternalRequest;

    use super::page;

    fn request(address: &str) -> (InternalUrl, InternalRequest) {
        let Some(browser_core::Route::Page(url)) = browser_core::route(address) else {
            panic!("{address} is not a page of Sid's");
        };
        let request = InternalRequest {
            url: address.to_owned(),
            form: None,
            form_token: "0123abcd".into(),
            downloads: Vec::new(),
            extensions: Vec::new(),
        };
        (url, request)
    }

    fn render(address: &str, light: bool) -> (i32, String) {
        let (url, request) = request(address);
        let page = page(&url, &request, light);
        (page.status, String::from_utf8(page.body).unwrap())
    }

    #[test]
    fn web_risk_warning_names_the_provider_only_while_current() {
        use browser_core::{ThreatSource, warning_address_from};

        let url = "https://evil.example/login";
        let warning = |expires_at| {
            warning_address_from(url, Threat::Phishing, ThreatSource::WebRisk { expires_at })
        };
        let later = std::time::UNIX_EPOCH.elapsed().unwrap().as_secs() + 60;
        let (status, html) = render(&warning(later), true);
        assert_eq!(status, 200);
        assert!(html.contains("Potentially deceptive site"));
        assert!(html.contains("Advisory provided by Google"));
        assert!(html.contains("https://docs.cloud.google.com/web-risk/docs/advisory"));
        let ((status, html), missing) =
            crate::locale::testing::drawn_in(true, || render(&warning(later), true));
        assert_eq!(status, 200);
        assert!(html.contains("Google에서 제공한 경고"));
        assert!(missing.is_empty(), "{missing:?}");
        assert_eq!(render(&warning(1), true).0, 404);
        assert!(
            !render(&warning_address(url, Threat::Phishing), true)
                .1
                .contains("Advisory provided by Google")
        );
    }

    #[test]
    fn a_phishing_page_names_the_site_and_offers_a_way_back_and_a_way_on() {
        let address = "https://evil.example/login?next=<script>&x=\"y\"";
        let (status, html) = render(&warning_address(address, Threat::Phishing), true);
        assert_eq!(status, 200);
        assert!(html.contains("<title>Deceptive site ahead</title>"));
        assert!(html.contains("<strong>evil.example</strong>"));
        assert!(html.contains(r#"data-theme="light""#));
        assert!(html.contains(">Back to safety</a>"));
        assert!(html.contains(">Visit this site anyway</button>"));
        // The address is text and a form value, escaped; the form carries the token.
        assert!(!html.contains("<script>&"), "{html}");
        assert!(
            html.contains("https://evil.example/login?next=%3Cscript%3E&amp;x=%22y%22"),
            "{html}"
        );
        assert!(html.contains(r#"action="sid://warning/proceed""#));
        assert!(html.contains(r#"name="sid_form_token" value="0123abcd""#));
        let (_, dark) = render(&warning_address(address, Threat::Phishing), false);
        assert!(dark.contains(r#"data-theme="dark""#));
    }

    #[test]
    fn a_malware_page_says_so() {
        let (status, html) = render(
            &warning_address("http://files.example/x.exe", Threat::Malware),
            false,
        );
        assert_eq!(status, 200);
        assert!(html.contains("<title>Malware ahead</title>"));
        assert!(
            html.contains("<strong>files.example</strong> is known to spread harmful software")
        );
    }

    #[test]
    fn the_page_holds_nothing_from_the_web() {
        let (_, html) = render(
            &warning_address("https://evil.example/a.png", Threat::Phishing),
            true,
        );
        for remote in [
            "src=\"http",
            "src='http",
            "href=\"http",
            "url(http",
            "@import",
            "<link",
            "<iframe",
        ] {
            assert!(!html.contains(remote), "{remote} in the page");
        }
    }

    #[test]
    fn an_address_too_long_to_carry_cannot_be_gone_on_to() {
        let long = format!("https://evil.example/{}", "a".repeat(9_000));
        let (status, html) = render(&warning_address(&long, Threat::Malware), true);
        assert_eq!(status, 200);
        assert!(html.contains("<strong>evil.example</strong>"));
        assert!(html.contains("too long to open from here"));
        assert!(!html.contains("Visit this site anyway"));
    }

    #[test]
    fn a_warning_that_says_nothing_is_not_shown() {
        for address in [
            "sid://warning",
            "sid://warning?threat=phishing",
            "sid://warning/other?threat=malware&host=a.example",
        ] {
            let (status, html) = render(address, true);
            assert_eq!(status, 404, "{address}");
            assert!(!html.contains("Visit this site anyway"));
        }
    }
}
