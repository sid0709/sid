//! A picture of a chat, large over the window (`agent_home::picture`): opened from its card, from the box of the next
//! message or from the record, in the panel and in Full Agent.

use agent_home::{
    files::{Seen, Tray},
    picture::{Asked, PictureView, Words},
};
use gpui::{
    AppContext as _, Context, Deferred, Entity, FocusHandle, Subscription, Window, deferred,
    div, prelude::*,
};
use sid_harness::work::Handed;

use super::BrowserWindow;
use crate::locale::t;

pub(super) struct Shown {
    view: Entity<PictureView>,
    /// What had the keyboard, which has it again.
    before: Option<FocusHandle>,
    _asked: Subscription,
}

impl BrowserWindow {
    /// Shows a picture large. `chat`: whose it is, for a tab it is opened in. `name`: what it is called, if not by its file.
    pub(crate) fn view_picture(
        &mut self,
        picture: Handed,
        name: Option<String>,
        chat: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_picture(window, cx);
        self.dismiss_popup();
        let path = match &picture {
            Handed::File(path) => Some(path.clone()),
            Handed::Bytes { .. } => None,
        };
        let name = name.unwrap_or_else(|| picture.name());
        let words = Words {
            larger: t("Zoom in").into(),
            smaller: t("Zoom out").into(),
            whole: t("Show all of it").into(),
            open: t("Open in New Tab").into(),
            close: t("Close").into(),
            broken: t("This picture cannot be shown").into(),
        };
        let view = cx.new(|cx| PictureView::new(picture, name, words, cx));
        let asked = cx.subscribe_in(&view, window, move |browser, _, asked, window, cx| {
            browser.close_picture(window, cx);
            if let (Asked::OpenInTab, Some(path)) = (asked, &path) {
                browser.open_file(path, chat, window, cx);
            }
        });
        let before = window.focused(cx);
        self.engine.focus(false);
        window.focus(view.read(cx).focus());
        self.picture = Some(Shown {
            view,
            before,
            _asked: asked,
        });
        cx.notify();
    }

    /// The person pressed a picture that waits to go with their next message.
    pub(super) fn see_waiting_picture(
        &mut self,
        _: &Entity<Tray>,
        seen: &Seen,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let chat = self.sidebar.serial();
        self.view_picture(
            seen.picture.clone(),
            Some(seen.name.clone()),
            chat,
            window,
            cx,
        );
    }

    fn close_picture(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(shown) = self.picture.take() else {
            return;
        };
        shown.view.update(cx, |view, _| view.let_go(window));
        self.viewport.clear_overlay();
        match shown.before {
            Some(before) => window.focus(&before),
            None => self.focus_page(window),
        }
        cx.notify();
    }

    /// The picture over all else in the window, the page included, which is cut open for it.
    pub(super) fn picture_shown(&self) -> Option<Deferred> {
        let shown = self.picture.as_ref()?;
        let layer = div()
            .absolute()
            .inset_0()
            .child(self.viewport.capture_overlay(0, &[]))
            .child(shown.view.clone());
        Some(deferred(layer).with_priority(3))
    }

    /// The same over the browser, whose top row has the system's buttons in it: the picture's bar is that row now. It keeps
    /// clear of them, and they stand on its colour.
    #[cfg(target_os = "windows")]
    pub(super) fn picture_beside_buttons(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<Deferred> {
        let shown = self.picture.as_ref()?;
        let room = super::caption::room(window);
        shown
            .view
            .update(cx, |view, _| view.keep_clear(room.hidden, room.width));
        self.picture_shown()
    }
}
