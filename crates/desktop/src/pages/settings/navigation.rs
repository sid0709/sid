mod entries;

use std::fmt::Write as _;

use super::{esc, icons::icon};

pub(super) use entries::GROUPS;
use entries::LIBRARY;

/// The list of sections. The title and the search above it are drawn with the page (settings.rs),
/// outside the list, which inplace.js swaps when another section is shown.
pub(super) fn navigation(path: &str) -> (String, Option<&'static Entry>) {
    let t = crate::locale::t;
    let mut nav = String::new();
    let mut current = LIBRARY.iter().find(|entry| entry.id == path);
    for (group, entries) in GROUPS {
        write!(nav, r#"<div class="group">{}</div>"#, esc(t(group))).unwrap();
        for entry in *entries {
            let active = if entry.id == path {
                current = Some(entry);
                r#"aria-current="page""#
            } else {
                ""
            };
            let trail = if entry.id == "extensions" {
                format!(
                    r#"<span class="trail">{}</span>"#,
                    icon("arrow-up-right", 12, 2.8)
                )
            } else {
                String::new()
            };
            write!(
                nav,
                r#"<a class="item" href="{}" {active}><span class="mark">{}</span><span class="label">{}</span>{trail}</a>"#,
                entry.href(),
                icon(entry.icon, 17, 1.45),
                esc(t(entry.title))
            ).unwrap();
        }
    }
    (nav, current)
}

pub(super) struct Entry {
    pub id: &'static str,
    pub title: &'static str,
    pub icon: &'static str,
    pub detail: &'static str,
    pub terms: &'static str,
}

impl Entry {
    pub fn href(&self) -> String {
        let id = match self.id {
            "memory" => "vault",
            "sign-in" => "signin",
            "connected-apps" => "apps",
            "command-line" => "terminal",
            "onStartup" => "startup",
            "start-page" => "tabs",
            id => id,
        };
        format!("sid://settings/{id}")
    }
}
