//! The profile as the canvas draws it: a round mark with the profile's initials on its colour, or
//! the picture of the account the profile signed in with. The ring beyond it is the profile's
//! button's.

use gpui::{App, BoxShadow, Div, FontWeight, Rgba, div, img, point, prelude::*, px, rgb, rgba};

use super::profile::{PROFILE_COLORS, picture_image};
use crate::app;

/// The colours of a profile's mark: its ground, the ink of its initials, and its ring.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Tint {
    ground: u32,
    ink: u32,
    ring: u32,
}

/// The tint of the profile `id`, which a guest and a private window, with no profile, do not have:
/// they get the canvas's grey.
fn tint(id: Option<u64>, cx: &App) -> Tint {
    let profile = id.and_then(|id| {
        app::directory(cx)
            .get(id)
            .map(|profile| (id, profile.color))
    });
    match profile {
        Some((id, color)) => {
            let ground =
                PROFILE_COLORS[color.map_or(id as usize, usize::from) % PROFILE_COLORS.len()];
            Tint {
                ground,
                ink: 0xFFFFFF,
                ring: ground,
            }
        }
        None => Tint {
            ground: 0xC3CAD2,
            ink: 0x15110C,
            ring: 0xA4B0BC,
        },
    }
}

/// The colour of the profile `id`, which a guest and a private window do not have.
pub(super) fn colour_of(id: Option<u64>, cx: &App) -> Option<u32> {
    let profile = app::directory(cx).get(id?)?;
    Some(
        PROFILE_COLORS
            [profile.color.map_or(profile.id as usize, usize::from) % PROFILE_COLORS.len()],
    )
}

/// The letters a profile's mark shows: the first of its first and of its last word, or the one of
/// a name of one word.
pub(crate) fn initials(name: &str) -> String {
    let mut words = name
        .split_whitespace()
        .filter_map(|word| word.chars().find(|letter| letter.is_alphanumeric()));
    let first = words.next();
    match (first, words.next_back()) {
        (Some(first), Some(last)) => format!("{first}{last}").to_uppercase(),
        (Some(first), None) => first.to_uppercase().collect(),
        _ => "?".into(),
    }
}

/// The mark of a profile, `size` across with its initials `text` high: the picture it has, or its
/// colour with the letters of its name on it.
pub(crate) fn profile_avatar(size: f32, text: f32, id: Option<u64>, name: &str, cx: &App) -> Div {
    let picture = id
        .and_then(|id| app::directory(cx).get(id))
        .and_then(|profile| profile.picture.as_deref())
        .and_then(picture_image);
    let mark = div().flex_none().size(px(size)).rounded_full();
    if let Some(picture) = picture {
        return mark
            .overflow_hidden()
            .child(img(picture).size(px(size)).rounded_full());
    }
    let tint = tint(id, cx);
    mark.flex()
        .items_center()
        .justify_center()
        .bg(rgb(tint.ground))
        .text_color(rgb(tint.ink))
        .text_size(px(text))
        .line_height(px(text))
        .font_weight(FontWeight::BOLD)
        .child(initials(name))
}

/// How wide the ring is that the profile's button puts round its mark, in the profile's colour, and
/// how wide the pale one beyond it is.
const RING: f32 = 2.;
const HALO: f32 = 2.;

/// How across the mark of the profile's button is with its ring and the pale one round it, given
/// the mark's own size: what the button has to leave room for.
pub(crate) const fn ringed_size(mark: f32) -> f32 {
    mark + 2. * (RING + HALO)
}

/// The ring the canvas puts round the mark of the profile's button: the profile's colour, `RING`
/// wide, and a pale one `HALO` wider still. The pale one is painted first, as a list of shadows
/// has its first on top.
pub(crate) fn ringed(mark: Div, id: Option<u64>, cx: &App) -> Div {
    let ring = |color: Rgba, spread: f32| BoxShadow {
        color: color.into(),
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: px(spread),
    };
    mark.shadow(vec![
        ring(rgba(0xFFFFFFE6), RING + HALO),
        ring(rgba((tint(id, cx).ring << 8) | 0xFF), RING),
    ])
}

#[cfg(test)]
mod tests {
    use super::{HALO, RING, initials, ringed_size};

    #[test]
    fn the_ring_and_the_pale_one_beyond_it_add_their_width_to_both_sides_of_the_mark() {
        assert_eq!(ringed_size(24.), 24. + 2. * (RING + HALO));
        assert_eq!(ringed_size(0.), 2. * (RING + HALO));
    }

    #[test]
    fn a_mark_shows_the_first_and_the_last_letter_of_a_name() {
        assert_eq!(initials("Hana Seo"), "HS");
        assert_eq!(initials("hana at studio"), "HS");
        assert_eq!(initials("Guest"), "G");
        assert_eq!(initials("  서하나  "), "서");
        assert_eq!(initials("(Work) — Studio"), "WS");
        assert_eq!(initials(""), "?");
    }
}
