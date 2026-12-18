//! A server's sign-in, as the window runs it (docs/connected-apps.md §7.1). A server added by its
//! address with no key is asked whether it wants a sign-in; when it does, Sid registers with it and
//! opens its sign-in page in a tab in front, the code is waited for at Sid's listener on this
//! computer, and the server is kept with its sign-in and its tools. Closing the tab gives the
//! sign-in up.

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use browser_core::TabId;
use gpui::{AppContext as _, Context, Window};

use crate::{
    private_data::{Change, Record, Store},
    services::{Action, Output, mcp::Server, mcp::oauth},
    window::BrowserWindow,
};

/// A server's sign-in under way in this window.
pub(in crate::window) struct McpSignIn {
    cancelled: Arc<AtomicBool>,
    tab: Option<TabId>,
}

impl Drop for McpSignIn {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
}

impl BrowserWindow {
    /// Adds a server: at once when it has a key or is a program, else after its sign-in when it
    /// wants one.
    pub(super) fn add_mcp_server(
        &mut self,
        store: Store,
        server: Server,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(endpoint) = server
            .has_no_token()
            .then(|| server.endpoint().map(str::to_owned))
            .flatten()
        else {
            self.service_job(store, Action::SaveMcp(server), window, cx);
            return;
        };
        if self.mcp_sign_in.is_some() {
            self.internal_pages
                .status("Finish the sign-in that is open first.", true);
            self.refresh_settings_page();
            return;
        }
        let cancelled = Arc::new(AtomicBool::new(false));
        self.mcp_sign_in = Some(McpSignIn {
            cancelled: cancelled.clone(),
            tab: None,
        });
        self.internal_pages
            .status("Asking the server how to sign in…", false);
        self.refresh_settings_page();
        cx.spawn_in(window, async move |view, cx| {
            let begun = cx
                .background_spawn(async move {
                    match oauth::probe(&endpoint)? {
                        Some(found) => found.begin(None).map(Some),
                        None => Ok(None),
                    }
                })
                .await;
            let sign_in = match begun {
                Ok(Some(sign_in)) => sign_in,
                Ok(None) => {
                    // It answers with no token: it is kept as it was added.
                    let _ = view.update_in(cx, |browser, window, cx| {
                        browser.mcp_sign_in = None;
                        browser.service_job(store, Action::SaveMcp(server), window, cx);
                    });
                    return;
                }
                Err(error) => {
                    let _ = view.update_in(cx, |browser, window, cx| {
                        browser.mcp_sign_in = None;
                        browser.show_service_result(Err(error), window, cx);
                    });
                    return;
                }
            };
            let url = sign_in.url.clone();
            let opened = view.update_in(cx, |browser, window, cx| {
                browser.open_mcp_sign_in(&cancelled, url, window, cx)
            });
            if !matches!(opened, Ok(true)) {
                return;
            }
            let work = cancelled.clone();
            let mut server = server;
            let result = cx
                .background_spawn(async move {
                    let (grant, access) = sign_in.finish(&work)?;
                    server.sign_in(grant, &access);
                    server.refresh()?;
                    store
                        .update(Change::Save {
                            id: None,
                            record: Record::Mcp(server),
                        })
                        .map(Output::Rows)
                })
                .await;
            let _ = view.update_in(cx, |browser, window, cx| {
                let Some(current) = browser
                    .mcp_sign_in
                    .take_if(|current| Arc::ptr_eq(&current.cancelled, &cancelled))
                else {
                    return;
                };
                if let Some(tab) = current.tab
                    && browser.tabs.iter().any(|open| open.id == tab)
                {
                    browser.close(tab, window, cx);
                }
                browser.show_service_result(result, window, cx);
            });
        })
        .detach();
    }

    /// Opens the server's sign-in page in a new tab in front, if the sign-in is still this
    /// window's.
    fn open_mcp_sign_in(
        &mut self,
        cancelled: &Arc<AtomicBool>,
        url: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let ours = self
            .mcp_sign_in
            .as_ref()
            .is_some_and(|current| Arc::ptr_eq(&current.cancelled, cancelled));
        if !ours {
            return false;
        }
        self.dismiss_popup();
        let tab = self.tabs.open(url);
        if let Some(current) = self.mcp_sign_in.as_mut() {
            current.tab = Some(tab);
        }
        self.selection_changed(window, cx);
        self.focus_page(window);
        cx.notify();
        true
    }

    /// Each poll: closing the tab of a server's sign-in gives it up.
    pub(in crate::window) fn watch_mcp_sign_in_tab(&mut self) {
        let closed = self
            .mcp_sign_in
            .as_ref()
            .and_then(|current| current.tab)
            .is_some_and(|tab| !self.tabs.iter().any(|open| open.id == tab));
        if closed {
            self.mcp_sign_in = None;
            self.internal_pages.status("Sign-in canceled.", false);
            self.refresh_settings_page();
        }
    }
}
