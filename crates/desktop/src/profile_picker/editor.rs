//! The editor of a profile, new or not: its name and color, whether the blocker works in
//! it, and its proxy. A sheet over the cards.

mod proxy;
mod sheet;

use browser_core::{ProfileIdentity, ProxyKind, ProxySettings};
use gpui::{AppContext as _, Context, Entity, Focusable as _, Window};

use crate::{
    address_bar::AddressBar,
    app::{self, proxy::ProxyExit},
};

use super::{PickerMode, ProfilePicker, error_message};

/// The editor's fields beside the name, and what they say.
pub(super) struct Editor {
    host: Entity<AddressBar>,
    port: Entity<AddressBar>,
    user: Entity<AddressBar>,
    password: Entity<AddressBar>,
    paste: Entity<AddressBar>,
    blocks_ads: bool,
    uses_proxy: bool,
    kind: ProxyKind,
    checking: bool,
    answer: Option<Result<ProxyExit, String>>,
    /// Which showing of the editor a check was asked in.
    showing: u64,
}

impl Editor {
    pub(super) fn new(window: &mut Window, cx: &mut Context<ProfilePicker>) -> Self {
        let mut input = |placeholder: &'static str, secure: bool| {
            let field = cx.new(|cx| {
                let mut field = AddressBar::with_placeholder(cx, "", placeholder);
                field.set_masked(secure, cx);
                field
            });
            // What is typed decides what can be pressed.
            cx.observe(&field, |_, _, cx| cx.notify()).detach();
            field
        };
        let editor = Self {
            host: input("proxy.example.net", false),
            port: input("1080", false),
            user: input("", false),
            password: input("", true),
            paste: input("proxy.example.net:1080:user:password", false),
            blocks_ads: true,
            uses_proxy: false,
            kind: ProxyKind::default(),
            checking: false,
            answer: None,
            showing: 0,
        };
        cx.observe_in(&editor.paste, window, |picker, _, _, cx| {
            picker.take_pasted(cx);
        })
        .detach();
        editor
    }
}

impl ProfilePicker {
    /// Fills the editor for a profile, or for a new one.
    pub(super) fn fill_editor(&mut self, existing: Option<u64>, cx: &mut Context<Self>) {
        let profile = existing.and_then(|id| app::directory(cx).get(id));
        let blocks_ads = profile.is_none_or(ProfileIdentity::blocks);
        let proxy = profile.and_then(|profile| profile.proxy.clone());
        let password = existing
            .filter(|_| proxy.is_some())
            .map(|id| app::proxy::password(id, cx))
            .unwrap_or_default();
        let editor = &mut self.editor;
        editor.showing += 1;
        editor.blocks_ads = blocks_ads;
        editor.uses_proxy = proxy.is_some();
        editor.checking = false;
        editor.answer = None;
        let proxy = proxy.unwrap_or_default();
        editor.kind = proxy.kind;
        let port = if proxy.port > 0 {
            proxy.port.to_string()
        } else {
            String::new()
        };
        for (field, text) in [
            (&editor.host, proxy.host),
            (&editor.port, port),
            (&editor.user, proxy.username),
            (&editor.password, password),
            (&editor.paste, String::new()),
        ] {
            field.update(cx, |field, cx| field.set_text(text, cx));
        }
    }

    /// The proxy as the fields have it.
    fn typed_proxy(&self, cx: &gpui::App) -> ProxySettings {
        let editor = &self.editor;
        ProxySettings {
            kind: editor.kind,
            host: editor.host.read(cx).text().to_owned(),
            port: editor.port.read(cx).text().trim().parse().unwrap_or(0),
            username: editor.user.read(cx).text().to_owned(),
        }
    }

    fn can_save(&self, cx: &gpui::App) -> bool {
        !self.input.read(cx).text().trim().is_empty()
            && (!self.editor.uses_proxy || self.typed_proxy(cx).is_complete())
    }

    /// Return: in the paste field it reads what is there, elsewhere it saves.
    pub(super) fn submit_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self
            .editor
            .paste
            .read(cx)
            .focus_handle(cx)
            .is_focused(window)
        {
            self.take_pasted(cx);
        } else {
            self.save_editor(window, cx);
        }
    }

    /// Tab: the next field's turn.
    pub(super) fn next_field(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let editor = &self.editor;
        let mut fields = vec![&self.input];
        if editor.uses_proxy {
            fields.extend([
                &editor.host,
                &editor.port,
                &editor.user,
                &editor.password,
                &editor.paste,
            ]);
        }
        let current = fields
            .iter()
            .position(|field| field.read(cx).focus_handle(cx).is_focused(window));
        let next = fields[current.map_or(0, |index| (index + 1) % fields.len())].clone();
        next.update(cx, |field, cx| {
            window.focus(&field.focus_handle(cx));
            field.select_entire_address(window, cx);
        });
    }

    fn save_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_save(cx) {
            return;
        }
        let existing = match self.mode {
            PickerMode::Rename(id) => Some(id),
            PickerMode::Add => None,
            _ => return,
        };
        let name = self.input.read(cx).text().trim().to_owned();
        let color = self.color;
        let blocks_ads = self.editor.blocks_ads;
        let proxy = self.editor.uses_proxy.then(|| self.typed_proxy(cx));
        let password = if proxy.is_some() {
            self.editor.password.read(cx).text().to_owned()
        } else {
            String::new()
        };
        let kept = app::update_profiles(cx, |profiles| {
            let id = match existing {
                Some(id) => {
                    profiles.rename(id, &name)?;
                    id
                }
                None => profiles.add(&name)?,
            };
            profiles.set_color(id, color)?;
            Ok(id)
        });
        let id = match kept {
            Ok(id) => id,
            Err(error) => return self.show_error(error, cx),
        };
        let set = app::shields::set_profile_blocks(id, blocks_ads, cx)
            .and_then(|()| app::proxy::set(id, proxy, &password, cx));
        if let Err(error) = set {
            // The profile is there now: pressing again completes it, and makes no second one.
            self.mode = PickerMode::Rename(id);
            return self.show_error(error, cx);
        }
        self.show(PickerMode::List, window, cx);
        if existing.is_none() {
            match app::open_new_profile(id, cx) {
                Ok(()) => window.remove_window(),
                Err(error) => self.show_error(error, cx),
            }
        }
    }

    /// Fills the fields from what was pasted, once it reads as a proxy.
    fn take_pasted(&mut self, cx: &mut Context<Self>) {
        let text = self.editor.paste.read(cx).text().to_owned();
        let Some((proxy, password)) = ProxySettings::parse(&text, self.editor.kind) else {
            return;
        };
        self.editor.kind = proxy.kind;
        self.editor.answer = None;
        for (field, text) in [
            (&self.editor.host, proxy.host),
            (&self.editor.port, proxy.port.to_string()),
            (&self.editor.user, proxy.username),
            (&self.editor.password, password),
            (&self.editor.paste, String::new()),
        ] {
            field.update(cx, |field, cx| field.set_text(text, cx));
        }
        cx.notify();
    }

    fn check_typed_proxy(&mut self, cx: &mut Context<Self>) {
        let proxy = self.typed_proxy(cx);
        let password = self.editor.password.read(cx).text().to_owned();
        let showing = self.editor.showing;
        self.editor.checking = true;
        self.editor.answer = None;
        let answer = cx.background_spawn(async move { app::proxy::try_out(&proxy, &password) });
        cx.spawn(async move |picker, cx| {
            let answer = answer.await;
            let _ = picker.update(cx, |picker, cx| {
                if picker.editor.showing == showing {
                    picker.editor.checking = false;
                    picker.editor.answer = Some(answer);
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }
}
