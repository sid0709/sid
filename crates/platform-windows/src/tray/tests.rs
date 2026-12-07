use super::*;

fn icon(width: u32, height: u32) -> Icon {
    Icon {
        width,
        height,
        rgba: vec![255; (width * height * 4) as usize],
    }
}

fn item(id: u32, label: &str) -> Entry {
    Entry::Item {
        id,
        label: label.into(),
        enabled: true,
    }
}

fn config(menu: Vec<Entry>) -> Config {
    Config {
        tooltip: "Sid".into(),
        icon: icon(32, 32),
        menu,
    }
}

#[test]
fn an_icon_needs_pixels_for_its_size() {
    assert!(icon(32, 32).validate().is_ok());
    assert!(icon(1, 1).validate().is_ok());
    assert!(icon(256, 256).validate().is_ok());
    for (width, height) in [(0, 8), (8, 0), (257, 8), (8, 257)] {
        let bad = Icon {
            width,
            height,
            rgba: vec![0; 4],
        };
        assert!(
            matches!(bad.validate(), Err(Error::Invalid(_))),
            "{width}x{height}"
        );
    }
    let short = Icon {
        width: 4,
        height: 4,
        rgba: vec![0; 4 * 4 * 4 - 1],
    };
    assert!(matches!(short.validate(), Err(Error::Invalid(_))));
}

#[test]
fn menu_ids_are_unique_and_not_zero() {
    assert!(
        config(vec![item(1, "Open"), item(2, "Quit")])
            .validated()
            .is_ok()
    );
    for menu in [
        vec![item(0, "Open")],
        vec![item(1, "Open"), item(1, "Quit")],
        vec![item(0x8000_0000, "Open")],
    ] {
        assert!(matches!(config(menu).validated(), Err(Error::Invalid(_))));
    }
    // Separators have no id and may repeat.
    let with_separators = vec![
        item(1, "A"),
        Entry::Separator,
        Entry::Separator,
        item(2, "B"),
    ];
    assert!(config(with_separators).validated().is_ok());
}

#[test]
fn labels_are_trimmed_and_must_not_be_empty() {
    let valid = config(vec![item(1, "  Open Sid  ")]).validated().unwrap();
    assert_eq!(valid.menu, [item(1, "Open Sid")]);
    assert!(config(vec![item(1, "   ")]).validated().is_err());
    assert!(config(vec![item(1, "a\0b")]).validated().is_err());
    let long = "x".repeat(1000);
    let Entry::Item { label, .. } = &config(vec![item(1, &long)]).validated().unwrap().menu[0]
    else {
        panic!("an item");
    };
    assert_eq!(label.chars().count(), 256);
}

#[test]
fn a_menu_may_not_be_enormous() {
    let menu = (1..=65).map(|id| item(id, "x")).collect();
    assert!(config(menu).validated().is_err());
    let menu = (1..=64).map(|id| item(id, "x")).collect();
    assert!(config(menu).validated().is_ok());
}

#[test]
fn a_tooltip_is_cut_on_a_utf16_boundary() {
    assert_eq!(
        tooltip_units("Sid"),
        "Sid".encode_utf16().collect::<Vec<_>>()
    );
    let long = "a".repeat(300);
    assert_eq!(tooltip_units(&long).len(), 127);
    // 126 units, then a pair of two that would make 128: the pair is dropped whole.
    let text = format!("{}\u{1f600}", "a".repeat(126));
    let units = tooltip_units(&text);
    assert_eq!(units.len(), 126);
    assert!(String::from_utf16(&units).is_ok());
    // 125 units, then the pair fits exactly.
    let text = format!("{}\u{1f600}x", "a".repeat(125));
    assert_eq!(tooltip_units(&text).len(), 127);
    // Korean text is one unit a character.
    let korean = "\u{c2dc}".repeat(200);
    assert_eq!(tooltip_units(&korean).len(), 127);
}

#[test]
fn the_validated_tooltip_is_cut_too() {
    let mut long = config(vec![]);
    long.tooltip = "z".repeat(500);
    assert_eq!(long.validated().unwrap().tooltip.len(), 127);
}

#[test]
fn pixels_are_premultiplied_and_swapped() {
    // Opaque red, half-transparent white, fully transparent blue.
    let rgba = [255, 0, 0, 255, 255, 255, 255, 128, 0, 0, 255, 0];
    let bgra = premultiplied_bgra(&rgba);
    assert_eq!(bgra, [0, 0, 255, 255, 128, 128, 128, 128, 0, 0, 0, 0]);
}

#[test]
fn the_mask_has_whole_sixteen_bit_rows() {
    assert_eq!(mask_bits(16, 16).len(), 2 * 16);
    assert_eq!(mask_bits(17, 3).len(), 4 * 3);
    assert_eq!(mask_bits(32, 32).len(), 4 * 32);
    assert!(mask_bits(32, 32).iter().all(|&byte| byte == 0));
}

#[test]
fn version_four_reports_select_and_context_menu() {
    assert_eq!(decode(true, 0, 0x400), Some(Action::Activate));
    assert_eq!(decode(true, 0, 0x401), Some(Action::Activate));
    // The high word of lparam is the icon id and does not matter.
    assert_eq!(decode(true, 0, 0x0001_0400), Some(Action::Activate));
    // The point is two signed 16-bit words, so a second monitor to the left is negative.
    let wparam = ((200_u16 as usize) << 16) | (-30_i16 as u16 as usize);
    assert_eq!(
        decode(true, wparam, 0x7b),
        Some(Action::Menu(Some((-30, 200))))
    );
    // Mouse messages are ignored: version 4 sends the select and context menu ones as well.
    assert_eq!(decode(true, 0, 0x202), None);
    assert_eq!(decode(true, 0, 0x205), None);
    assert_eq!(decode(true, 0, 0x200), None);
}

#[test]
fn the_old_protocol_reports_mouse_messages() {
    assert_eq!(decode(false, 1, 0x202), Some(Action::Activate));
    assert_eq!(decode(false, 1, 0x205), Some(Action::Menu(None)));
    assert_eq!(decode(false, 1, 0x200), None);
    assert_eq!(decode(false, 1, 0x7b), None);
}

#[cfg(not(windows))]
#[test]
fn other_systems_are_unsupported() {
    let result = Tray::new(config(vec![item(1, "Open")]));
    assert!(matches!(result, Err(Error::Unsupported)));
    // A configuration that is wrong is reported as wrong, not as unsupported.
    let result = Tray::new(config(vec![item(0, "Open")]));
    assert!(matches!(result, Err(Error::Invalid(_))));
}
