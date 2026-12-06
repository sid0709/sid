//! The ad and tracker blocker: Brave's own engine (`adblock-rust`) over the lists Brave
//! starts with. There is one engine for the whole app. Chromium's IO thread asks it about
//! every request a page makes, the UI thread asks it for the stylesheet that hides what
//! ads leave behind, and a list update swaps in a new engine without stopping either: a
//! check holds the engine it started with until it is done.

mod lists;
mod tally;
mod tracker_hosts;

use std::sync::{Arc, LazyLock, RwLock};

use adblock::{Engine, request::Request};
use browser_core::ShieldPreferences;

pub use lists::{Status, load, status, update, update_if_due};
pub(crate) use tally::ShieldTally;
pub use tally::TallyDelta;
pub use tracker_hosts::tracker_host;

static FILTERS: RwLock<Option<Arc<Engine>>> = RwLock::new(None);
static RULES: LazyLock<RwLock<Arc<ShieldPreferences>>> = LazyLock::new(RwLock::default);

fn install(engine: Engine) {
    *FILTERS.write().unwrap_or_else(|error| error.into_inner()) = Some(Arc::new(engine));
}

fn current() -> Option<Arc<Engine>> {
    FILTERS
        .read()
        .unwrap_or_else(|error| error.into_inner())
        .clone()
}

/// Puts the person's choices to work: on or off, and the sites it is off for.
pub fn set_rules(rules: &ShieldPreferences) {
    *RULES.write().unwrap_or_else(|error| error.into_inner()) = Arc::new(rules.clone());
}

/// Whether blocking is on for a page: on in the app and not turned off for its site.
fn active_for(page: &str) -> bool {
    let rules = RULES
        .read()
        .unwrap_or_else(|error| error.into_inner())
        .clone();
    rules.enabled && (rules.allowed_sites.is_empty() || !rules.allows(page))
}

/// Whether to stop a request for `address` of the kind `kind` (adblock's names: `script`,
/// `image`, `sub_frame`, ...) made by the page at `page`. Only http(s) and ws(s) requests
/// are ever stopped.
pub(crate) fn blocks(address: &str, page: &str, kind: &str, method: &str) -> bool {
    if !["http://", "https://", "ws://", "wss://"]
        .iter()
        .any(|scheme| address.starts_with(scheme))
        || !active_for(page)
    {
        return false;
    }
    current().is_some_and(|engine| {
        Request::new(address, page, kind, method)
            .is_ok_and(|request| engine.check_network_request(&request).should_block())
    })
}

/// The script that hides what ads leave on a page's site (the lists' rules written for it):
/// one stylesheet put into the page as it starts. None when blocking is off for the page,
/// or the lists have nothing for its site. Their generic rules (tens of thousands of
/// selectors, matched again at every change of a page) are left out: they would cost time
/// on every page.
pub(crate) fn cosmetic_script(page: &str) -> Option<String> {
    if !page.starts_with("http") || !active_for(page) {
        return None;
    }
    style_script(current()?.url_cosmetic_resources(page).hide_selectors)
}

fn style_script(selectors: impl IntoIterator<Item = String>) -> Option<String> {
    let mut selectors: Vec<String> = selectors.into_iter().collect();
    if selectors.is_empty() {
        return None;
    }
    selectors.sort();
    // A rule per selector: one the browser does not understand then costs only itself.
    let css: String = selectors
        .iter()
        .map(|selector| format!("{selector}{{display:none!important}}\n"))
        .collect();
    Some(format!(
        "(function(){{var s=document.createElement('style');s.textContent={};\
         (document.head||document.documentElement).appendChild(s);}})();",
        script_string(&css)
    ))
}

/// `text` as a JavaScript string literal that cannot end the script it is in.
fn script_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '<' => out.push_str("\\u003c"),
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            c if u32::from(c) < 0x20 => out.push_str(&format!("\\u{:04x}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use adblock::{Engine, FilterSet, lists::ParseOptions, request::Request};

    use super::{script_string, style_script};

    fn engine(rules: &str) -> Engine {
        let mut set = FilterSet::new(false);
        set.add_filter_list(rules.to_owned(), ParseOptions::default());
        Engine::new_with_filter_set(set)
    }

    #[test]
    fn the_lists_rules_block_requests_and_hide_what_is_left() {
        let engine = engine("||ads.example^\nexample.org##.banner\n##.generic\n");
        let request = Request::new(
            "https://ads.example/a.js",
            "https://example.org/",
            "script",
            "get",
        )
        .unwrap();
        assert!(engine.check_network_request(&request).should_block());
        let hidden = engine
            .url_cosmetic_resources("https://example.org/page")
            .hide_selectors;
        assert!(hidden.contains(".banner"));
        assert!(!hidden.contains(".generic"));
    }

    #[test]
    fn a_stylesheet_script_hides_each_selector_and_stays_a_string() {
        assert_eq!(style_script(Vec::new()), None);
        let script = style_script(["b".to_owned(), "a[x=\"</script>\"]".to_owned()]).unwrap();
        assert!(script.contains(r#"s.textContent="a[x=\"\u003c/script>\"]{display:none!important}\nb{display:none!important}\n";"#), "{script}");
        assert_eq!(script_string("\u{1}\u{2028}"), "\"\\u0001\\u2028\"");
    }
}
