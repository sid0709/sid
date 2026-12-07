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
    let script = include_str!("codecs.js");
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
