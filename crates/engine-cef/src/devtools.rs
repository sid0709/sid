//! What Developer Tools are on every system: the panel they open on and the address of the
//! front-end Chromium bundles. The tools themselves are hosted by `inspector` where they dock
//! beside the page (macOS, Windows), and by Chromium's own window elsewhere.

/// The panel Developer Tools open on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DevToolsPanel {
    /// Elements, with the element under the pointer selected when the tools were asked for one.
    #[default]
    Elements,
    /// The JavaScript console.
    Console,
}

/// Where Chromium serves the front-end from, inside the browser: not a network address.
#[cfg_attr(not(any(target_os = "macos", target_os = "windows")), allow(dead_code))]
pub(crate) const FRONTEND: &str = "devtools://devtools/bundled/devtools_app.html";

impl DevToolsPanel {
    /// The name the front-end gives the panel.
    #[cfg_attr(not(any(target_os = "macos", target_os = "windows")), allow(dead_code))]
    pub(crate) fn id(self) -> &'static str {
        match self {
            Self::Elements => "elements",
            Self::Console => "console",
        }
    }

    /// The front-end's address with this panel up front. Chromium accepts `panel` in the query
    /// of a front-end address for the panels named above (`SanitizeFrontendQueryParam`).
    #[cfg_attr(not(any(target_os = "macos", target_os = "windows")), allow(dead_code))]
    pub(crate) fn address(self) -> String {
        match self {
            Self::Elements => FRONTEND.to_owned(),
            Self::Console => format!("{FRONTEND}?panel={}", self.id()),
        }
    }
}

/// Whether `address` is the front-end, with or without the query it was opened with.
#[cfg_attr(not(any(target_os = "macos", target_os = "windows")), allow(dead_code))]
pub(crate) fn is_frontend(address: &str) -> bool {
    address
        .strip_prefix(FRONTEND)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('?') || rest.starts_with('#'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_panel_has_the_address_chromium_allows() {
        assert_eq!(DevToolsPanel::Elements.address(), FRONTEND);
        assert_eq!(
            DevToolsPanel::Console.address(),
            "devtools://devtools/bundled/devtools_app.html?panel=console"
        );
        assert_eq!(DevToolsPanel::default(), DevToolsPanel::Elements);
    }

    #[test]
    fn only_the_front_end_is_the_front_end() {
        for panel in [DevToolsPanel::Elements, DevToolsPanel::Console] {
            assert!(is_frontend(&panel.address()));
        }
        assert!(is_frontend(&format!("{FRONTEND}#console")));
        assert!(!is_frontend(
            "devtools://devtools/bundled/devtools_app.html.evil/x"
        ));
        assert!(!is_frontend("devtools://devtools/bundled/inspector.html"));
        assert!(!is_frontend("https://example.com/"));
        assert!(!is_frontend(""));
    }
}
