//! The tints Settings offers for the browser's colour: the name each is chosen by, what it is
//! called, and the colours it places.

use browser_core::TintColor;

pub(crate) const PRESETS: &[(&str, &str, &[TintColor])] = &[
    ("sid", "Sid", &[(620, 300)]),
    ("sunset", "Sunset", &[(39, 850), (911, 700), (700, 650)]),
    ("chestnut", "Chestnut", &[(78, 550)]),
    ("mist", "Mist", &[(569, 600)]),
    ("sage", "Sage", &[(306, 300)]),
    ("lilac", "Lilac", &[(750, 500)]),
    ("rose", "Rose", &[(958, 600)]),
    ("graphite", "Graphite", &[(611, 80)]),
    ("midnight", "Midnight", &[(639, 600), (728, 500)]),
];
