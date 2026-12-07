use std::time::{Duration, Instant};

use account::sendtab::ReceivedTab;
use gpui::{AppContext as _, Context, Div, PromptLevel, Window, div, prelude::*, px, rgb};

use crate::{
    app::account::{Command, sync},
    lively::Palette,
    window::BrowserWindow,
};

impl BrowserWindow {
    pub(crate) fn account_available(&self) -> bool {
        self.account.is_some()
    }

    pub(crate) fn send_tab_devices(&self) -> Vec<account::DeviceEntry> {
        self.account.as_ref().map_or_else(Vec::new, |account| {
            account
                .view()
                .devices
                .into_iter()
                .filter(|device| !device.current && device.verified)
                .collect()
        })
    }

    pub(crate) fn explain_send_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.account.is_none() {
            return;
        }
        let t = crate::locale::t;
        let choice = window.prompt(
            PromptLevel::Info,
            t("Send to device…"),
            Some(t(
                "Sign in to the same Sid account on another device to send tabs to it.",
            )),
            &[t("Close"), t("Open account settings")],
            cx,
        );
        cx.spawn_in(window, async move |view, cx| {
            if choice.await == Ok(1) {
                let _ = view.update_in(cx, |browser, window, cx| {
                    browser.open_builtin("sid://settings/account", window, cx);
                });
            }
        })
        .detach();
    }

    pub(crate) fn send_account_tab(
        &self,
        device: String,
        address: String,
        title: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(account) = self.signed_in_account() else {
            return;
        };
        if !sync::web_url(&address) {
            return;
        }
        let send = cx.background_spawn(async move {
            account
                .send_tab(&device, &address, &sync::title(&title))
                .is_ok()
        });
        cx.spawn_in(window, async move |view, cx| {
            let sent = send.await;
            let _ = view.update_in(cx, |_, window, cx| {
                let t = crate::locale::t;
                drop(window.prompt(
                    PromptLevel::Info,
                    t(if sent {
                        "Tab sent"
                    } else {
                        "Sid couldn’t send the tab."
                    }),
                    None,
                    &[t("OK")],
                    cx,
                ));
            });
        })
        .detach();
    }

    pub(in crate::window) fn poll_received_tab(&mut self, window: &Window, cx: &mut Context<Self>) {
        if let Some(tab) = self
            .account
            .as_ref()
            .and_then(|account| account.take_tab_system_notice())
            && let Some(host) = browser_core::shield_host(&tab.url)
        {
            crate::app::notifications::show(
                &host,
                crate::locale::t("Tab received from another device"),
                &tab.title,
                None,
            );
        }
        if self
            .account_toast
            .as_ref()
            .is_some_and(|(_, deadline)| *deadline <= Instant::now())
        {
            self.account_toast = None;
            cx.notify();
        }
        if self.account_toast.is_some() || !window.is_window_active() || self.full_agent {
            return;
        }
        if let Some(tab) = self
            .account
            .as_ref()
            .and_then(|account| account.take_tab_toast())
        {
            self.account_toast = Some((tab, Instant::now() + Duration::from_secs(20)));
            cx.notify();
        }
    }

    pub(in crate::window) fn received_tab_bar(
        &self,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let (tab, _) = self.account_toast.as_ref()?;
        let host = browser_core::shield_host(&tab.url)?;
        let t = crate::locale::t;
        let button = |id: &'static str, label: &'static str| {
            div()
                .id(id)
                .px(px(8.))
                .py(px(4.))
                .rounded(px(5.))
                .cursor_pointer()
                .hover(|el| el.bg(rgb(palette.canvas)))
                .child(t(label))
        };
        Some(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .px(px(12.))
                .py(px(6.))
                .bg(rgb(palette.canvas))
                .text_color(rgb(palette.ink))
                .child(
                    div()
                        .flex_1()
                        .overflow_hidden()
                        .child(crate::locale::phrase(
                            "Tab received from another device · {}",
                            &[&host],
                        )),
                )
                .child(
                    button("account-open-received", "Open").on_click(cx.listener(
                        |browser, _, window, cx| {
                            if let Some((tab, _)) = browser.account_toast.take() {
                                browser.act_on_received_tab(&tab.id, true, window, cx);
                            }
                        },
                    )),
                )
                .child(
                    button("account-dismiss-received", "Dismiss").on_click(cx.listener(
                        |browser, _, window, cx| {
                            if let Some((tab, _)) = browser.account_toast.take() {
                                browser.act_on_received_tab(&tab.id, false, window, cx);
                            }
                        },
                    )),
                ),
        )
    }

    pub(in crate::window) fn act_on_received_tab(
        &mut self,
        id: &str,
        open: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(account) = self.account.clone() else {
            return;
        };
        let inbox = account.view().inbox;
        let Some(entry) = inbox.into_iter().find(|entry| entry.tab.id == id) else {
            return;
        };
        self.account_toast = None;
        if open && sync::web_url(&entry.tab.url) {
            self.open_url(entry.tab.url, true, window, cx);
        }
        if !entry.acted {
            account.send(Command::AcknowledgeTab(id.into()));
        }
        cx.notify();
    }

    pub(in crate::window) fn open_other_device_tabs(
        &mut self,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.profile.preferences.account.sync.contains("tabs") {
            return;
        }
        let Some(account) = self.account.as_ref() else {
            return;
        };
        let Some(device) = account
            .view()
            .other_tabs
            .into_iter()
            .find(|device| device.id == id)
        else {
            return;
        };
        let addresses: Vec<_> = device
            .windows
            .into_iter()
            .flat_map(|window| window.tabs)
            .map(|tab| tab.url)
            .filter(|address| sync::web_url(address))
            .collect();
        self.open_bookmark_tabs(addresses, None, window, cx);
    }

    pub(crate) fn received_tab_count(&self) -> usize {
        self.account
            .as_ref()
            .map_or(0, |account| account.inbox_unread())
    }
}

pub(in crate::window) type TabNotice = (ReceivedTab, Instant);
