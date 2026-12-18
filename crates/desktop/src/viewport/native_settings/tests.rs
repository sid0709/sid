//! Which addresses Settings in GPUI draws, what its search finds, and how its parts are laid out.

use std::{cell::Cell, rc::Rc};

use design_tokens::{DARK, LIGHT, text};
use gpui::{
    AnyElement, Bounds, Modifiers, Pixels, Render, TestAppContext, VisualTestContext, div, point,
    prelude::*, px,
};

use super::{
    GROUPS, Section,
    choices::{Choice, chips, menu},
    first_match,
    forms::{field, sheet},
    parts,
    side::matching,
    wire::turned,
};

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
    assert_eq!(
        Section::of("sid://settings/privacy"),
        Some(Section::Privacy)
    );
    // A page not drawn here stays the page's own; Settings opens on You and the Agent, and the
    // names Chrome gives sections are those sections.
    assert_eq!(Section::of("sid://settings/help/credits"), None);
    assert_eq!(Section::of("sid://settings"), Some(Section::Agent));
    assert_eq!(Section::of("sid://settings/"), Some(Section::Agent));
    for (address, section) in [
        ("sid://settings/passwords", Section::SignIn),
        ("sid://settings/payments", Section::Autofill),
        ("sid://settings/addresses", Section::Autofill),
        ("sid://settings/searchEngines", Section::Search),
        ("sid://settings/clearBrowserData", Section::Privacy),
        ("sid://settings/fonts", Section::Appearance),
        ("sid://settings/people", Section::Profiles),
        ("sid://settings/site-settings", Section::Content),
        ("sid://settings/content/all", Section::Content),
    ] {
        assert_eq!(Section::of(address), Some(section), "{address}");
    }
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
            let switch = div()
                .flex()
                .debug_selector(|| "switch".into())
                .child(parts::switch(tk, "switch", on, |_, _, _| {}))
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
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .debug_selector(|| "card".into())
                        .child(parts::card(tk, vec![row])),
                )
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
        // In from the card's right edge by the row's padding: the card's hairline is a ring
        // round it that takes no room.
        assert!(
            near(switch.right(), card.right() - px(18.)),
            "{switch:?} in {card:?}"
        );
        // Two lines of words and the row's padding make the card's height, the switch in the middle.
        let words = text::LABEL.line_height + px(2.) + text::DETAIL.line_height;
        assert!(near(card.size.height, words + px(2. * 14.)), "{card:?}");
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
                div()
                    .flex()
                    .flex_col()
                    .debug_selector(move || id.into())
                    .child(parts::nav_item(
                        LIGHT,
                        text::REGULAR,
                        id,
                        ("download", "Downloads"),
                        chosen,
                        |_, _, _| {},
                    ))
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

#[test]
fn each_section_drawn_here_is_the_page_its_entry_leads_to() {
    for section in [
        Section::DefaultBrowser,
        Section::OnStartup,
        Section::StartPage,
        Section::Performance,
        Section::Downloads,
        Section::Languages,
        Section::Appearance,
        Section::Search,
        Section::Privacy,
        Section::Content,
        Section::Tor,
        Section::Reset,
        Section::Profiles,
        Section::Keys,
        Section::SignIn,
        Section::Autofill,
        Section::Account,
        Section::Agent,
        Section::Memory,
        Section::WebApps,
        Section::CommandLine,
        Section::Diary,
        Section::Plugins,
        Section::ConnectedApps,
        Section::Lasso,
        Section::Extensions,
        Section::About,
        Section::Highlights,
        Section::Collections,
        Section::History,
        Section::Bookmarks,
        Section::Gestures,
        Section::Accessibility,
        Section::System,
    ] {
        let entry = section
            .entry()
            .unwrap_or_else(|| panic!("{section:?} is not in the list"));
        assert_eq!(Section::of(&entry.href()), Some(section));
    }
    // The pages under System that describe this build stay pages; the page's second name for a
    // section is that section.
    assert_eq!(Section::of("sid://settings/system/information"), None);
    assert_eq!(
        Section::of("sid://settings/startup"),
        Some(Section::OnStartup)
    );
    assert_eq!((turned(true), turned(false)), ("off", "on"));
}

/// `count` choices, the one at `chosen` chosen, each pressed telling `pressed` its place.
fn choices(pressed: &Rc<Cell<Option<usize>>>, count: usize, chosen: usize) -> Vec<Choice> {
    (0..count)
        .map(|index| {
            let pressed = pressed.clone();
            Choice {
                label: format!("Choice {index}").into(),
                chosen: index == chosen,
                press: Box::new(move |_, _, _| pressed.set(Some(index))),
            }
        })
        .collect()
}

#[test]
fn a_few_choices_are_chips_on_one_line_and_a_press_picks_one() {
    let pressed = Rc::new(Cell::new(None));
    let mut app = TestAppContext::single();
    let (_, cx) = app.add_window_view({
        let pressed = pressed.clone();
        move |_, _| {
            Harness(Box::new(move || {
                let chips = chips(
                    LIGHT,
                    text::REGULAR,
                    "test".into(),
                    choices(&pressed, 3, 1),
                    false,
                );
                div()
                    .w(px(600.))
                    .flex()
                    .justify_end()
                    .child(div().flex().debug_selector(|| "chips".into()).child(chips))
                    .into_any_element()
            }))
        }
    });
    let chips = bounds(cx, "chips");
    assert!(near(chips.size.height, px(32.)), "{chips:?}");
    assert!(near(chips.right(), px(600.)), "{chips:?}");
    cx.simulate_click(
        point(chips.right() - px(12.), chips.center().y),
        Modifiers::none(),
    );
    assert_eq!(pressed.get(), Some(2));
}

#[test]
fn an_open_menu_lists_its_choices_under_its_field_and_closes_on_a_press_elsewhere() {
    let pressed = Rc::new(Cell::new(None));
    let closed = Rc::new(Cell::new(false));
    let mut app = TestAppContext::single();
    let (_, cx) = app.add_window_view({
        let (pressed, closed) = (pressed.clone(), closed.clone());
        move |_, _| {
            Harness(Box::new(move || {
                let closed = closed.clone();
                let choices = choices(&pressed, 3, 0);
                let menu = menu(
                    LIGHT,
                    text::REGULAR,
                    "test-menu".into(),
                    choices,
                    Some(Box::new(move |_, _, _| closed.set(true))),
                    Box::new(|_, _, _| {}),
                );
                div()
                    .w(px(600.))
                    .flex()
                    .justify_end()
                    .child(div().flex().debug_selector(|| "menu".into()).child(menu))
                    .into_any_element()
            }))
        }
    });
    let menu = bounds(cx, "menu");
    // The field is all the menu takes in its row: the list hangs under it, over the rest.
    assert!(near(menu.size.height, px(36.)), "{menu:?}");
    // The second choice: under the field, the list's gap and padding (its hairline is a ring that
    // takes no room), and the first.
    let second = point(
        menu.right() - px(40.),
        menu.bottom() + px(4. + 4. + 32. + 16.),
    );
    cx.simulate_click(second, Modifiers::none());
    assert_eq!(pressed.get(), Some(1));
    assert!(!closed.get());
    // A press anywhere else lands on the veil, which closes the menu.
    cx.simulate_click(point(px(20.), px(300.)), Modifiers::none());
    assert!(closed.get());
}

#[test]
fn a_field_shows_what_it_holds_until_it_is_pressed() {
    let pressed = Rc::new(Cell::new(false));
    let mut app = TestAppContext::single();
    let (_, cx) = app.add_window_view({
        let pressed = pressed.clone();
        move |_, _| {
            Harness(Box::new(move || {
                let pressed = pressed.clone();
                let shown = field(
                    LIGHT,
                    "site",
                    ("example.com".into(), "Site"),
                    px(180.),
                    None,
                    move |_, _, _| pressed.set(true),
                );
                div()
                    .flex()
                    .child(div().flex().debug_selector(|| "field".into()).child(shown))
                    .into_any_element()
            }))
        }
    });
    let field = bounds(cx, "field");
    assert!(near(field.size.width, px(180.)) && near(field.size.height, px(36.)));
    cx.simulate_click(field.center(), Modifiers::none());
    assert!(pressed.get());
}

#[test]
fn a_sheet_covers_the_section_and_takes_the_presses_under_it() {
    let (under, cancelled) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(false)));
    let mut app = TestAppContext::single();
    let (_, cx) = app.add_window_view({
        let (under, cancelled) = (under.clone(), cancelled.clone());
        move |_, _| {
            Harness(Box::new(move || {
                let (under, cancelled) = (under.clone(), cancelled.clone());
                let beneath = parts::button(
                    LIGHT,
                    text::REGULAR,
                    "beneath",
                    "Beneath",
                    move |_, _, _| under.set(true),
                );
                let cancel = div()
                    .flex()
                    .debug_selector(|| "cancel".into())
                    .child(parts::button(
                        LIGHT,
                        text::REGULAR,
                        "cancel",
                        "Cancel",
                        move |_, _, _| cancelled.set(true),
                    ));
                let over = div()
                    .absolute()
                    .inset_0()
                    .debug_selector(|| "sheet".into())
                    .child(sheet(
                        LIGHT,
                        ("Edit".into(), None),
                        Vec::new(),
                        vec![cancel.into_any_element()],
                    ));
                div()
                    .relative()
                    .w(px(800.))
                    .h(px(600.))
                    .child(beneath)
                    .child(over)
                    .into_any_element()
            }))
        }
    });
    let sheet = bounds(cx, "sheet");
    assert!(near(sheet.size.width, px(800.)) && near(sheet.size.height, px(600.)));
    // The button beneath is at the top left, under the scrim: a press there does not reach it.
    cx.simulate_click(point(px(10.), px(10.)), Modifiers::none());
    assert!(!under.get());
    let cancel = bounds(cx, "cancel");
    cx.simulate_click(cancel.center(), Modifiers::none());
    assert!(cancelled.get());
}

#[test]
fn a_sites_own_page_belongs_to_site_settings_and_names_its_site() {
    use super::content_site::{site_address, site_of};

    let address = site_address("https://example.com");
    assert_eq!(Section::of(&address), Some(Section::Content));
    assert_eq!(site_of(&address).as_deref(), Some("https://example.com"));
    assert_eq!(
        Section::of("sid://settings/content"),
        Some(Section::Content)
    );
    assert_eq!(site_of("sid://settings/content"), None);
}
