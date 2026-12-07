use browser_core::{NEW_TAB, Tab};
use gpui::{AnyElement, Context, Div, FontWeight, Rgba, Stateful, div, prelude::*, px, rgb};

use crate::{
    chrome,
    icons::{icon, site_icon},
    lively::Palette,
    toolbar::round_button,
    window::BrowserWindow,
};

/// The search of tabs: a field that narrows the list as you type, and the tabs that match it.
pub(super) fn tab_search(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let typed = browser.popup_input.read(cx).text().to_owned();
    let query = typed.to_lowercase();
    let matches: Vec<&Tab> = browser
        .tabs
        .iter()
        .filter(|tab| {
            tab.label().to_lowercase().contains(&query)
                || tab.address.to_lowercase().contains(&query)
        })
        .collect();
    let current = browser.tabs.active().map(|tab| tab.id);
    // Return goes to the first match, so with something typed it is marked as the one.
    let marked = !typed.is_empty();
    let clear = marked.then(|| {
        round_button("clear-tab-search", 26., palette, true)
            .child(icon("close", 11., palette.muted))
            .on_click(cx.listener(|view, _, window, cx| view.clear_popup_input(window, cx)))
    });
    super::body("Search Tabs", palette)
        .child(search_field(
            browser.popup_input.clone(),
            marked,
            clear,
            palette,
        ))
        .child(
            super::scroll("search-tab-results").children(matches.iter().enumerate().map(
                |(index, tab)| {
                    let id = tab.id;
                    result(
                        tab_glyph(browser, tab, palette),
                        tab,
                        marked && index == 0,
                        Some(id) == current,
                        palette,
                    )
                    .on_click(cx.listener(move |view, _, window, cx| {
                        view.activate_search_result(id, window, cx)
                    }))
                },
            )),
        )
        .when(matches.is_empty(), |panel| {
            panel.child(super::detail("No tab matches what you typed.", palette))
        })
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

/// A tab that matches the search: its icon, its title, and its site at the end. The tab the
/// window is on is in bold, and `marked` is the one that Return opens.
fn result(
    glyph: AnyElement,
    tab: &Tab,
    marked: bool,
    current: bool,
    palette: Palette,
) -> Stateful<Div> {
    let host = url::Url::parse(&tab.address).ok().and_then(|url| {
        url.host_str()
            .map(|host| host.trim_start_matches("www.").to_owned())
    });
    div()
        .id(("select-tab", tab.id.value()))
        .h(px(34.))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(10.))
        .px(px(11.))
        .rounded(px(12.))
        .text_size(px(12.5))
        .cursor_pointer()
        .hover(move |style| style.bg(rgb(palette.wash)))
        .when(marked, |row| row.bg(rgb(palette.wash)))
        .child(glyph)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .when(current, |title| title.font_weight(FontWeight::SEMIBOLD))
                .child(tab.label().to_owned()),
        )
        .when_some(host, |row, host| {
            row.child(
                div()
                    .flex_none()
                    .max_w(px(92.))
                    .truncate()
                    .text_size(px(11.5))
                    .text_color(rgb(palette.muted))
                    .child(host),
            )
        })
}

/// What stands for the tab in the list: the icon its site gave it, or the Start Page's own.
fn tab_glyph(browser: &BrowserWindow, tab: &Tab, palette: Palette) -> AnyElement {
    if tab.address == NEW_TAB {
        return icon("home", 14., palette.muted).into_any_element();
    }
    match browser.favicon(tab) {
        Some(image) => gpui::img(image)
            .size(px(14.))
            .flex_none()
            .into_any_element(),
        None => site_icon(&tab.address, 14., palette.muted, palette.dark),
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Bounds, Pixels, Render, TestAppContext, VisualTestContext};

    use super::*;

    struct Harness(Box<dyn Fn() -> AnyElement>);

    impl Render for Harness {
        fn render(&mut self, _: &mut gpui::Window, _: &mut Context<Self>) -> impl IntoElement {
            (self.0)()
        }
    }

    fn bounds(cx: &mut VisualTestContext, name: &'static str) -> Bounds<Pixels> {
        cx.debug_bounds(name)
            .unwrap_or_else(|| panic!("{name} was not drawn"))
    }

    /// Positions come back rounded to whole pixels, and the field's border is 1.5 px.
    fn near(actual: Pixels, expected: f32) -> bool {
        (f32::from(actual) - expected).abs() < 1.01
    }

    fn px32(pixels: Pixels) -> f32 {
        f32::from(pixels)
    }

    /// What lies between the field's outer edge and what is inside it: the ring, the border.
    const EDGE: f32 = 3. + 1.5;

    /// Draws the field 232 px wide, as it is in the sidebar, with stand-ins for the text and the
    /// button that clears it.
    fn draw(app: &mut TestAppContext, typed: bool) -> &mut VisualTestContext {
        let (_, cx) = app.add_window_view(move |_, _| {
            Harness(Box::new(move || {
                let palette = crate::chrome::palette(true);
                let input = div().h(px(17.)).debug_selector(|| "input".into());
                let clear = typed.then(|| {
                    round_button("clear-test", 26., palette, true).debug_selector(|| "clear".into())
                });
                div()
                    .w(px(232.))
                    .child(
                        search_field(input, typed, clear, palette)
                            .debug_selector(|| "field".into()),
                    )
                    .into_any_element()
            }))
        });
        cx
    }

    #[test]
    fn a_wash_is_a_color_between_the_plane_and_the_tone_that_covers() {
        let half = washed(0xffffff, 0x000000, 0.5);
        assert!((half.r - 0.5).abs() < 1e-6 && (half.g - 0.5).abs() < 1e-6);
        assert_eq!(half.a, 1.);
        let none = washed(0x336699, 0xffffff, 0.);
        assert!((none.b - 0x99 as f32 / 255.).abs() < 1e-6);
    }

    #[test]
    fn the_text_has_all_the_room_the_magnifier_and_the_clear_button_leave() {
        let mut app = TestAppContext::single();
        let cx = draw(&mut app, false);
        let field = bounds(cx, "field");
        // The pill is 40 px tall inside a 3 px ring, and the width of the panel less its margin.
        assert!(near(field.size.height, 40. + 2. * 3.), "{field:?}");
        assert!(near(field.size.width, 232. - 2. * 2.), "{field:?}");
        let input = bounds(cx, "input");
        // The ring and the border, 14 px before the magnifier, the 15 px magnifier, and the gap.
        assert!(
            near(input.left(), px32(field.left()) + EDGE + 14. + 15. + 8.),
            "{input:?} in {field:?}"
        );
        // With nothing typed there is no button, and the text runs to the padding at the end.
        assert!(
            near(input.right(), px32(field.right()) - EDGE - 6.),
            "{input:?} in {field:?}"
        );
    }

    #[test]
    fn what_is_typed_can_be_cleared_from_the_end_of_the_field() {
        let mut app = TestAppContext::single();
        let cx = draw(&mut app, true);
        let field = bounds(cx, "field");
        let input = bounds(cx, "input");
        let clear = bounds(cx, "clear");
        assert!(
            near(clear.right(), px32(field.right()) - EDGE - 6.),
            "{clear:?} in {field:?}"
        );
        assert!(
            near(clear.center().y, px32(field.center().y)),
            "centered: {clear:?}"
        );
        assert!(
            input.right() <= clear.left(),
            "the text stops at the button"
        );
        assert!(
            near(input.right(), px32(clear.left()) - 8.),
            "{input:?} then {clear:?}"
        );
    }
}
