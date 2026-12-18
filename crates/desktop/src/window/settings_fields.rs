//! The fields and sheets of Settings drawn in GPUI. A field of a form shows what it holds until it
//! is pressed, which makes it a field to type in (an `AddressBar` of its own). A form is sent as
//! the page's form is: with what was typed in its fields, what its other fields held, and the
//! fields it sends as they are. A sheet is a form, or a question, over the section.

use std::collections::HashMap;

use gpui::{App, AppContext as _, Context, Entity, Focusable as _, SharedString, Window};

use super::BrowserWindow;
use crate::address_bar::AddressBar;

/// A form of Settings: its id, the key it is sent as, the fields it sends as they are, and its
/// fields to type in, each with what it holds.
#[derive(Clone)]
pub(crate) struct SettingsForm {
    pub id: SharedString,
    pub key: &'static str,
    pub fixed: Vec<(&'static str, SharedString)>,
    pub fields: Vec<(&'static str, SharedString)>,
}

/// The fields of a form pressed to type in, by their names.
type Typed = Vec<(&'static str, Entity<AddressBar>)>;

/// The forms with a field pressed to type in, and those fields.
#[derive(Default)]
pub(crate) struct SettingsFields {
    forms: HashMap<SharedString, (SettingsForm, Typed)>,
    /// What was picked in a form without typing: a box ticked, a choice made, by form and name.
    picks: HashMap<(SharedString, &'static str), SharedString>,
}

/// A field of the form sent as `form` that holds lines, such as a task's prompt or a routine pasted
/// as text: it grows to this many lines, and Shift-Return starts a new one.
pub(crate) fn lines_of(form: &str, name: &str) -> Option<usize> {
    match (form, name) {
        ("schedule-save", "prompt") | ("routine-import", "text") | ("vault-note", "text") => {
            Some(6)
        }
        ("memory-edit" | "memory-add", "text") => Some(4),
        ("lasso-save-shortcut", "value")
        | ("annotation-edit", "note")
        | ("service-mcp-call", "arguments")
        | ("collection-item-edit", "note") => Some(4),
        ("schedule-save", "sites") => Some(3),
        _ => None,
    }
}

/// A field of the form sent as `form` that holds a secret, such as an API key or a key of the Key
/// Vault: what is typed in it is not shown.
pub(crate) fn is_secret(form: &str, name: &str) -> bool {
    matches!(
        name,
        "key" | "password" | "passphrase" | "new-password" | "recovery"
    ) || name.ends_with("-key")
        || (form == "key-add" && matches!(name, "value" | "number" | "expiry" | "cvc"))
        || (form == "private-save" && matches!(name, "number" | "totp"))
        || form == "agent/key-keep"
        || (form == "service-mcp-add" && name == "token")
}

impl SettingsFields {
    /// What was picked for `name` in the form `id`, if anything was.
    pub(crate) fn pick(&self, id: &str, name: &'static str) -> Option<&SharedString> {
        self.picks.get(&(SharedString::from(id.to_owned()), name))
    }

    /// The field `name` of the form `id`, when it was pressed to type in.
    pub(crate) fn field(&self, id: &str, name: &str) -> Option<&Entity<AddressBar>> {
        let (_, fields) = self.forms.get(id)?;
        fields
            .iter()
            .find(|(field, _)| *field == name)
            .map(|(_, entity)| entity)
    }

    /// The form whose field has the keyboard.
    fn focused(&self, window: &Window, cx: &App) -> Option<SettingsForm> {
        self.forms.values().find_map(|(form, fields)| {
            fields
                .iter()
                .any(|(_, field)| field.read(cx).focus_handle(cx).is_focused(window))
                .then(|| form.clone())
        })
    }

    /// What the form sends: its fixed fields, then each field as typed or as it held.
    pub(crate) fn values(&self, form: &SettingsForm, cx: &App) -> Vec<(&'static str, String)> {
        let mut values: Vec<(&'static str, String)> = form
            .fixed
            .iter()
            .map(|(name, value)| (*name, value.to_string()))
            .collect();
        for (name, held) in &form.fields {
            let typed = self.field(&form.id, name);
            let value = typed.map_or_else(
                || held.to_string(),
                |field| field.read(cx).text().to_owned(),
            );
            values.push((*name, value));
        }
        values
    }
}

impl BrowserWindow {
    /// Makes the field `name` of `form` one to type in, holding what it held, with the keyboard.
    pub(crate) fn edit_settings_field(
        &mut self,
        form: SettingsForm,
        name: &'static str,
        placeholder: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let held = form
            .fields
            .iter()
            .find(|(field, _)| *field == name)
            .map(|(_, value)| value.clone())
            .unwrap_or_default();
        let field = match self.settings_fields.field(&form.id, name) {
            Some(field) => field.clone(),
            None => {
                let field = cx.new(|cx| {
                    let mut field = AddressBar::with_placeholder(cx, held, placeholder);
                    field.set_masked(is_secret(form.key, name), cx);
                    match lines_of(form.key, name) {
                        Some(most) => field.multiline(most),
                        None => field,
                    }
                });
                // What is typed shows at once where a section reads it, as a filter does.
                cx.observe(&field, |_, _, cx| cx.notify()).detach();
                let (_, fields) = self
                    .settings_fields
                    .forms
                    .entry(form.id.clone())
                    .or_insert_with(|| (form, Vec::new()));
                fields.push((name, field.clone()));
                field
            }
        };
        window.focus(&field.read(cx).focus_handle(cx));
        cx.notify();
    }

    /// Sends `form` as the page's form is sent. When it is taken, its fields show what they hold
    /// again, and the sheet it was in closes; when it is not, what was typed stays to be put right.
    pub(crate) fn send_settings_form(
        &mut self,
        form: &SettingsForm,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let values = self.settings_fields.values(form, cx);
        let mut fields: Vec<(&str, &str)> = values
            .iter()
            .map(|(name, value)| (*name, value.as_str()))
            .collect();
        // The agent's forms go where its page posts them, and a key goes with a request of its own.
        let request = format!(
            "{:x}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |since| since.as_nanos())
        );
        let taken = match form.key.strip_prefix("agent/") {
            Some(name) => {
                if name == "key-keep" {
                    fields.push(("request", &request));
                }
                self.change_agent(name, &fields, window, cx)
            }
            None => self.change_setting_form(form.key, &fields, window, cx),
        };
        if taken {
            self.settings_fields.forms.remove(&form.id);
            self.settings_sheet = None;
            window.focus(&self.page_focus);
        }
        cx.notify();
    }

    /// Return in a field of Settings: its form is sent. Whether one had the keyboard.
    pub(super) fn submit_settings_field(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(form) = self.settings_fields.focused(window, cx) else {
            return false;
        };
        self.send_settings_form(&form, window, cx);
        true
    }

    /// Escape in a field of Settings: what was typed in its form goes. Whether one had the
    /// keyboard.
    pub(super) fn cancel_settings_field(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(form) = self.settings_fields.focused(window, cx) else {
            return false;
        };
        self.settings_fields.forms.remove(&form.id);
        window.focus(&self.page_focus);
        cx.notify();
        true
    }

    /// Opens the sheet `id` over the section.
    pub(crate) fn open_settings_sheet(&mut self, id: SharedString, cx: &mut Context<Self>) {
        self.settings_menu = None;
        self.settings_sheet = Some(id);
        cx.notify();
    }

    /// Closes the sheet, and what was typed in its form goes.
    pub(crate) fn close_settings_sheet(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(sheet) = self.settings_sheet.take() {
            self.settings_fields.forms.remove(&sheet);
        }
        window.focus(&self.page_focus);
        cx.notify();
    }

    /// Picks `value` for `name` in the form `id`, as a box ticked or a choice made in it.
    pub(crate) fn pick_settings_value(
        &mut self,
        id: SharedString,
        name: &'static str,
        value: SharedString,
        cx: &mut Context<Self>,
    ) {
        self.settings_menu = None;
        self.settings_fields.picks.insert((id, name), value);
        cx.notify();
    }

    /// Forgets what was picked in the form `id`, once it is sent.
    pub(crate) fn forget_settings_picks(&mut self, id: &str) {
        self.settings_fields
            .picks
            .retain(|(form, _), _| form.as_ref() != id);
    }

    /// What was typed and opened in a section goes when another is shown.
    pub(super) fn forget_settings_fields(&mut self) {
        self.settings_fields.picks.clear();
        self.settings_fields.forms.clear();
        self.settings_sheet = None;
        self.settings_menu = None;
        self.settings_recorder = None;
    }
}

#[cfg(test)]
mod tests {
    use gpui::{AppContext as _, TestAppContext};

    use super::*;

    #[test]
    fn a_form_sends_its_fixed_fields_what_was_typed_and_what_the_others_held() {
        let app = TestAppContext::single();
        app.update(|cx| {
            let form = SettingsForm {
                id: "network-custom".into(),
                key: "network-custom",
                fixed: vec![("original", "a.example".into())],
                fields: vec![("down", "1600".into()), ("up", "750".into())],
            };
            let typed = cx.new(|cx| AddressBar::with_placeholder(cx, "800", ""));
            let mut fields = SettingsFields::default();
            fields
                .forms
                .insert(form.id.clone(), (form.clone(), vec![("up", typed)]));
            assert!(fields.field("network-custom", "up").is_some());
            assert!(fields.field("network-custom", "down").is_none());
            assert_eq!(
                fields.values(&form, cx),
                [
                    ("original", "a.example".to_owned()),
                    ("down", "1600".to_owned()),
                    ("up", "800".to_owned()),
                ]
            );
        });
    }

    #[test]
    fn a_secret_is_typed_masked_and_a_plain_value_is_not() {
        use super::super::settings_fields::is_secret;

        assert!(is_secret("web-risk-enable", "web-risk-key"));
        assert!(is_secret("crash-report-configure", "key"));
        assert!(is_secret("profile-transfer", "passphrase"));
        assert!(is_secret("profile-transfer", "password"));
        // A key of the Key Vault: each of its values.
        for name in ["value", "number", "expiry", "cvc"] {
            assert!(is_secret("key-add", name), "{name}");
        }
        assert!(!is_secret("key-add", "label"));
        // Elsewhere, a value is what it shows.
        assert!(!is_secret("home-url", "value"));
        assert!(!is_secret("site-zoom", "zoom"));
    }
}
