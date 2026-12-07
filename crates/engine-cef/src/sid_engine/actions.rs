//! Extension actions: what Sid's own build of CEF tells the toolbar about each extension's button.
//!
//! Stock CEF has no way to read an extension button's badge text and colours, its title or the icon
//! an extension set for one tab, and no way to press the button as Chrome does (grant `activeTab`,
//! fire `chrome.action.onClicked`). Sid's engine patches add that as a few C functions
//! (`packaging/cef-build/engine/include/sid_engine.h`, `docs/engine-patches.md`); this module finds
//! them at run time, copies what they return, and reads it. Where the engine is stock CEF nothing
//! here finds a function, [`available`] is false and the toolbar keeps drawing the button from the
//! extension's manifest, as before.
//!
//! Every call goes to CEF's UI thread, which is the thread Sid pumps CEF on (the main thread on a
//! Mac): the engine does nothing on another thread and answers with its failure value.

use std::{
    ffi::{CStr, CString, c_char, c_int, c_void},
    sync::OnceLock,
};

use base64::Engine as _;
use serde_json::Value;

use super::{EXTENSION_ACTIONS, supports, symbol};

/// The longest snapshot taken: a profile with a hundred extensions is a few tens of kilobytes,
/// and a picture an extension set for one tab is a few kilobytes of base64.
const MAX_SNAPSHOT_BYTES: usize = 4 * 1024 * 1024;
/// The largest picture taken from a snapshot, after decoding. A button is drawn at 18 points.
const MAX_ICON_BYTES: usize = 512 * 1024;

/// What the engine says about one extension's button for one page.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExtensionAction {
    /// The extension's id.
    pub id: String,
    pub name: String,
    pub kind: ActionKind,
    /// The hint under the pointer, per tab; the extension's name when it set none.
    pub title: String,
    /// The text on the button's badge, per tab; empty when there is none. It is the extension's
    /// own text: [`badge_text`] is what fits on the badge.
    pub badge: String,
    /// The badge's colours as ARGB (alpha in the top byte). Transparent means "not set".
    pub badge_background: u32,
    pub badge_text_color: u32,
    /// False when the extension disabled the button for this page: it is drawn greyed out.
    pub visible: bool,
    /// The popup page for this page (relative to the extension's folder, or a full address), if
    /// the button opens one.
    pub popup: Option<String>,
    /// A picture the extension set for this page with `action.setIcon`, as PNG.
    pub icon_png: Option<Vec<u8>>,
}

/// The kind of button, from the manifest key that made it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ActionKind {
    /// Manifest V3's `action`.
    #[default]
    Action,
    BrowserAction,
    PageAction,
}

/// The buttons of every enabled extension that has one, for one page.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ActionSnapshot {
    pub actions: Vec<ExtensionAction>,
}

impl ActionSnapshot {
    /// The button of extension `id`, if it has one.
    pub fn get(&self, id: &str) -> Option<&ExtensionAction> {
        self.actions.iter().find(|action| action.id == id)
    }
}

/// What pressing an extension's button came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunOutcome {
    /// There is no such page or extension, the call was not on the UI thread, the page has no
    /// action runner, or this engine is stock CEF.
    Failed,
    /// Nothing is left for Sid to show: `chrome.action.onClicked` fired, or the click did nothing.
    Done,
    /// Sid shows the extension's popup page.
    ShowPopup,
    /// The extension asked for its side panel, which Sid does not have yet.
    ToggleSidePanel,
}

impl RunOutcome {
    /// The engine's number (`SID_ACTION_*` in `sid_engine.h`); one Sid does not know is a failure.
    pub fn from_code(code: i32) -> Self {
        match code {
            0 => Self::Done,
            1 => Self::ShowPopup,
            2 => Self::ToggleSidePanel,
            _ => Self::Failed,
        }
    }
}

/// Reads the text `sid_engine_extension_actions` returns. None when it is not a JSON object.
/// Like the engine's other readers it is no stricter than the writer: an entry without a valid
/// extension id is left out, a missing field is empty or false (`visible` is true), and fields it
/// does not know are ignored.
pub fn parse_snapshot(text: &str) -> Option<ActionSnapshot> {
    if text.len() > MAX_SNAPSHOT_BYTES {
        return None;
    }
    let Value::Object(fields) = serde_json::from_str(text).ok()? else {
        return None;
    };
    let actions = fields
        .get("actions")
        .and_then(Value::as_array)
        .map(|entries| entries.iter().filter_map(parse_action).collect())
        .unwrap_or_default();
    Some(ActionSnapshot { actions })
}

fn parse_action(entry: &Value) -> Option<ExtensionAction> {
    let fields = entry.as_object()?;
    let text = |name: &str| {
        fields
            .get(name)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    let id = text("id");
    if !crate::extensions::is_extension_id(&id) {
        return None;
    }
    let kind = match fields.get("type").and_then(Value::as_str) {
        Some("browser_action") => ActionKind::BrowserAction,
        Some("page_action") => ActionKind::PageAction,
        _ => ActionKind::Action,
    };
    let popup = Some(text("popup")).filter(|popup| !popup.is_empty());
    let icon_png = fields
        .get("icon_png")
        .and_then(Value::as_str)
        .and_then(|encoded| {
            // The writer's own base64 has padding; one without is read too.
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(encoded)
                .or_else(|_| base64::engine::general_purpose::STANDARD_NO_PAD.decode(encoded))
                .ok()?;
            (!bytes.is_empty() && bytes.len() <= MAX_ICON_BYTES).then_some(bytes)
        });
    Some(ExtensionAction {
        id,
        name: text("name"),
        kind,
        title: text("title"),
        badge: text("badge"),
        badge_background: argb(fields.get("badge_bg")),
        badge_text_color: argb(fields.get("badge_fg")),
        visible: fields
            .get("visible")
            .and_then(Value::as_bool)
            .unwrap_or(true),
        popup,
        icon_png,
    })
}

/// A colour the engine wrote as an integer: Skia's `SkColor` is 32 bits, which a JSON writer may
/// print unsigned (`4283782485`) or as a signed `int` (`-11184811`). Both mean the same bits. A
/// missing or odd value is transparent, which is "not set".
fn argb(value: Option<&Value>) -> u32 {
    let Some(value) = value else { return 0 };
    if let Some(unsigned) = value.as_u64() {
        // Only the low 32 bits are a colour.
        return u32::try_from(unsigned).unwrap_or(0);
    }
    value
        .as_i64()
        .and_then(|signed| i32::try_from(signed).ok())
        .map_or(0, |signed| signed as u32)
}

/// The functions of `sid_engine.h` that this module calls, by the names they are exported under.
const NAMES: [&CStr; 6] = [
    c"sid_engine_extension_actions",
    c"sid_engine_extension_action_serial",
    c"sid_engine_extension_action_run",
    c"sid_engine_extension_popup_attach",
    c"sid_engine_extension_popup_detach",
    c"sid_engine_free_string",
];

/// The engine's functions, found once.
struct Api {
    actions: unsafe extern "C" fn(c_int) -> *mut c_char,
    serial: unsafe extern "C" fn() -> c_int,
    run: unsafe extern "C" fn(c_int, *const c_char) -> c_int,
    attach: unsafe extern "C" fn(c_int, c_int) -> c_int,
    detach: unsafe extern "C" fn(c_int),
    free: unsafe extern "C" fn(*mut c_char),
}

/// Turns the address `dlsym` found into a function pointer of type `F`.
///
/// # Safety
/// `F` must be the `extern "C"` function pointer type of the function at `address`.
unsafe fn function<F: Copy>(address: *mut c_void) -> F {
    assert_eq!(
        std::mem::size_of::<F>(),
        std::mem::size_of::<*mut c_void>(),
        "a function pointer is not the size of a data pointer here"
    );
    // SAFETY: the sizes are equal (asserted), and the caller says what the address is.
    unsafe { std::mem::transmute_copy::<*mut c_void, F>(&address) }
}

fn load() -> Option<Api> {
    let [actions, serial, run, attach, detach, free] = NAMES.map(symbol);
    // SAFETY: every name is that of an `extern "C"` function of `sid_engine.h`, declared there with
    // exactly these types; the engine reports `extension-actions` only if it carries them all.
    unsafe {
        Some(Api {
            actions: function(actions?),
            serial: function(serial?),
            run: function(run?),
            attach: function(attach?),
            detach: function(detach?),
            free: function(free?),
        })
    }
}

/// The engine's functions when this engine is Sid's, says it has extension actions and has the
/// functions; None on stock CEF (and before CEF is loaded; that is asked again).
fn api() -> Option<&'static Api> {
    static API: OnceLock<Option<Api>> = OnceLock::new();
    if !supports(EXTENSION_ACTIONS) {
        return None;
    }
    API.get_or_init(load).as_ref()
}

/// Whether this process's engine reports and runs extension actions: Sid's own build of CEF.
pub fn available() -> bool {
    api().is_some()
}

/// A number that goes up whenever any extension changes its button (badge, title, icon, visibility
/// or popup). None on stock CEF.
pub fn serial() -> Option<i32> {
    let api = api()?;
    // SAFETY: the function takes no argument; the UI thread rule is the caller's.
    Some(unsafe { (api.serial)() })
}

/// Every extension's button as it is for the page of browser `browser_id` (`CefBrowser::GetIdentifier`).
/// None on stock CEF, for a page with no action runner (not of Chrome style, or gone), and for a
/// text that cannot be read.
pub fn snapshot(browser_id: i32) -> Option<ActionSnapshot> {
    let api = api()?;
    // SAFETY: the function takes a browser id and returns a text the engine allocated, or null.
    let raw = unsafe { (api.actions)(browser_id) };
    if raw.is_null() {
        return None;
    }
    // SAFETY: not null, and a NUL-terminated string until it is freed below.
    let text = unsafe { CStr::from_ptr(raw) }.to_str().map(str::to_owned);
    // SAFETY: the text is the engine's own, freed once, with its own function.
    unsafe { (api.free)(raw) };
    parse_snapshot(&text.ok()?)
}

/// Presses extension `extension_id`'s button for the page of browser `browser_id`: Chromium grants
/// `activeTab`, runs what waited for permission and fires `chrome.action.onClicked` when the
/// extension has no popup.
pub fn run(browser_id: i32, extension_id: &str) -> RunOutcome {
    let Some(api) = api() else {
        return RunOutcome::Failed;
    };
    let Ok(id) = CString::new(extension_id) else {
        return RunOutcome::Failed;
    };
    // SAFETY: `id` is a NUL-terminated string that outlives the call.
    RunOutcome::from_code(unsafe { (api.run)(browser_id, id.as_ptr()) })
}

/// Tells the engine that the page of browser `popup_browser` is an extension's popup for the page
/// of browser `owner_browser`, so that its "current window" is the owner's. False when the engine
/// would not (stock CEF, or a page that is gone).
pub fn attach_popup(popup_browser: i32, owner_browser: i32) -> bool {
    let Some(api) = api() else {
        return false;
    };
    // SAFETY: plain numbers.
    unsafe { (api.attach)(popup_browser, owner_browser) == 1 }
}

/// Ends [`attach_popup`]; it also ends by itself when the popup's page goes away.
pub fn detach_popup(popup_browser: i32) {
    if let Some(api) = api() {
        // SAFETY: a plain number.
        unsafe { (api.detach)(popup_browser) };
    }
}

#[cfg(test)]
mod tests {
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
        let header = include_str!("../../../../packaging/cef-build/engine/include/sid_engine.h");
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
        let header = include_str!("../../../../packaging/cef-build/engine/include/sid_engine.h");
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
}
