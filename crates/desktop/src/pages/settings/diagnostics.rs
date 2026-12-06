use std::env::consts::{ARCH, OS};

use browser_core::{BuiltinGroup, CHROMIUM_EMBEDDED_PAGES, InternalUrl, builtin_pages};

use super::{CEF_VERSION, CHROMIUM_VERSION, PageSnapshot, SID_VERSION, controls::*, esc, library};

pub(super) struct Detail {
    pub title: &'static str,
    pub icon: &'static str,
    pub description: &'static str,
    pub body: String,
    pub script: &'static str,
}

pub(super) fn detail(url: &InternalUrl, snap: &PageSnapshot) -> Option<Detail> {
    if url.path == "help/credits" {
        return Some(make("Open-source notices", "info", "", credits(), ""));
    }
    let path = url.path.strip_prefix("system/")?;
    let (name, suffix) = path.split_once('/').unwrap_or((path, ""));
    let detail = match name {
        "information" | "components" | "sandbox" | "profile-internals" => {
            let (title, description) = match name {
                "components" => ("Components", "Versions of the browser components."),
                "sandbox" => ("Sandbox", "Chromium’s process isolation."),
                "profile-internals" => (
                    "Profile information",
                    "The active profile and its data folder.",
                ),
                _ => (
                    "System information",
                    "This build of Sid and its active profile.",
                ),
            };
            make(title, "wrench", description, facts(snap), "")
        }
        "gpu" => make(
            "Graphics",
            "gauge",
            "Rendering APIs available to Sid.",
            graphics(),
            include_str!("diagnostics/graphics.js"),
        ),
        "codecs" => make(
            "Media codecs",
            "film",
            "Which audio and video formats this build of Sid can play.",
            codecs(),
            include_str!("diagnostics/codecs.js"),
        ),
        "inspect" | "discards" => make(
            "Open tabs",
            "sliders",
            "Tabs in this window.",
            library::tabs(url, snap),
            "",
        ),
        "tasks" => make(
            "Task manager",
            "gauge",
            "What each tab and part of Sid is using, updated every second.",
            super::tasks::page(snap),
            super::tasks::SCRIPT,
        ),
        "prefs-internals" => make(
            "Browser preferences",
            "gear",
            "Preferences for this profile.",
            preferences(snap),
            "",
        ),
        "dino" => make(
            "Dino",
            "globe",
            "Press Space or click the game to jump.",
            format!(
                r#"<canvas class="diagnostic-game" id="game" width="640" height="180"></canvas><p id="score">{}</p>"#,
                Text::Words("Score 0").html()
            ),
            include_str!("diagnostics/dino.js"),
        ),
        "policy" => make(
            "Policy",
            "info",
            "Enterprise policies applied to this browser.",
            policy_page(snap),
            "",
        ),
        "blocked" => make("Site blocked", "info", "", blocked(&url.query), ""),
        "runs" => {
            let runs = snap.agent.as_ref().and_then(|view| view.runs.clone());
            let chosen = url::form_urlencoded::parse(url.query.as_bytes())
                .find(|(key, _)| key == "run")
                .map(|(_, value)| value.into_owned());
            let body = match (&runs, chosen) {
                (None, _) => card(&row("Runs are kept in regular windows.", "", "")),
                (Some(runs), Some(run)) => super::runs::detail(runs, &run),
                (Some(runs), None) => super::runs::list(runs),
            };
            make(
                "Agent runs",
                "steps",
                "Each run's task, its steps and the screens the agent saw.",
                body,
                "",
            )
        }
        "untrusted" if CHROMIUM_EMBEDDED_PAGES.contains(&suffix) => make(
            "Embedded Chromium page",
            "info",
            "",
            card(&row("Chromium interface frame", data(suffix), "")),
            "",
        ),
        name => {
            let page = builtin_pages().iter().find(|page| page.host == name)?;
            let body = match page.group {
                BuiltinGroup::Command => {
                    card(&row(page.summary, "The address is listed for reference.", ""))
                }
                BuiltinGroup::Removed => card(&row(page.summary, "", "")),
                // Sid knows the address so that a Chrome link lands somewhere, but has no
                // page for it: it says so, and points to what it does have.
                _ => card(
                    &[
                        row(
                            page.summary,
                            "Sid has no page for this Chromium address: it shows internals Sid does not expose.",
                            "",
                        ),
                        row_link(
                            "System information",
                            "This build of Sid, its engine and its profile.",
                            "sid://settings/system/information",
                        ),
                    ]
                    .concat(),
                ),
            };
            make(page.title, "wrench", "", body, "")
        }
    };
    Some(detail)
}

fn policy_page(snap: &PageSnapshot) -> String {
    let entries = snap.policy.policy.entries();
    let mut rows: Vec<String> = entries
        .iter()
        .map(|(name, value)| row(data(name), data(value), ""))
        .collect();
    if entries.is_empty() {
        rows.push(row("No policies are set", "", ""));
    }
    rows.push(row("Where Sid reads its policy", &snap.policy.note, ""));
    card(&rows.concat())
}

fn make(
    title: &'static str,
    icon: &'static str,
    description: &'static str,
    body: String,
    script: &'static str,
) -> Detail {
    Detail {
        title,
        icon,
        description,
        body,
        script,
    }
}

fn facts(snap: &PageSnapshot) -> String {
    let rows: String = [
        ("Sid", data(SID_VERSION)),
        ("Chromium", data(CHROMIUM_VERSION)),
        ("Chromium Embedded Framework", data(CEF_VERSION)),
        ("System", data(&format!("{OS} {ARCH}"))),
        ("Profile", data(&snap.profile_name)),
        ("Profile files", data(&snap.profile_path)),
        (
            "Windowless rendering",
            Text::Words(if cfg!(target_os = "linux") {
                "On"
            } else {
                "Off"
            }),
        ),
        (
            "Remote debugging",
            match browser_core::remote_debugging_port() {
                None => Text::Words("Off. Start Sid with SID_REMOTE_DEBUGGING_PORT to turn it on."),
                Some(0) => Text::Words("On with an automatically selected loopback port."),
                Some(port) => phrase(
                    "On at 127.0.0.1:{}: programs on this computer can drive Sid",
                    &[&port],
                ),
            },
        ),
    ]
    .into_iter()
    .map(|(title, value)| row(title, value, ""))
    .collect();
    card(&rows)
}

fn preferences(snap: &PageSnapshot) -> String {
    card(
        &[
            row(
                "Appearance",
                if snap.is_light() { "Light" } else { "Dark" },
                "",
            ),
            row("Search engine", data(snap.search_engine.name()), ""),
            row(
                "Restore session",
                if snap.restore_session { "On" } else { "Off" },
                "",
            ),
            row("Site exceptions", snap.site.rules.len().to_string(), ""),
        ]
        .concat(),
    )
}

fn graphics() -> String {
    let rows: String = [
        ("WebGL 2", "webgl2"),
        ("WebGL", "webgl"),
        ("WebGPU", "webgpu"),
    ]
    .into_iter()
    .map(|(title, id)| {
        row(
            title,
            "",
            &format!(
                r#"<span class="detail" id="{id}">{}</span>"#,
                Text::Words("Checking…").html()
            ),
        )
    })
    .collect();
    card(&rows)
}

/// What the Media codecs page asks the engine about: the id its script finds each row by, the
/// name, the container and the codec strings that are tried with it. A build made without
/// proprietary codecs says no to the first two (docs/cef-codecs.md); VP9, AV1 and Opus are in
/// every Chromium.
const FORMATS: [(&str, &str, &str, &[&str]); 5] = [
    (
        "h264",
        "H.264 video",
        "video/mp4",
        &["avc1.42E01E", "avc1.640028"],
    ),
    ("aac", "AAC audio", "audio/mp4", &["mp4a.40.2"]),
    ("vp9", "VP9 video", "video/webm", &["vp9"]),
    ("av1", "AV1 video", "video/mp4", &["av01.0.05M.08"]),
    ("opus", "Opus audio", "audio/webm", &["opus"]),
];

/// The three answers a row of the Media codecs page can show, all in the page and in the
/// language of Sid's screens: the script only chooses which one is visible.
fn answers() -> String {
    format!(
        r#"<span data-codec-state="checking">{}</span><span data-codec-state="supported" hidden>{}</span><span data-codec-state="unsupported" hidden>{}</span>"#,
        Text::Words("Checking…").html(),
        Text::Words("Supported").html(),
        Text::Words("Not supported by this build").html(),
    )
}

/// The Media codecs page: one row for each format, answered by `diagnostics/codecs.js` from the
/// types in the row's `data-types` (separated by `|`).
fn codecs() -> String {
    let mut rows: String = FORMATS
        .iter()
        .map(|(id, title, container, codecs)| {
            let types: Vec<String> = codecs
                .iter()
                .map(|codec| format!(r#"{container}; codecs="{codec}""#))
                .collect();
            row(
                *title,
                format!("{container} · {}", codecs.join(", ")),
                &format!(
                    r#"<span class="detail" data-codec="{id}" data-types="{}">{}</span>"#,
                    esc(&types.join("|")),
                    answers(),
                ),
            )
        })
        .collect();
    rows += &row(
        "Protected video (DRM)",
        "Widevine is not included in this build, so services that need it do not play.",
        "",
    );
    card(&rows)
}

fn credits() -> String {
    card(
        &[
            row(
                "Sid",
                "This browser. All rights reserved; the notice is in the LICENSE file that ships with Sid.",
                "",
            ),
            row(
                "Chromium",
                "The browser engine. BSD-3-Clause, with the licenses of its own components in CREDITS.html.",
                "",
            ),
            row(
                "Chromium Embedded Framework",
                "Hosts Chromium inside Sid. BSD-3-Clause, in LICENSE.txt.",
                "",
            ),
            row("GPUI", "Draws Sid’s native interface. Apache-2.0.", ""),
            row(
                "Rust crates",
                "Each under its own license, as Cargo.lock lists them.",
                "",
            ),
            row(
                "License files",
                "The notices that ship with Sid, in its folder.",
                &submit("reveal-licenses", "open", "help/credits", "Show"),
            ),
        ]
        .concat(),
    )
}

/// What a tab shows in place of a site the administrator's policy blocks.
fn blocked(query: &str) -> String {
    let address = url::form_urlencoded::parse(query.as_bytes())
        .find(|(key, _)| key == "address")
        .map(|(_, value)| value.into_owned())
        .unwrap_or_default();
    let site = url::Url::parse(&address)
        .ok()
        .and_then(|url| url.host_str().map(str::to_owned))
        .unwrap_or(address);
    card(
        &[
            row("Your organization blocked this site", &site, ""),
            row_link(
                "Policy",
                "The policies your organization set for Sid.",
                "sid://settings/system/policy",
            ),
        ]
        .concat(),
    )
}

#[cfg(test)]
mod tests {
    use browser_core::{InternalUrl, Profile};

    use super::*;

    const IDS: [&str; 5] = ["h264", "aac", "vp9", "av1", "opus"];

    fn page(path: &str) -> Option<Detail> {
        let snap = crate::pages::snapshot(&Profile::default(), false, "", "", false, true);
        let url = InternalUrl {
            host: "settings".into(),
            path: path.into(),
            query: String::new(),
            fragment: String::new(),
        };
        detail(&url, &snap)
    }

    /// The part of the Media codecs page's body that belongs to each of the five formats.
    fn cells(body: &str) -> Vec<&str> {
        let starts: Vec<usize> = IDS
            .iter()
            .map(|id| {
                body.find(&format!(r#"data-codec="{id}""#))
                    .unwrap_or_else(|| panic!("no row for {id}"))
            })
            .collect();
        assert!(
            starts.windows(2).all(|pair| pair[0] < pair[1]),
            "the formats are out of order: {starts:?}"
        );
        (0..IDS.len())
            .map(|at| &body[starts[at]..starts.get(at + 1).copied().unwrap_or(body.len())])
            .collect()
    }

    #[test]
    fn the_codecs_page_is_one_of_the_system_pages() {
        let found = page("system/codecs").expect("system/codecs is a page");
        assert_eq!(found.title, "Media codecs");
        assert_eq!(found.icon, "film");
        assert_eq!(
            found.description,
            "Which audio and video formats this build of Sid can play."
        );
        assert!(found.script.contains("canPlayType"));
        assert!(page("system/codecs-nothing").is_none());
    }

    #[test]
    fn it_lists_the_five_formats_in_order_with_only_the_waiting_answer_showing() {
        let body = page("system/codecs").unwrap().body;
        for (id, cell) in IDS.iter().zip(cells(&body)) {
            assert!(
                cell.contains(r#"<span data-codec-state="checking">Checking…</span>"#),
                "{id}: {cell}"
            );
            assert!(
                cell.contains(r#"<span data-codec-state="supported" hidden>Supported</span>"#),
                "{id}: {cell}"
            );
            assert!(
                cell.contains(
                    r#"<span data-codec-state="unsupported" hidden>Not supported by this build</span>"#
                ),
                "{id}: {cell}"
            );
            assert_eq!(cell.matches(" hidden>").count(), 2, "{id}: {cell}");
        }
        for name in [
            "H.264 video",
            "AAC audio",
            "VP9 video",
            "AV1 video",
            "Opus audio",
        ] {
            assert!(body.contains(name), "no row called {name}");
        }
    }

    #[test]
    fn each_format_is_asked_about_with_its_own_types() {
        let body = page("system/codecs").unwrap().body;
        let types = |cell: &str| {
            let start = cell.find("data-types=\"").unwrap() + "data-types=\"".len();
            let end = start + cell[start..].find('"').unwrap();
            cell[start..end].replace("&quot;", "\"")
        };
        let asked: Vec<String> = cells(&body).into_iter().map(types).collect();
        assert_eq!(
            asked,
            [
                r#"video/mp4; codecs="avc1.42E01E"|video/mp4; codecs="avc1.640028""#,
                r#"audio/mp4; codecs="mp4a.40.2""#,
                r#"video/webm; codecs="vp9""#,
                r#"video/mp4; codecs="av01.0.05M.08""#,
                r#"audio/webm; codecs="opus""#,
            ]
        );
        // The container and the codec strings are told in each row, whatever the language.
        assert!(
            body.contains("video/mp4 · avc1.42E01E, avc1.640028"),
            "{body}"
        );
    }

    #[test]
    fn the_page_says_that_protected_video_is_not_included() {
        let body = page("system/codecs").unwrap().body;
        let drm = body.find("Protected video (DRM)").expect("a DRM row");
        assert!(
            drm > body.find("data-codec=\"opus\"").unwrap(),
            "it comes last"
        );
        assert!(body.contains("Widevine is not included in this build"));
    }

    #[test]
    fn the_script_draws_no_text_of_its_own_in_any_language() {
        let script = include_str!("diagnostics/codecs.js");
        for write in ["textContent", "innerHTML", "innerText", "insertAdjacent"] {
            assert!(!script.contains(write), "the script writes with {write}");
        }
        for words in ["Checking…", "Supported", "Not supported by this build"] {
            for quote in ['\'', '"', '`'] {
                assert!(
                    !script.contains(&format!("{quote}{words}{quote}")),
                    "the script has {words:?} as a string: the page holds those words"
                );
            }
        }
        // Whatever the table of the scripts knows, none of it is a string of this script.
        let (korean, _) =
            crate::locale::testing::drawn_in(true, || crate::locale::script(script).into_owned());
        assert_eq!(korean, script);
    }

    #[test]
    fn the_codecs_page_is_told_in_korean_with_the_same_markup() {
        let (korean, missing) =
            crate::locale::testing::drawn_in(true, || page("system/codecs").unwrap().body);
        assert!(missing.is_empty(), "no Korean for {missing:?}");
        for text in [
            "지원됨",
            "이 빌드에서 지원되지 않음",
            "확인 중…",
            "H.264 동영상",
            "AAC 오디오",
        ] {
            assert!(korean.contains(text), "{text}");
        }
        // The ids and the types are what the script reads, so they are never told.
        assert!(korean.contains(r#"data-codec="h264""#));
        assert!(korean.contains(r#"data-codec-state="supported" hidden>"#));
        assert!(korean.contains("avc1.42E01E"));
    }

    #[test]
    fn the_licence_row_does_not_claim_a_license_the_repository_does_not_have() {
        let notices = credits();
        assert!(!notices.contains("MIT or Apache"), "{notices}");
        assert!(notices.contains("All rights reserved"));
    }
}
