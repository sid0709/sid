//! The profile as the canvas draws it: a round mark with the profile's initials on its colour, or
//! the picture of the account the profile signed in with. No ring goes round it.

use gpui::{App, Div, FontWeight, div, img, prelude::*, px, rgb};

use super::profile::{PROFILE_COLORS, picture_image};
use crate::app;

/// The colours of a profile's mark: its ground, and the ink of its initials.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Tint {
    ground: u32,
    ink: u32,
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
            }
        }
        None => Tint {
            ground: 0xC3CAD2,
            ink: 0x15110C,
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

#[cfg(test)]
mod tests {
    use super::initials;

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
