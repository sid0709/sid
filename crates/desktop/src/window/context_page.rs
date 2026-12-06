mod qr;

use std::{sync::mpsc::TryRecvError, time::Duration};

use browser_core::TabId;
use gpui::{Context, Focusable as _, Timer, Window};

use super::BrowserWindow;

/// Mozilla's Readability, reassembled from its fragments in source order.
pub(super) const READABILITY: &str = concat!(
    include_str!("context_page/readability/core.js"),
    include_str!("context_page/readability/document.js"),
    include_str!("context_page/readability/article.js"),
    include_str!("context_page/readability/metadata.js"),
    include_str!("context_page/readability/elements.js"),
    include_str!("context_page/readability/parse.js"),
);

impl BrowserWindow {
    pub(crate) fn ask_about_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.uses_ai() {
            return;
        }
        self.dismiss_popup();
        if !self.sidebar.open {
            self.toggle_agent(window, cx);
        }
        self.engine.focus(false);
        window.focus(&self.sidebar.input.read(cx).focus_handle(cx));
        cx.notify();
    }

    pub(crate) fn save_page_context(
        &mut self,
        id: TabId,
        address: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_popup(window, cx);
        self.engine.download_with_prompt(id, &address);
    }

    pub(crate) fn reading_mode(&mut self, id: TabId, window: &mut Window, cx: &mut Context<Self>) {
        self.close_popup(window, cx);
        let dark = !self.is_light();
        let readability = READABILITY;
        let reader = include_str!("context_page/sid-reader.js");
        self.engine.run_page_script(id, &format!(
            "(() => {{\n{readability}\n{reader}\nconst state = openReader({{dark:{dark},fontSize:18}});\nif (state === 'not-found' || state === 'failed') alert('Reading mode could not find an article on this page.');\n}})()"
        ));
    }

    /// Reads the page, or what is selected in it, aloud with the page's own speech synthesis; a
    /// second ask while it reads stops it.
    pub(crate) fn read_aloud(&mut self, id: TabId, window: &mut Window, cx: &mut Context<Self>) {
        self.close_popup(window, cx);
        // Its bar and alerts in the language of Sid's screens.
        let script = crate::locale::script(include_str!("context_page/read_aloud.js"));
        self.engine
            .run_page_script(id, &format!("(() => {{\n{READABILITY}\n{script}\n}})()"));
    }

    #[cfg(target_os = "macos")]
    pub(crate) fn show_qr(&mut self, address: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(png) = qr::encode(address) else {
            self.context_error(
                "Could not create QR code",
                "The address may be too long.",
                window,
                cx,
            );
            return;
        };
        let url = self.internal_pages.show_page_qr(address, &png);
        self.open_url(url, true, window, cx);
    }

    pub(crate) fn show_page_source(
        &mut self,
        id: TabId,
        address: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_popup(window, cx);
        let Some(source) = self.engine.page_source(id) else {
            return;
        };
        cx.spawn_in(window, async move |view, cx| {
            let deadline = std::time::Instant::now() + Duration::from_secs(5);
            let result = loop {
                match source.try_recv() {
                    Ok(data) => break Some(data),
                    Err(TryRecvError::Empty) if std::time::Instant::now() < deadline => {
                        Timer::after(Duration::from_millis(20)).await;
                    }
                    _ => break None,
                }
            };
            let _ = view.update_in(cx, |view, window, cx| {
                if let Some(source) = result {
                    let url = view.internal_pages.show_page_source(&address, &source);
                    view.open_url(url, true, window, cx);
                } else {
                    view.context_error(
                        "Could not read page source",
                        "The page did not return its source.",
                        window,
                        cx,
                    );
                }
            });
        })
        .detach();
    }
}
