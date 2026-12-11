//! Blocking requests and hiding elements through the engine.

use super::*;

#[uniffi::export]
impl MobileShields {
    /// Whether to stop a request for `address` of the kind `kind` (`request_kind` gives it) made
    /// by the page at `page`. Only web requests are stopped, and none for a page that blocking is
    /// off for or while no engine is at work.
    pub fn should_block(&self, address: String, page: String, kind: String) -> bool {
        if !["http://", "https://", "ws://", "wss://"]
            .iter()
            .any(|scheme| address.starts_with(scheme))
            || !self.blocking_for(page.clone())
        {
            return false;
        }
        self.engine().is_some_and(|engine| {
            Request::new(&address, &page, &kind, "get")
                .is_ok_and(|request| engine.check_network_request(&request).should_block())
        })
    }

    /// The script that hides what ads leave on a page's site: one stylesheet put into the page
    /// as it starts. None when blocking is off for the page or the lists have nothing for it.
    /// Their generic rules (tens of thousands of selectors) are left out.
    pub fn hiding_script(&self, page: String) -> Option<String> {
        if !page.starts_with("http") || !self.blocking_for(page.clone()) {
            return None;
        }
        style_script(self.engine()?.url_cosmetic_resources(&page).hide_selectors)
    }
}

pub(super) fn style_script(selectors: impl IntoIterator<Item = String>) -> Option<String> {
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
