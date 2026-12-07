use super::*;

const ALPHA: &str = "abcdefghijklmnopabcdefghijklmnop";
const BETA: &str = "ponmlkjihgfedcbaponmlkjihgfedcba";

#[test]
fn a_snapshot_of_two_buttons_is_read() {
    let png = base64::engine::general_purpose::STANDARD.encode([0x89, b'P', b'N', b'G', 1, 2]);
    let text = format!(
        r#"{{"v":1,"tab":12,"actions":[
            {{"id":"{ALPHA}","name":"Counter","type":"action","title":"3 blocked","badge":"3",
              "badge_bg":4278190335,"badge_fg":4294967295,"visible":true,
              "popup":"popup.html","icon_png":"{png}"}},
            {{"id":"{BETA}","name":"Old","type":"page_action","title":"","badge":"",
              "badge_bg":0,"badge_fg":0,"visible":false,"popup":""}}
        ]}}"#
    );
    let snapshot = parse_snapshot(&text).unwrap();
    assert_eq!(snapshot.actions.len(), 2);
    let alpha = snapshot.get(ALPHA).unwrap();
    assert_eq!(alpha.name, "Counter");
    assert_eq!(alpha.kind, ActionKind::Action);
    assert_eq!(alpha.title, "3 blocked");
    assert_eq!(alpha.badge, "3");
    assert_eq!(alpha.badge_background, 0xFF00_00FF);
    assert_eq!(alpha.badge_text_color, 0xFFFF_FFFF);
    assert!(alpha.visible);
    assert_eq!(alpha.popup.as_deref(), Some("popup.html"));
    assert_eq!(
        alpha.icon_png.as_deref(),
        Some(&[0x89, b'P', b'N', b'G', 1, 2][..])
    );
    let beta = snapshot.get(BETA).unwrap();
    assert_eq!(beta.kind, ActionKind::PageAction);
    assert!(!beta.visible);
    assert_eq!(beta.popup, None, "an empty popup is no popup");
    assert_eq!(beta.icon_png, None);
    assert!(snapshot.get("missing").is_none());
}

#[test]
fn a_missing_field_is_empty_and_a_button_is_shown_unless_the_engine_says_not() {
    let text = format!(r#"{{"actions":[{{"id":"{ALPHA}"}}]}}"#);
    let action = parse_snapshot(&text).unwrap().actions.remove(0);
    assert_eq!(action.id, ALPHA);
    assert_eq!(action.kind, ActionKind::Action);
    assert!(action.name.is_empty() && action.title.is_empty() && action.badge.is_empty());
    assert_eq!((action.badge_background, action.badge_text_color), (0, 0));
    assert!(action.visible, "no `visible` means shown");
    assert_eq!((action.popup, action.icon_png), (None, None));
    // Fields of another kind are the same as missing ones; fields of a later revision are kept out.
    let odd = format!(
        r#"{{"actions":[{{"id":"{ALPHA}","title":7,"badge":["x"],"visible":"no","badge_bg":"red","later":{{"x":1}}}}]}}"#
    );
    let action = parse_snapshot(&odd).unwrap().actions.remove(0);
    assert!(action.title.is_empty() && action.badge.is_empty());
    assert!(action.visible);
    assert_eq!(action.badge_background, 0);
}

#[test]
fn colours_come_as_unsigned_or_signed_integers_and_mean_the_same() {
    let colour = |value: &str| {
        let text = format!(r#"{{"actions":[{{"id":"{ALPHA}","badge_bg":{value}}}]}}"#);
        parse_snapshot(&text).unwrap().actions[0].badge_background
    };
    assert_eq!(colour("4294901760"), 0xFFFF_0000);
    assert_eq!(
        colour("-65536"),
        0xFFFF_0000,
        "the same bits as a signed int"
    );
    assert_eq!(colour("-16777216"), 0xFF00_0000);
    assert_eq!(colour("0"), 0);
    assert_eq!(colour("2147483648"), 0x8000_0000);
    // Not a colour: too large for 32 bits, fractional, not a number.
    assert_eq!(colour("4294967296"), 0);
    assert_eq!(colour("-2147483649"), 0);
    assert_eq!(colour("1.5"), 0);
    assert_eq!(colour("null"), 0);
    assert_eq!(colour(r#""255""#), 0);
}

#[test]
fn an_entry_that_is_not_an_extension_is_left_out_and_the_rest_stay() {
    let text = format!(
        r#"{{"actions":[{{"id":"not an id"}},{{"name":"no id"}},7,null,{{"id":"{ALPHA}"}},{{"id":"{ALPHA}x"}}]}}"#
    );
    let snapshot = parse_snapshot(&text).unwrap();
    assert_eq!(snapshot.actions.len(), 1);
    assert_eq!(snapshot.actions[0].id, ALPHA);
}

#[test]
fn a_picture_that_does_not_decode_or_is_too_big_is_no_picture() {
    let one = |icon: &str| {
        let text = format!(r#"{{"actions":[{{"id":"{ALPHA}","icon_png":"{icon}"}}]}}"#);
        parse_snapshot(&text).unwrap().actions[0].icon_png.clone()
    };
    assert_eq!(one("AQID"), Some(vec![1, 2, 3]));
    assert_eq!(one("AQI"), Some(vec![1, 2]), "no padding is read too");
    assert_eq!(one("not base64!"), None);
    assert_eq!(one(""), None);
    let big = base64::engine::general_purpose::STANDARD.encode(vec![7u8; MAX_ICON_BYTES + 1]);
    assert_eq!(one(&big), None);
    let fits = base64::engine::general_purpose::STANDARD.encode(vec![7u8; MAX_ICON_BYTES]);
    assert_eq!(one(&fits).map(|bytes| bytes.len()), Some(MAX_ICON_BYTES));
}

#[test]
fn what_is_not_a_json_object_is_not_a_snapshot_and_no_actions_is_an_empty_one() {
    for junk in [
        "",
        "{",
        "[]",
        "null",
        "42",
        "\"actions\"",
        "not json",
        "\u{0}",
    ] {
        assert_eq!(parse_snapshot(junk), None, "{junk:?}");
    }
    assert_eq!(parse_snapshot("{}"), Some(ActionSnapshot::default()));
    assert_eq!(
        parse_snapshot(r#"{"v":1,"actions":"none"}"#),
        Some(ActionSnapshot::default())
    );
    assert_eq!(
        parse_snapshot(r#"{"v":1,"actions":[]}"#),
        Some(ActionSnapshot::default())
    );
    let long = format!(r#"{{"x":"{}"}}"#, "x".repeat(MAX_SNAPSHOT_BYTES));
    assert_eq!(parse_snapshot(&long), None);
}

#[test]
fn the_numbers_the_engine_answers_with_mean_what_the_header_says() {
    let header = include_str!("../../../../../packaging/cef-build/engine/include/sid_engine.h");
    let define = |name: &str| -> i32 {
        header
            .lines()
            .find_map(|line| {
                let mut words = line.split_whitespace();
                (words.next() == Some("#define") && words.next() == Some(name))
                    .then(|| words.next())
                    .flatten()
            })
            .unwrap_or_else(|| panic!("{name} is not in sid_engine.h"))
            .trim_matches(['(', ')'])
            .parse()
            .unwrap()
    };
    assert_eq!(
        RunOutcome::from_code(define("SID_ACTION_FAILED")),
        RunOutcome::Failed
    );
    assert_eq!(
        RunOutcome::from_code(define("SID_ACTION_DONE")),
        RunOutcome::Done
    );
    assert_eq!(
        RunOutcome::from_code(define("SID_ACTION_SHOW_POPUP")),
        RunOutcome::ShowPopup
    );
    assert_eq!(
        RunOutcome::from_code(define("SID_ACTION_TOGGLE_SIDE_PANEL")),
        RunOutcome::ToggleSidePanel
    );
    assert_eq!(RunOutcome::from_code(3), RunOutcome::Failed);
    assert_eq!(RunOutcome::from_code(i32::MIN), RunOutcome::Failed);
}

#[test]
fn every_function_sid_looks_for_is_declared_in_the_header() {
    let header = include_str!("../../../../../packaging/cef-build/engine/include/sid_engine.h");
    for name in NAMES {
        let name = name.to_str().unwrap();
        assert!(
            header.contains(&format!("{name}(")),
            "{name} is not a function of sid_engine.h"
        );
    }
    assert!(header.contains(r#""extension-actions""#));
    assert_eq!(super::super::EXTENSION_ACTIONS, "extension-actions");
}

#[test]
fn this_machine_runs_stock_cef_so_nothing_is_available_and_every_call_answers_no() {
    assert!(!available());
    assert_eq!(serial(), None);
    assert_eq!(snapshot(1), None);
    assert_eq!(run(1, ALPHA), RunOutcome::Failed);
    assert_eq!(run(1, "a\0b"), RunOutcome::Failed);
    assert!(!attach_popup(2, 1));
    detach_popup(2);
}
