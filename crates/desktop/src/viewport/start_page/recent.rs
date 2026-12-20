//! Pick up where you left off, as the canvas draws it under the shortcuts: a line, a heading in small
//! capitals, and the space's other tabs side by side, each its icon, its title and its site. A press
//! goes to the tab.

use browser_core::{NEW_TAB, TabId};
use gpui::{Context, Div, FontWeight, SharedString, div, prelude::*, px};

use super::Look;
use crate::{chrome::plain, icons::site_icon, locale::t, window::BrowserWindow};

/// How many tabs the strip shows at most, and how wide each must be at least.
const MOST: usize = 3;
const NARROWEST: f32 = 200.;

/// A tab to go back to.
pub(super) struct Recent {
    id: TabId,
    title: String,
    site: String,
    address: String,
}

/// The tabs of the space other than the one in front and those on the start page, in the order of
/// the tabs, as many as the strip shows.
pub(super) fn tabs(browser: &BrowserWindow) -> Vec<Recent> {
    let front = browser.tabs.active().map(|tab| tab.id);
    browser
        .tabs
        .visible()
        .filter(|tab| Some(tab.id) != front && tab.address != NEW_TAB && !tab.address.is_empty())
        .take(MOST)
        .map(|tab| Recent {
            id: tab.id,
            title: if tab.title.trim().is_empty() {
                tab.address.clone()
            } else {
                tab.title.clone()
            },
            site: site_of(&tab.address),
            address: tab.address.clone(),
        })
        .collect()
}

/// The site a tab is on, as the line under its title names it: its host without `www.`.
fn site_of(address: &str) -> String {
    url::Url::parse(address)
        .ok()
        .and_then(|url| {
            url.host_str()
                .map(|host| host.trim_start_matches("www.").to_owned())
        })
        .unwrap_or_else(|| address.to_owned())
}

pub(super) fn render(
    browser: &BrowserWindow,
    recent: &[Recent],
    look: Look,
    room: f32,
    cx: &Context<BrowserWindow>,
) -> Div {
    let width = room.min(800.);
    let shown = ((width / NARROWEST).floor() as usize).clamp(1, MOST);
    div()
        .w(px(width))
        .flex_none()
        .pt(px(16.))
        .pb(px(28.))
        .flex()
        .flex_col()
        .gap(px(8.))
        .border_t_1()
        .border_color(look.tk.hairline_card)
        .child(
            div()
                .ml(px(14.))
                .text_size(px(11.))
                .line_height(px(16.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(look.tk.ink_secondary)
                .child(SharedString::from(
                    t("Pick up where you left off").to_uppercase(),
                )),
        )
        .child(
            div().flex().children(
                recent
                    .iter()
                    .take(shown)
                    .enumerate()
                    .map(|(index, tab)| item(browser, index, tab, look, cx)),
            ),
        )
}

fn item(
    browser: &BrowserWindow,
    index: usize,
    tab: &Recent,
    look: Look,
    cx: &Context<BrowserWindow>,
) -> impl IntoElement {
    let id = tab.id;
    let hover = look.tk.hover_ghost;
    let icon = browser
        .tabs
        .iter()
        .find(|page| page.id == id)
        .and_then(|page| browser.favicon(page))
        .map_or_else(
            || site_icon(&tab.address, 16., plain(look.tk.ink_icon), look.dark),
            |image| {
                gpui::img(image)
                    .size(px(16.))
                    .rounded(px(5.))
                    .into_any_element()
            },
        );
    div()
        .id(("start-recent", index))
        .flex_1()
        .min_w_0()
        .h(px(48.))
        .px(px(14.))
        .flex()
        .items_center()
        .gap(px(10.))
        .rounded(px(10.))
        .when(index > 0, |item| {
            item.border_l_1().border_color(look.tk.hairline_card)
        })
        .hover(move |style| style.bg(hover))
        .cursor_pointer()
        .child(div().flex_none().size(px(16.)).child(icon))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .truncate()
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .font_weight(FontWeight::MEDIUM)
                        .child(SharedString::from(tab.title.clone())),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(look.tk.ink_secondary)
                        .child(SharedString::from(tab.site.clone())),
                ),
        )
        .on_click(cx.listener(move |view, _, window, cx| view.activate(id, window, cx)))
}

#[cfg(test)]
mod tests {
    use super::site_of;

    #[test]
    fn a_tab_is_named_by_its_host_without_www() {
        assert_eq!(
            site_of("https://www.prismatic.review/issue-07"),
            "prismatic.review"
        );
        assert_eq!(
            site_of("https://lumen.notes/refractive-index"),
            "lumen.notes"
        );
        assert_eq!(site_of("not an address"), "not an address");
    }
}
