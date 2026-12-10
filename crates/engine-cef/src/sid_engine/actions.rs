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
mod tests;
