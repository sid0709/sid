//! The pages of Settings that are not in its list, drawn in GPUI: what this build is
//! (`system/information`), its graphics and media codecs, the open tabs, the task manager, the
//! preferences, the policy, the agent's runs, the downloads of this session, the open-source notices, and
//! the Chromium addresses Sid has no page for. The entry of the list they belong to stays marked.

mod dino;
mod downloads;
mod facts;
mod probes;
mod runs;
mod tabs;
mod tasks;

use browser_core::{InternalUrl, builtin_pages};
use gpui::{AnyElement, Context};

use super::{Look, Section};
use crate::{locale::t, pages::PageSnapshot, window::BrowserWindow};

/// Which facts a page of what this build is gives; they are the same, under four names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Facts {
    Information,
    Components,
    Sandbox,
    Profile,
}

/// A page of Settings drawn here that is not a section of its list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Detail {
    Facts(Facts),
    /// What the web engine says of the graphics it renders with.
    Graphics,
    /// Which audio and video formats the web engine says it plays.
    Codecs,
    Tabs,
    Tasks,
    Preferences,
    Dino,
    Policy,
    Blocked,
    Runs,
    /// A frame Chromium makes of its own: its name.
    Embedded(&'static str),
    /// A Chromium address Sid has no page for: its host, as `browser_core::builtin_pages` lists it.
    Chromium(&'static str),
    Credits,
    /// The downloads of this session, with what can be done with each.
    Downloads,
    /// An address of Settings that is none of these.
    Unavailable,
}

impl Detail {
    /// The page an address of Settings shows, when it is one of these; none for a section of the
    /// list or an address that is not Settings'.
    pub(crate) fn of(address: &str) -> Option<Self> {
        Self::of_url(&super::settings_url(address)?)
    }

    /// The same, for an address of Settings read already.
    pub(super) fn of_url(url: &InternalUrl) -> Option<Self> {
        let path = url.path.as_str();
        // What a page posts to is not a page.
        if path.starts_with("apply/") {
            return None;
        }
        Some(match path {
            "help/credits" => Self::Credits,
            "downloads/history" => Self::Downloads,
            _ => match path.strip_prefix("system/") {
                Some(system) => Self::of_system(system),
                None => return None,
            },
        })
    }

    /// The page under `system/` named `system`.
    fn of_system(system: &str) -> Self {
        let (name, suffix) = system.split_once('/').unwrap_or((system, ""));
        match name {
            "information" => Self::Facts(Facts::Information),
            "components" => Self::Facts(Facts::Components),
            "sandbox" => Self::Facts(Facts::Sandbox),
            "profile-internals" => Self::Facts(Facts::Profile),
            "gpu" => Self::Graphics,
            "codecs" => Self::Codecs,
            "inspect" | "discards" => Self::Tabs,
            "tasks" => Self::Tasks,
            "prefs-internals" => Self::Preferences,
            "dino" => Self::Dino,
            "policy" => Self::Policy,
            "blocked" => Self::Blocked,
            "runs" => Self::Runs,
            "untrusted" => browser_core::CHROMIUM_EMBEDDED_PAGES
                .iter()
                .find(|page| **page == suffix)
                .map_or(Self::Unavailable, |page| Self::Embedded(page)),
            name => builtin_pages()
                .iter()
                .find(|page| page.host == name)
                .map_or(Self::Unavailable, |page| Self::Chromium(page.host)),
        }
    }

    /// The section of the list whose entry stays marked while this page is shown.
    pub(crate) fn section(self) -> Option<Section> {
        match self {
            Self::Credits => Some(Section::About),
            Self::Downloads => Some(Section::Downloads),
            Self::Unavailable => None,
            _ => Some(Section::System),
        }
    }

    /// The page's title, and the line under it that says what it is for.
    pub(super) fn head(self) -> (String, String) {
        let said =
            |title: &'static str, line: &'static str| (t(title).to_owned(), t(line).to_owned());
        match self {
            Self::Facts(Facts::Information) => said(
                "System information",
                "This build of Sid and its active profile.",
            ),
            Self::Facts(Facts::Components) => {
                said("Components", "Versions of the browser components.")
            }
            Self::Facts(Facts::Sandbox) => said("Sandbox", "Chromium’s process isolation."),
            Self::Facts(Facts::Profile) => said(
                "Profile information",
                "The active profile and its data folder.",
            ),
            Self::Graphics => said("Graphics", "Rendering APIs available to Sid."),
            Self::Codecs => said(
                "Media codecs",
                "Which audio and video formats this build of Sid can play.",
            ),
            Self::Tabs => said("Open tabs", "Tabs in this window."),
            Self::Tasks => said(
                "Task manager",
                "What each tab and part of Sid is using, updated every second.",
            ),
            Self::Preferences => said("Browser preferences", "Preferences for this profile."),
            Self::Dino => said("Dino", "Press Space or click the game to jump."),
            Self::Policy => said("Policy", "Enterprise policies applied to this browser."),
            Self::Blocked => said("Site blocked", ""),
            Self::Runs => said(
                "Agent runs",
                "Each run's task, its steps and the screens the agent saw.",
            ),
            Self::Embedded(_) => said("Embedded Chromium page", ""),
            Self::Chromium(host) => {
                let title = builtin_pages()
                    .iter()
                    .find(|page| page.host == host)
                    .map_or("", |page| t(page.title));
                (title.to_owned(), String::new())
            }
            Self::Credits => said("Open-source notices", ""),
            Self::Downloads => {
                let (title, line) = Section::Downloads
                    .entry()
                    .map_or(("", ""), |entry| (t(entry.title), t(entry.detail)));
                (title.to_owned(), line.to_owned())
            }
            Self::Unavailable => said("Page unavailable", ""),
        }
    }
}

/// The rows and groups of a page.
pub(super) fn body(
    detail: Detail,
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    match detail {
        Detail::Facts(_) => facts::information(snap, look),
        Detail::Preferences => facts::preferences(snap, look),
        Detail::Policy => facts::policy(snap, look),
        Detail::Blocked => facts::blocked(look, cx),
        Detail::Embedded(name) => facts::embedded(name, look),
        Detail::Chromium(host) => facts::chromium(host, look, cx),
        Detail::Credits => facts::credits(look, cx),
        Detail::Downloads => downloads::render(snap, look, cx),
        Detail::Unavailable => facts::unavailable(look, cx),
        Detail::Tabs => tabs::render(snap, look, cx),
        Detail::Tasks => tasks::render(snap, look, cx),
        Detail::Runs => runs::render(snap, look, cx),
        Detail::Graphics => probes::graphics(look),
        Detail::Codecs => probes::codecs(look),
        Detail::Dino => dino::render(look, cx),
    }
}

/// The sheet over a page, when it has one open.
pub(super) fn sheet(
    detail: Detail,
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Option<AnyElement> {
    match detail {
        Detail::Downloads => downloads::sheet(snap, look, cx),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(path: &str) -> Option<Detail> {
        Detail::of(&format!("sid://settings/{path}"))
    }

    #[test]
    fn the_pages_under_system_are_found_by_their_addresses() {
        assert_eq!(
            of("system/information"),
            Some(Detail::Facts(Facts::Information))
        );
        assert_eq!(
            of("system/components"),
            Some(Detail::Facts(Facts::Components))
        );
        assert_eq!(of("system/sandbox"), Some(Detail::Facts(Facts::Sandbox)));
        assert_eq!(
            of("system/profile-internals"),
            Some(Detail::Facts(Facts::Profile))
        );
        assert_eq!(of("system/gpu"), Some(Detail::Graphics));
        assert_eq!(of("system/codecs"), Some(Detail::Codecs));
        assert_eq!(of("system/inspect"), Some(Detail::Tabs));
        assert_eq!(of("system/discards"), Some(Detail::Tabs));
        assert_eq!(of("system/tasks"), Some(Detail::Tasks));
        assert_eq!(of("system/prefs-internals"), Some(Detail::Preferences));
        assert_eq!(of("system/dino"), Some(Detail::Dino));
        assert_eq!(of("system/policy"), Some(Detail::Policy));
        assert_eq!(
            of("system/blocked?address=https%3A%2F%2Fa.example"),
            Some(Detail::Blocked)
        );
        assert_eq!(of("system/runs"), Some(Detail::Runs));
        assert_eq!(
            of("system/runs?run=20261204-140312-a1b2"),
            Some(Detail::Runs)
        );
        assert_eq!(of("help/credits"), Some(Detail::Credits));
        assert_eq!(of("downloads/history"), Some(Detail::Downloads));
    }

    #[test]
    fn a_frame_chromium_makes_and_a_chromium_address_are_found_and_nothing_else_is() {
        assert_eq!(
            of("system/untrusted/print"),
            Some(Detail::Embedded("print"))
        );
        assert_eq!(of("system/untrusted/nothing"), Some(Detail::Unavailable));
        assert_eq!(of("system/nothing-at-all"), Some(Detail::Unavailable));
        // Every Chromium address Sid knows has its page.
        for page in builtin_pages() {
            // The ones that are pages of their own (a section, the tasks) are not these.
            let found = of(&format!("system/{}", page.host));
            assert!(found.is_some(), "{}", page.host);
        }
    }

    #[test]
    fn what_is_a_section_or_not_a_page_is_not_found_here() {
        assert_eq!(of(""), None);
        assert_eq!(of("system"), None);
        assert_eq!(of("downloads"), None);
        assert_eq!(of("help"), None);
        assert_eq!(of("apply/theme"), None);
        assert_eq!(of("nothing"), None);
        assert_eq!(Detail::of("https://example.com/system/tasks"), None);
        assert_eq!(Detail::of("sid://history"), None);
    }

    #[test]
    fn a_page_marks_the_section_it_belongs_to_in_the_list() {
        assert_eq!(Detail::Credits.section(), Some(Section::About));
        assert_eq!(Detail::Downloads.section(), Some(Section::Downloads));
        assert_eq!(Detail::Tasks.section(), Some(Section::System));
        assert_eq!(
            Detail::Chromium("gpu-internals").section(),
            Some(Section::System)
        );
        assert_eq!(Detail::Unavailable.section(), None);
        // The entry is in the list, so something is marked.
        for section in [Section::About, Section::Downloads, Section::System] {
            assert!(section.entry().is_some());
        }
    }

    #[test]
    fn every_page_has_a_title_and_what_it_is_for_in_korean_too() {
        let pages = [
            Detail::Facts(Facts::Information),
            Detail::Facts(Facts::Components),
            Detail::Facts(Facts::Sandbox),
            Detail::Facts(Facts::Profile),
            Detail::Graphics,
            Detail::Codecs,
            Detail::Tabs,
            Detail::Tasks,
            Detail::Preferences,
            Detail::Dino,
            Detail::Policy,
            Detail::Blocked,
            Detail::Runs,
            Detail::Embedded("print"),
            Detail::Credits,
            Detail::Downloads,
            Detail::Unavailable,
        ];
        for page in pages {
            let (title, _) = page.head();
            assert!(!title.is_empty(), "{page:?}");
        }
        let (_, missing) =
            crate::locale::testing::drawn_in(true, || pages.map(|page| page.head()).len());
        assert!(missing.is_empty(), "{missing:?}");
    }
}
