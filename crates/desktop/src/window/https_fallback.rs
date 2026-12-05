//! The warning when HTTPS-first could not reach a site securely: a bar under the toolbar says
//! the site has no secure connection and offers to go back, or to continue to its HTTP
//! address, which lets the site through over HTTP in this window until Sid quits.

use browser_core::{NavigationCommand, TabId};
use gpui::{Context, Div, Window, div, prelude::*, px, rgb};

use super::BrowserWindow;
use crate::{lively::Palette, locale::t};

pub(crate) struct HttpsFallback {
    tab: TabId,
    /// The page's HTTP address.
    address: String,
    host: String,
}

impl BrowserWindow {
    pub(super) fn offer_http(&mut self, tab: TabId, address: String, cx: &mut Context<Self>) {
        let Some(host) = url::Url::parse(&address)
            .ok()
            .and_then(|url| url.host_str().map(str::to_owned))
        else {
            return;
        };
        self.https_fallback = Some(HttpsFallback { tab, address, host });
        cx.notify();
    }

    /// Drops the warning of a tab that closed or went to another site.
    pub(super) fn forget_https_fallback(&mut self, tab: TabId, address: Option<&str>) {
        let Some(offer) = &self.https_fallback else {
            return;
        };
        let elsewhere = address.is_some_and(|address| !same_site(address, &offer.host));
        if offer.tab == tab && (address.is_none() || elsewhere) {
            self.https_fallback = None;
        }
    }

    fn continue_over_http(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(offer) = self.https_fallback.take() else {
            return;
        };
        self.engine.allow_http(&offer.host);
        self.engine
            .command(offer.tab, NavigationCommand::Load(offer.address));
        self.focus_page(window);
        cx.notify();
    }

    fn leave_insecure_site(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(offer) = self.https_fallback.take() else {
            return;
        };
        let back = self
            .tabs
            .iter()
            .find(|tab| tab.id == offer.tab)
            .is_some_and(|tab| tab.navigation.can_go_back);
        if back {
            self.engine.command(offer.tab, NavigationCommand::Back);
        }
        self.focus_page(window);
        cx.notify();
    }

    pub(super) fn https_fallback_bar(&self, palette: Palette, cx: &Context<Self>) -> Option<Div> {
        let offer = self.https_fallback.as_ref()?;
        if self.full_agent || self.tabs.active().is_none_or(|tab| tab.id != offer.tab) {
            return None;
        }
        let back = crate::toolbar::round_button("https-back", 24., palette, false)
            .px(px(12.))
            .w_auto()
            .bg(rgb(crate::lively::ACCENT))
            .text_color(rgb(0xffffff))
            .child(t("Go Back"))
            .on_click(
                cx.listener(|browser, _, window, cx| browser.leave_insecure_site(window, cx)),
            );
        let proceed = crate::toolbar::round_button("https-continue", 24., palette, true)
            .px(px(12.))
            .w_auto()
            .child(t("Continue Without HTTPS"))
            .on_click(cx.listener(|browser, _, window, cx| browser.continue_over_http(window, cx)));
        Some(
            div()
                .mx(px(8.))
                .mb(px(4.))
                .rounded(px(8.))
                .h(px(36.))
                .px(px(12.))
                .flex()
                .gap(px(8.))
                .items_center()
                .bg(rgb(palette.plate))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(warning(&offer.host)),
                )
                .child(back)
                .child(proceed),
        )
    }
}

fn warning(host: &str) -> String {
    if crate::locale::is_korean() {
        format!(
            "{host}에 보안 연결을 할 수 없습니다. 계속하면 같은 네트워크의 다른 사람이 주고받는 내용을 보거나 바꿀 수 있습니다."
        )
    } else {
        format!(
            "{host} has no secure connection. If you continue, others on the network can see or change what you send and receive."
        )
    }
}

fn same_site(address: &str, host: &str) -> bool {
    url::Url::parse(address)
        .ok()
        .and_then(|url| url.host_str().map(|own| own.eq_ignore_ascii_case(host)))
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::same_site;

    #[test]
    fn the_warning_stays_while_the_tab_is_on_the_site() {
        assert!(same_site("https://example.com/a", "example.com"));
        assert!(same_site("http://EXAMPLE.com/", "example.com"));
        assert!(!same_site("https://other.example/", "example.com"));
        assert!(!same_site("sid://newtab", "example.com"));
    }
}
