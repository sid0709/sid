//! The tokens are the canvas's: its colours, the rules that make dark from light, text that reads
//! on what it sits on, and the curve, the face and the shadows as GPUI takes them.

use gpui::{Rgba, px};

use super::*;

/// The colour as `0xRRGGBB`, and its alpha.
fn parts(color: Rgba) -> (u32, f32) {
    let channel = |value: f32| (value * 255.).round() as u32;
    let rgb = (channel(color.r) << 16) | (channel(color.g) << 8) | channel(color.b);
    (rgb, color.a)
}

fn opaque(color: Rgba) -> u32 {
    let (rgb, alpha) = parts(color);
    assert_eq!(alpha, 1., "{rgb:06X} is not opaque");
    rgb
}

/// WCAG's contrast between two opaque colours.
pub(crate) fn contrast(a: Rgba, b: Rgba) -> f32 {
    let luminance = |color: Rgba| {
        let linear = |c: f32| {
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(color.r) + 0.7152 * linear(color.g) + 0.0722 * linear(color.b)
    };
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

#[test]
fn the_surfaces_text_and_accents_are_the_canvas_colours() {
    let solid = |t: Tokens| {
        [
            t.card,
            t.panel,
            t.tile,
            t.frame,
            t.frame_plain,
            t.ink,
            t.ink_secondary,
            t.ink_icon,
            t.ink_tertiary,
            t.ink_disabled,
            t.switch_off,
            t.primary_hover,
            t.link,
            t.success,
            t.success_dot,
            t.waiting,
            t.waiting_dot,
            t.error,
            t.error_dot,
            t.memory,
        ]
        .map(opaque)
    };
    #[rustfmt::skip]
    let light = [
        0xFFFFFF, 0xFBF9F5, 0xF3EFE7, 0xF3E8D2, 0xECEAE5,
        0x15110C, 0x445564, 0x4E606F, 0x6A7785, 0xA4B0BC,
        0xC3CAD2, 0x2E2820,
        0x0064E0, 0x0D8626, 0x24BB5E, 0x753F07, 0xE2A400, 0xB42318, 0xE5484D, 0x7952FF,
    ];
    #[rustfmt::skip]
    let dark = [
        0x272420, 0x2D2A25, 0x36322C, 0x1E1A16, 0x1C1B19,
        0xF2EDE6, 0xB6BFC8, 0xA6B1BC, 0x8E99A5, 0x6A7480,
        0x4D525A, 0xFFFFFF,
        0x7FB2FF, 0x63D182, 0x45D07B, 0xF3CA7C, 0xEEB63F, 0xFF938A, 0xFF7478, 0xAA91FF,
    ];
    assert_eq!(solid(LIGHT), light);
    assert_eq!(solid(DARK), dark);
    assert_eq!(Tokens::of(false), LIGHT);
    assert_eq!(Tokens::of(true), DARK);
    const { assert!(DARK.dark && !LIGHT.dark) };
}

#[test]
fn dark_hairlines_and_fills_follow_from_the_light_ones() {
    let hairlines = |t: Tokens| {
        [
            t.hairline_faint,
            t.hairline,
            t.hairline_card,
            t.hairline_control,
            t.hairline_strong,
        ]
    };
    let alphas = hairlines(LIGHT).map(|line| (line.a * 100.).round() as u32);
    assert_eq!(alphas, [6, 8, 10, 14, 16]);
    for (light, dark) in hairlines(LIGHT).into_iter().zip(hairlines(DARK)) {
        assert_eq!(parts(light).0, 0x053659);
        assert_eq!(parts(dark).0, 0xE1EBF5);
        assert!(
            (dark.a - light.a * 1.15).abs() < 5e-4,
            "{light:?} → {dark:?}"
        );
    }
    let fills = |t: Tokens| [t.fill_chip, t.fill_hover, t.fill_track];
    for (light, dark) in fills(LIGHT).into_iter().zip(fills(DARK)) {
        assert_eq!(parts(light).0, 0x15110C);
        assert_eq!(parts(dark).0, 0xF2EDE6);
        assert!(
            (dark.a - (light.a * 1.3 + 0.01)).abs() < 5e-4,
            "{light:?} → {dark:?}"
        );
    }
}

#[test]
fn dark_shadows_are_the_light_ones_made_stronger() {
    let shadows = |t: Tokens| {
        [
            t.shadow_card,
            t.shadow_soft,
            t.shadow_chosen,
            t.shadow_knob,
            t.shadow_pop,
            t.shadow_sheet,
        ]
    };
    for (light, dark) in shadows(LIGHT).into_iter().zip(shadows(DARK)) {
        assert_eq!(light.len(), dark.len());
        for (l, d) in light.iter().zip(dark) {
            assert_eq!((l.y, l.blur), (d.y, d.blur));
            // Black grows 2.2 times and .06, ink 2 times and .06; both are black in dark.
            let factor = if parts(l.color).0 == 0 { 2.2 } else { 2. };
            let expected = (l.color.a * factor + 0.06).min(0.72);
            assert_eq!(parts(d.color).0, 0);
            assert!((d.color.a - expected).abs() < 5e-4, "{l:?} → {d:?}");
        }
    }
    assert!((DARK.scrim.a - (LIGHT.scrim.a * 2. + 0.06)).abs() < 5e-4);
}

#[test]
fn the_primary_is_ink_and_turns_over_in_dark() {
    for t in [LIGHT, DARK] {
        assert_eq!(t.primary, t.ink);
        assert_eq!(t.switch_on, t.ink);
        assert_eq!(t.on_primary, t.card);
        assert_eq!(t.switch_knob, t.card);
    }
    assert_eq!(opaque(LIGHT.on_primary), 0xFFFFFF);
    assert_eq!(opaque(DARK.primary), 0xF2EDE6);
}

#[test]
fn text_reads_on_the_surfaces_it_sits_on() {
    for t in [LIGHT, DARK] {
        for ground in [t.card, t.panel] {
            for text in [t.ink, t.ink_secondary, t.link] {
                let ratio = contrast(text, ground);
                assert!(ratio >= 4.5, "{text:?} on {ground:?}: {ratio:.2}");
            }
        }
        assert!(contrast(t.on_primary, t.primary) >= 4.5);
        assert!(contrast(t.on_primary, t.primary_hover) >= 4.5);
    }
}

#[test]
fn the_curve_starts_quick_and_settles() {
    assert!(motion::ease(0.).abs() < 1e-4);
    assert!((motion::ease(1.) - 1.).abs() < 1e-4);
    let mut last = 0.;
    for step in 1..=100 {
        let value = motion::ease(step as f32 / 100.);
        assert!(
            value + 1e-6 >= last && value <= 1. + 1e-6,
            "{step}: {value}"
        );
        last = value;
    }
    // Most of the way there in a third of the time.
    assert!(motion::ease(1. / 3.) > 0.8);
    assert!(motion::QUICK < motion::CALM && motion::CALM < motion::SLOW);
}

#[test]
fn figtree_is_named_only_where_it_is_installed() {
    let installed = |names: &[&str]| {
        names
            .iter()
            .map(|name| name.to_string())
            .collect::<Vec<_>>()
    };
    let without = installed(&["Helvetica", ".SystemUIFont"]);
    let with = installed(&["Figtree", "Helvetica"]);
    assert_eq!(text::family(&without), text::SYSTEM_FAMILY);
    assert_eq!(text::family(&with), text::FAMILY);
    assert_eq!(text::medium(text::FAMILY).0, 500.);
    assert!(text::BODY.size < text::TITLE.size && text::TITLE.size < text::DISPLAY.size);
}

#[test]
fn a_shadow_is_drawn_as_its_layers_and_the_switch_fits_its_knob() {
    let drawn = shadow(LIGHT.shadow_card);
    assert_eq!(drawn.len(), 2);
    assert_eq!(drawn[1].offset.y, px(2.));
    assert_eq!(drawn[1].blur_radius, px(3.)); // CSS's `0 2px 6px`, as a deviation
    assert_eq!(drawn[0].spread_radius, px(0.));
    assert_eq!(switch::KNOB + switch::INSET * 2., switch::HEIGHT);
    assert_eq!(
        switch::KNOB + switch::INSET * 2. + switch::TRAVEL,
        switch::WIDTH
    );
    assert_eq!(AGENT_MARK[0], AGENT_MARK[4]);
}

#[test]
fn figtree_comes_with_the_crate_in_its_four_weights() {
    for (font, weight) in text::FONTS
        .iter()
        .zip(["Regular", "Medium", "SemiBold", "Bold"])
    {
        // A TrueType font, and Figtree in that weight by the names it gives itself.
        assert_eq!(&font[..4], &[0, 1, 0, 0], "{weight}");
        // A name is written in ASCII, or in UTF-16 big-endian in the table's Windows records.
        let named = |name: &str| {
            let wide: Vec<u8> = name.encode_utf16().flat_map(u16::to_be_bytes).collect();
            [name.as_bytes(), &wide[..]]
                .iter()
                .any(|form| font.windows(form.len()).any(|bytes| bytes == *form))
        };
        assert!(named("Figtree"), "{weight}");
        assert!(
            named(weight) || named(&weight.replace("Bold", " Bold")),
            "{weight}"
        );
    }
}

#[test]
fn an_edge_is_a_hairline_ring_that_takes_no_room_with_its_shadow() {
    for (light, dark) in [
        (LIGHT.card_edge, DARK.card_edge),
        (LIGHT.chosen_edge, DARK.chosen_edge),
    ] {
        let (ring, shade) = (light[0], light[1]);
        // The canvas's `0 0 0 1px` in the hairline's blue at .08, then a shadow under it.
        assert_eq!((ring.y, ring.blur, ring.spread), (0., 0., 1.));
        assert_eq!(parts(ring.color).0, 0x053659);
        assert!((ring.color.a - 0.08).abs() < 1e-6);
        assert_eq!((shade.y, shade.blur, shade.spread), (1., 2., 0.));
        // In dark the ring follows the hairlines' rule and the shadow the shadows'.
        assert_eq!(parts(dark[0].color).0, 0xE1EBF5);
        assert!((dark[0].color.a - ring.color.a * 1.15).abs() < 5e-4);
        assert!((dark[1].color.a - (shade.color.a * 2.2 + 0.06)).abs() < 5e-4);
    }
    let drawn = shadow(LIGHT.card_edge);
    assert_eq!(drawn[0].spread_radius, px(1.));
    assert_eq!(drawn[0].blur_radius, px(0.));
    assert_eq!(drawn[1].spread_radius, px(0.));
}

#[test]
fn a_ghost_control_washes_with_the_hairlines_blue_under_the_pointer() {
    assert_eq!(parts(LIGHT.hover_ghost).0, 0x053659);
    assert!((LIGHT.hover_ghost.a - 0.06).abs() < 1e-6);
    assert_eq!(parts(DARK.hover_ghost).0, 0xE1EBF5);
    assert!((DARK.hover_ghost.a - LIGHT.hover_ghost.a * 1.15).abs() < 5e-4);
    // A primary button that cannot be pressed yet is the switch's off grey, as the canvas draws it.
    assert_eq!(LIGHT.primary_disabled, LIGHT.switch_off);
    assert_eq!(DARK.primary_disabled, DARK.switch_off);
}

#[test]
fn css_ease_and_the_switch_keep_the_canvas_times() {
    assert!(motion::css_ease(0.).abs() < 1e-4);
    assert!((motion::css_ease(1.) - 1.).abs() < 1e-4);
    let mut last = 0.;
    for step in 1..=100 {
        let value = motion::css_ease(step as f32 / 100.);
        assert!(value + 1e-6 >= last, "{step}: {value}");
        last = value;
    }
    // CSS's `ease` is gentler at the start than the canvas's curve.
    assert!(motion::css_ease(0.2) < motion::ease(0.2));
    assert_eq!(motion::bezier(motion::CURVE, 0.4), motion::ease(0.4));
    assert_eq!(switch::SLIDE.as_millis(), 220);
    assert_eq!(switch::FADE.as_millis(), 200);
    assert_eq!(motion::QUICK.as_millis(), 175);
    assert_eq!(
        switch::SMALL_KNOB + switch::INSET * 2. + switch::SMALL_TRAVEL,
        switch::SMALL_WIDTH
    );
    assert_eq!(
        switch::SMALL_KNOB + switch::INSET * 2.,
        switch::SMALL_HEIGHT
    );
}

#[test]
fn the_sizes_are_the_canvas_layout() {
    use crate::{control, nav, page, row};
    // `max-width: 820px; padding: 28px 40px 64px` for a page; `padding: 14px 18px; gap: 14px`
    // for a row; a 250 wide list of sections with items 38 high.
    assert_eq!(
        (
            page::MAX_WIDTH,
            page::PAD_TOP,
            page::PAD_X,
            page::PAD_BOTTOM
        ),
        (px(820.), px(28.), px(40.), px(64.))
    );
    assert_eq!(
        (row::PAD_X, row::PAD_Y, row::GAP, row::TEXT_GAP),
        (px(18.), px(14.), px(14.), px(2.))
    );
    assert_eq!((nav::WIDTH, nav::ITEM_HEIGHT), (px(250.), px(38.)));
    assert_eq!(
        (
            control::BUTTON_HEIGHT,
            control::CHIP_HEIGHT,
            control::LINK_HEIGHT
        ),
        (px(34.), px(32.), px(32.))
    );
    assert_eq!(control::CHIPS_MAX_WIDTH, px(360.));
}

#[test]
fn the_surface_is_the_frame_mixed_toward_white() {
    // The canvas's Personal space: warm frame, and the surface under its toolbar and page.
    assert_eq!(opaque(surface(space(false, 0).frame, false)), 0xFAF6EE);
    assert_eq!(opaque(surface(plain_frame(false), false)), 0xF8F7F5);
    // In the dark theme only a trace of white goes in.
    assert_eq!(opaque(surface(space(true, 0).frame, true)), 0x2F2B27);
}

#[test]
fn a_window_with_more_spaces_than_the_canvas_goes_round_again() {
    for dark in [false, true] {
        assert_eq!(space(dark, 0), space(dark, 5));
        assert_eq!(space(dark, 4), space(dark, 9));
        assert_ne!(space(dark, 0).frame, space(dark, 1).frame);
    }
}

#[test]
fn the_chrome_fills_follow_the_dark_rules_of_the_canvas() {
    // The canvas's own dark values for the ink fills and the white washes.
    let (light, dark) = (Fills::of(false), Fills::of(true));
    assert_eq!(parts(light.ghost), (0x15110C, 0.07));
    assert_eq!(parts(dark.ghost), (0xF2EDE6, 0.101));
    assert_eq!(dark.field.a, 0.082);
    assert_eq!(dark.actions_open.a, 0.166);
    assert_eq!(dark.divider.a, 0.179);
    assert_eq!(dark.tab_tick.a, 0.231);
    assert_eq!(light.tab_wash.a, 0.55);
    assert_eq!(dark.tab_wash.a, 0.077);
    assert_eq!(dark.bookmark_hover.a, 0.087);
    // A pill of the Full Agent's header on the ground: white at .6.
    assert_eq!((light.wash.a, dark.wash.a), (0.6, 0.084));
    // The sidebar's favourites, which lie on the frame.
    assert_eq!((light.tile.a, light.tile_hover.a), (0.45, 0.8));
    assert_eq!((dark.tile.a, dark.tile_hover.a), (0.063, 0.112));
    assert_eq!((light.ghost_cool.a, dark.ghost_cool.a), (0.06, 0.069));
}

#[test]
fn what_is_chosen_on_the_frame_has_the_canvas_shadow_in_both_themes() {
    // `0 1px 1px black .06, 0 2px 6px black .08`, and the dark theme's own alphas.
    let alphas = |edge: &[Layer]| edge.iter().map(|layer| layer.color.a).collect::<Vec<_>>();
    assert_eq!(alphas(LIGHT.row_edge), [0.06, 0.08]);
    assert_eq!(alphas(DARK.row_edge), [0.192, 0.236]);
    assert_eq!(LIGHT.row_edge[0].blur, 1.);
    assert_eq!(LIGHT.row_edge[1].blur, 6.);
}

#[test]
fn the_sidebar_has_the_canvas_measures() {
    use crate::rail;
    assert_eq!(f32::from(rail::WIDTH), 260.);
    // 12 at the left and 6 at the right leave 242 for what is in it.
    assert_eq!(
        f32::from(rail::WIDTH - rail::PAD_LEFT - rail::PAD_RIGHT),
        242.
    );
    // Four favourites and the three gaps between them fill the line.
    let tile = (242. - 3. * f32::from(rail::FAVORITE_GAP)) / 4.;
    assert_eq!(tile, 54.5);
}

#[test]
fn a_group_ink_reads_on_its_tray_in_both_themes() {
    for hue in [
        Hue::Blue,
        Hue::Red,
        Hue::Yellow,
        Hue::Green,
        Hue::Pink,
        Hue::Purple,
        Hue::Cyan,
        Hue::Grey,
    ] {
        for dark in [false, true] {
            let tone = hue.tone(dark);
            let ground = Tokens::of(dark).frame_plain;
            // The tray is laid over the frame: mix it in, then compare the ink with the result.
            let mixed = Rgba {
                r: ground.r + (tone.tray.r - ground.r) * tone.tray.a,
                g: ground.g + (tone.tray.g - ground.g) * tone.tray.a,
                b: ground.b + (tone.tray.b - ground.b) * tone.tray.a,
                a: 1.,
            };
            assert!(contrast(tone.ink, mixed) >= 4.5, "{hue:?} dark {dark}");
        }
    }
}

#[test]
fn the_agents_panel_has_the_canvas_measures() {
    use crate::agent;
    // A 400 px card, 52 under its mark and 40 for the row of its tools.
    assert_eq!(f32::from(agent::WIDTH), 400.);
    assert_eq!(f32::from(agent::HEADER_HEIGHT), 52.);
    assert_eq!(f32::from(agent::TABS_HEIGHT), 40.);
    // The header holds the mark, the two lines of words and up to five buttons of 32.
    let header = f32::from(agent::HEADER_PAD_LEFT)
        + f32::from(agent::MARK)
        + f32::from(agent::HEADER_GAP)
        + 5. * f32::from(agent::BUTTON)
        + f32::from(agent::HEADER_PAD_RIGHT);
    assert!(f32::from(agent::WIDTH) - header >= 150., "{header}");
    // The room round the card is the window's margin, which the page's own is the same as.
    assert_eq!(f32::from(agent::ROOM), 8.);
    // The field's shadow is the canvas's `0 2px 8px black .06`, and the dark theme's own.
    assert_eq!(LIGHT.shadow_field.len(), 1);
    assert_eq!(
        (LIGHT.shadow_field[0].y, LIGHT.shadow_field[0].blur),
        (2., 8.)
    );
    assert_eq!(LIGHT.shadow_field[0].color.a, 0.06);
    assert_eq!(DARK.shadow_field[0].color.a, 0.192);
}

#[test]
fn the_full_agent_has_the_canvas_measures() {
    use crate::full;
    // The page lies from the rail to the panel: the window less the rail, the panel and the margin
    // at the right and the gap to the panel.
    let sides =
        f32::from(full::RAIL_WIDTH) + f32::from(full::PANEL_WIDTH) + 2. * f32::from(full::MARGIN);
    assert_eq!(1440. - sides, 736.);
    // The header and the wires bring the page to 120 under the top, and the missions leave it 140
    // above the bottom, as the canvas has it.
    let top = f32::from(full::MARGIN)
        + f32::from(full::HEADER_HEIGHT)
        + 2.
        + f32::from(full::WIRES_HEIGHT);
    assert_eq!(top, 120.);
    let bottom = f32::from(full::MARGIN) + f32::from(full::DOCK_HEIGHT) + f32::from(full::MARGIN);
    assert_eq!(bottom, 140.);
    // A mission's card holds its picture with the room round it that the card keeps.
    assert!(f32::from(full::DOCK_PICTURE_HEIGHT) + 2. * 8. <= f32::from(full::DOCK_CARD_HEIGHT));
}

#[test]
fn the_popups_have_the_canvas_measures() {
    use crate::popup;
    // `.pop` of the Browser board: padding 6, rows 34 with 10 at the sides and between the parts,
    // corners 8, the icon in a column of 16, a title of 6 over 10, a hairline with 4 over 8.
    assert_eq!(f32::from(popup::PAD), 6.);
    // The menu hangs 6 under the button that opens it.
    assert_eq!(popup::GAP, 6.);
    assert_eq!(f32::from(popup::ROW_HEIGHT), 34.);
    assert_eq!(f32::from(popup::ROW_PAD_X), 10.);
    assert_eq!(f32::from(popup::ROW_GAP), 10.);
    assert_eq!(f32::from(popup::ROW_RADIUS), 8.);
    assert_eq!(f32::from(popup::ICON_COLUMN), 16.);
    assert_eq!(f32::from(popup::TITLE_PAD_Y), 6.);
    assert_eq!(f32::from(popup::TITLE_PAD_X), 10.);
    assert_eq!(f32::from(popup::SEPARATOR_MARGIN_Y), 4.);
    assert_eq!(f32::from(popup::SEPARATOR_MARGIN_X), 8.);
    // A list, the browser menu, a submenu, a dialog and the profile's card.
    assert_eq!(
        [
            popup::MENU_WIDTH,
            popup::BROWSER_WIDTH,
            popup::SUBMENU_WIDTH,
            popup::DIALOG_WIDTH,
            popup::PROFILE_WIDTH
        ],
        [240., 288., 276., 320., 328.]
    );
    assert_eq!(
        [popup::PANEL_RADIUS, popup::PANEL_WIDTH, popup::WIDE_WIDTH],
        [18., 340., 384.]
    );
    assert_eq!(
        [
            popup::MENU_RADIUS,
            popup::BROWSER_RADIUS,
            popup::PROFILE_RADIUS
        ],
        [14., 16., 20.]
    );
}

#[test]
fn a_menu_stands_on_a_hairline_ring_and_the_canvas_s_two_shadows() {
    for dark in [false, true] {
        let t = Tokens::of(dark);
        // A ring that takes no room, then what `shadow_pop` is (menus) or `shadow_sheet` (the profile).
        assert_eq!(t.pop_edge.len(), 1 + t.shadow_pop.len());
        assert_eq!((t.pop_edge[0].spread, t.pop_edge[0].blur), (1., 0.));
        assert_eq!(&t.pop_edge[1..], t.shadow_pop);
        assert_eq!(t.sheet_edge.len(), 1 + t.shadow_sheet.len());
        assert_eq!(&t.sheet_edge[1..], t.shadow_sheet);
        // The tab actions stand on the ring and the same small shadow, with a deeper one.
        assert_eq!(t.dialog_edge[..2], t.pop_edge[..2]);
        assert_eq!((t.dialog_edge[2].y, t.dialog_edge[2].blur), (18., 44.));
    }
    // The canvas: `0 2px 2px` and `0 12px 32px`, and `0 16px 40px` for the profile.
    let light = Tokens::of(false);
    assert_eq!(
        light
            .pop_edge
            .iter()
            .map(|layer| (layer.y, layer.blur))
            .collect::<Vec<_>>(),
        [(0., 0.), (2., 2.), (12., 32.)]
    );
    assert_eq!(
        light
            .sheet_edge
            .iter()
            .map(|layer| (layer.y, layer.blur))
            .collect::<Vec<_>>(),
        [(0., 0.), (2., 2.), (16., 40.)]
    );
}
