//! The person in the top bar: the profile of the window Full Agent is shown in. Its mark is the
//! picture of the account the profile signed in with, else its initials on the profile's color,
//! and its name sits beside the mark when the bar has room. A click opens the profile's menu.

use std::sync::Arc;

use gpui::{
    Context, FontWeight, IntoElement, RenderImage, SharedString, div, img, prelude::*, px, rgb,
};

use design_tokens::radius;

use crate::{AgentHome, theme::SfTheme};

/// The window's profile, as the top bar shows it.
#[derive(Clone)]
pub struct ProfileBadge {
    pub name: SharedString,
    /// The profile's color, as `0xRRGGBB`.
    pub color: u32,
    /// The picture of the account the profile signed in with, when it has one.
    pub picture: Option<Arc<RenderImage>>,
}

/// What the mark shows.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Face {
    Picture,
    /// The initials, on the profile's color.
    Letters(String),
    /// The profile's color alone: its name has no letter to take.
    Plain,
}

impl ProfileBadge {
    pub(crate) fn face(&self) -> Face {
        if self.picture.is_some() {
            return Face::Picture;
        }
        let letters = initials(&self.name);
        if letters.is_empty() {
            Face::Plain
        } else {
            Face::Letters(letters)
        }
    }
}

/// Up to two letters for a name: the first letter or digit of each of its first two words, in
/// capitals ("Alex Kim" is "AK", "robin" is "R").
pub(crate) fn initials(name: &str) -> String {
    name.split_whitespace()
        .filter_map(|word| word.chars().find(|c| c.is_alphanumeric()))
        .take(2)
        .flat_map(char::to_uppercase)
        .collect()
}

/// The badge at the end of the top bar, with the profile's name when `named`.
pub(crate) fn render(
    profile: &ProfileBadge,
    named: bool,
    theme: SfTheme,
    cx: &Context<AgentHome>,
) -> impl IntoElement {
    let size = if named { 28.0 } else { 34.0 };
    div()
        .id("profile-badge")
        .h(px(if named { 36.0 } else { 34.0 }))
        .min_w_0()
        .flex()
        .items_center()
        .gap(px(8.0))
        .cursor_pointer()
        // With the name beside it the badge is a button like the others; the mark alone is a disc.
        .when(!named, |badge| badge.rounded_full())
        .when(named, |badge| {
            badge
                .rounded(radius::button(36.))
                .pl(px(4.0))
                .pr(px(12.0))
                .bg(theme.card)
                .border_1()
                .border_color(theme.t.hairline_card)
                .hover(move |style| style.bg(theme.hair))
        })
        .child(mark(profile, size, theme))
        .when(named, |badge| {
            badge.child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(12.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.ink)
                    .child(profile.name.clone()),
            )
        })
        .on_click(cx.listener(|home, _, window, cx| home.request_profile_menu(window, cx)))
}

fn mark(profile: &ProfileBadge, size: f32, theme: SfTheme) -> impl IntoElement {
    let disc = div()
        .flex_none()
        .size(px(size))
        .rounded_full()
        .overflow_hidden()
        .border_1()
        .border_color(theme.t.hairline_card);
    match (profile.face(), &profile.picture) {
        (Face::Picture, Some(picture)) => {
            disc.child(img(picture.clone()).size(px(size)).rounded_full())
        }
        (face, _) => disc
            .flex()
            .items_center()
            .justify_center()
            .bg(rgb(profile.color))
            .font_weight(FontWeight::SEMIBOLD)
            .text_size(px((size * 0.36).round()))
            .text_color(rgb(0xffffff))
            .when_some(
                match face {
                    Face::Letters(letters) => Some(letters),
                    _ => None,
                },
                |disc, letters| disc.child(letters),
            ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn badge(name: &str, picture: bool) -> ProfileBadge {
        let picture = picture.then(|| {
            let pixel = image::RgbaImage::from_pixel(1, 1, image::Rgba([10, 20, 30, 255]));
            Arc::new(RenderImage::new([image::Frame::new(pixel)]))
        });
        ProfileBadge {
            name: name.to_owned().into(),
            color: 0x4285f4,
            picture,
        }
    }

    #[test]
    fn a_name_gives_the_first_letters_of_its_first_two_words() {
        assert_eq!(initials("Alex Kim"), "AK");
        assert_eq!(initials("robin"), "R");
        assert_eq!(initials("  ada   lovelace byron "), "AL");
        assert_eq!(initials("홍길동"), "홍");
        assert_eq!(initials("Person 2"), "P2");
        assert_eq!(initials("(work) account"), "WA");
        assert_eq!(initials("   "), "");
    }

    #[test]
    fn the_account_picture_is_shown_when_there_is_one_and_else_the_initials() {
        assert_eq!(badge("Alex Kim", true).face(), Face::Picture);
        assert_eq!(badge("Alex Kim", false).face(), Face::Letters("AK".into()));
        assert_eq!(badge(" - ", false).face(), Face::Plain);
    }
}
