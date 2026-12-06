use browser_core::NEW_TAB;
use gpui::{Context, Div, Rgba, Stateful, div, prelude::*, px, rgb};

use crate::{chrome, icons::icon, lively::Palette, toolbar::round_button, window::BrowserWindow};

use super::row;

pub(super) fn tab_search(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let typed = !browser.popup_input.read(cx).text().is_empty();
    let query = browser.popup_input.read(cx).text().to_lowercase();
    let clear = typed.then(|| {
        round_button("clear-tab-search", 26., palette, true)
            .child(icon("close", 11., palette.muted))
            .on_click(cx.listener(|view, _, window, cx| view.clear_popup_input(window, cx)))
    });
    super::body("Search Tabs", palette)
        .child(search_field(
            browser.popup_input.clone(),
            typed,
            clear,
            palette,
        ))
        .child(
            super::scroll("search-tab-results").children(browser.tabs.iter().filter_map(|tab| {
                let title = tab.label();
                if !title.to_lowercase().contains(&query)
                    && !tab.address.to_lowercase().contains(&query)
                {
                    return None;
                }
                let id = tab.id;
                Some(
                    row(
                        ("select-tab", id.value()),
                        if tab.address == NEW_TAB {
                            "home"
                        } else {
                            "globe"
                        },
                        title.to_owned(),
                        palette,
                    )
                    .on_click(cx.listener(move |view, _, window, cx| {
                        view.activate_search_result(id, window, cx)
                    })),
                )
            })),
        )
}

/// The field that narrows the tabs. It is a pill, drawn as the address field is while it is
/// edited: the accent line round it, and round that a soft ring of the accent, as even as the
/// pill is round. Inside are a magnifier that takes the accent once something is typed, the text,
/// and at the end the button that clears it.
fn search_field(
    input: impl IntoElement,
    typed: bool,
    clear: Option<Stateful<Div>>,
    palette: Palette,
) -> Div {
    let accent = chrome::accent(palette);
    let (ring, fill) = if palette.dark {
        (
            washed(palette.surface, accent, 0.3),
            washed(palette.plate, accent, 0.06),
        )
    } else {
        (
            washed(palette.surface, accent, 0.2),
            washed(palette.plate, accent, 0.04),
        )
    };
    div()
        .flex()
        .mx(px(2.))
        .my(px(3.))
        .p(px(3.))
        .rounded_full()
        .bg(ring)
        .shadow(palette.address_lift())
        .child(
            div()
                .flex_1()
                .min_w_0()
                .h(px(40.))
                .pl(px(14.))
                .pr(px(6.))
                .flex()
                .items_center()
                .gap(px(8.))
                .rounded_full()
                .border(px(1.5))
                .border_color(rgb(accent))
                .bg(fill)
                .text_size(px(14.))
                .line_height(px(17.))
                .child(icon(
                    "search",
                    15.,
                    if typed { accent } else { palette.muted },
                ))
                .child(div().flex_1().min_w_0().child(input))
                .children(clear),
        )
}

/// `tone` laid over `plane` by `strength`, as one color that covers what is under it: a shadow
/// would show through a fill that lets it.
fn washed(plane: u32, tone: u32, strength: f32) -> Rgba {
    let (plane, tone) = (rgb(plane), rgb(tone));
    Rgba {
        r: plane.r + (tone.r - plane.r) * strength,
        g: plane.g + (tone.g - plane.g) * strength,
        b: plane.b + (tone.b - plane.b) * strength,
        a: 1.,
    }
}

#[cfg(test)]
mod tests {
    use super::washed;

    #[test]
    fn a_wash_is_a_color_between_the_plane_and_the_tone_that_covers() {
        let half = washed(0xffffff, 0x000000, 0.5);
        assert!((half.r - 0.5).abs() < 1e-6 && (half.g - 0.5).abs() < 1e-6);
        assert_eq!(half.a, 1.);
        let none = washed(0x336699, 0xffffff, 0.);
        assert!((none.b - 0x99 as f32 / 255.).abs() < 1e-6);
    }
}
