//! Which addresses Settings in GPUI draws, what its search finds, and how its parts are laid out.

use design_tokens::{DARK, LIGHT, text};
use gpui::{
    AnyElement, Bounds, Pixels, Render, TestAppContext, VisualTestContext, div, prelude::*, px,
};

use super::{GROUPS, Section, first_match, parts, side::matching};

struct Harness(Box<dyn Fn() -> AnyElement>);

impl Render for Harness {
    fn render(&mut self, _: &mut gpui::Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        (self.0)()
    }
}

fn bounds(cx: &mut VisualTestContext, name: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(name)
        .unwrap_or_else(|| panic!("{name} was not drawn"))
}

/// Positions come back rounded to whole pixels.
fn near(actual: Pixels, expected: Pixels) -> bool {
    (f32::from(actual) - f32::from(expected)).abs() < 1.01
}

#[test]
fn an_address_of_settings_names_the_section_drawn_here() {
    assert_eq!(
        Section::of("sid://settings/downloads"),
        Some(Section::Downloads)
    );
    assert_eq!(
        Section::of("sid://settings/downloads?find=ask"),
        Some(Section::Downloads)
    );
    // The list of downloads is a page of the library, not this section.
    assert_eq!(Section::of("sid://settings/downloads/history"), None);
    assert_eq!(Section::of("sid://settings/privacy"), None);
    assert_eq!(Section::of("sid://settings"), None);
    assert_eq!(Section::of("https://example.com/downloads"), None);
    assert!(Section::Downloads.entry().is_some());
}

#[test]
fn the_search_narrows_the_list_to_the_sections_with_every_word() {
    // With nothing typed, every section of every group is listed.
    let all: usize = matching("").iter().map(|(_, found)| found.len()).sum();
    let sections: usize = GROUPS.iter().map(|(_, entries)| entries.len()).sum();
    assert_eq!(all, sections);
    let ids: Vec<&str> = matching("download FOLDER")
        .iter()
        .flat_map(|(_, found)| found.iter().map(|entry| entry.id))
        .collect();
    assert!(ids.contains(&"downloads"), "{ids:?}");
    assert!(matching("zzzz nothing").is_empty());
    assert_eq!(
        first_match("downloads").as_deref(),
        Some("sid://settings/downloads")
    );
    assert_eq!(first_match("   "), None);
    assert_eq!(first_match("zzzz"), None);
}

/// A card 600 wide with one row, its switch on or off, in the light or the dark theme.
fn draw(app: &mut TestAppContext, on: bool, dark: bool) -> &mut VisualTestContext {
    let (_, cx) = app.add_window_view(move |_, _| {
        Harness(Box::new(move || {
            let tk = if dark { DARK } else { LIGHT };
            let switch = parts::switch(tk, "switch", on, |_, _, _| {})
                .debug_selector(|| "switch".into())
                .into_any_element();
            let row = parts::row(
                tk,
                text::REGULAR,
                "Ask where to save each file",
                Some("Choose the destination.".into()),
                vec![switch],
            );
            div()
                .w(px(600.))
                .child(parts::card(tk, vec![row]).debug_selector(|| "card".into()))
                .into_any_element()
        }))
    });
    cx
}

#[test]
fn a_row_has_its_words_on_the_left_and_its_switch_at_the_right() {
    for (on, dark) in [(false, false), (true, false), (true, true)] {
        let mut app = TestAppContext::single();
        let cx = draw(&mut app, on, dark);
        let card = bounds(cx, "card");
        let switch = bounds(cx, "switch");
        assert!(near(switch.size.width, px(34.)) && near(switch.size.height, px(20.)));
        // In from the card's right edge by its hairline and the row's padding.
        assert!(
            near(switch.right(), card.right() - px(1. + 18.)),
            "{switch:?} in {card:?}"
        );
        // Two lines of words and the row's padding make the card's height, the switch in the middle.
        let words = text::LABEL.line_height + px(2.) + text::DETAIL.line_height;
        assert!(
            near(card.size.height, words + px(2. * 14. + 2.)),
            "{card:?}"
        );
        assert!(
            near(switch.center().y, card.center().y),
            "{switch:?} in {card:?}"
        );
    }
}

#[test]
fn an_item_of_the_list_is_one_height_whether_it_is_shown_or_not() {
    let mut app = TestAppContext::single();
    let (_, cx) = app.add_window_view(|_, _| {
        Harness(Box::new(|| {
            let item = |id: &'static str, chosen| {
                parts::nav_item(
                    LIGHT,
                    text::REGULAR,
                    id,
                    ("download", "Downloads"),
                    chosen,
                    |_, _, _| {},
                )
                .debug_selector(move || id.into())
            };
            div()
                .w(px(250.))
                .flex()
                .flex_col()
                .child(item("shown", true))
                .child(item("other", false))
                .into_any_element()
        }))
    });
    let shown = bounds(cx, "shown");
    let other = bounds(cx, "other");
    assert!(near(shown.size.height, px(38.)) && near(other.size.height, px(38.)));
    assert!(near(other.top(), shown.bottom()));
}

#[test]
fn the_icons_of_the_sections_are_served_as_svg_gpui_reads() {
    use gpui::AssetSource as _;
    for entry in GROUPS.iter().flat_map(|(_, entries)| *entries) {
        let path = format!("settings/{}", entry.icon);
        let svg = crate::icons::Icons
            .load(&path)
            .ok()
            .flatten()
            .unwrap_or_else(|| panic!("no {path}"));
        let svg = std::str::from_utf8(&svg).expect("an SVG is text");
        // An SVG without its namespace is not one GPUI's renderer reads.
        assert!(
            svg.starts_with(r#"<svg xmlns="http://www.w3.org/2000/svg" "#),
            "{path}: {svg}"
        );
        assert_eq!(svg.matches("xmlns=").count(), 1, "{path}");
    }
}
