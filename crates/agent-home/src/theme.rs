//! Full Agent's colours, light and dark: the design tokens of the theme the window is in (cream and ink), on the
//! ground the window has, the colour of its space. Blue is for what Sid is using, green for done and amber for what
//! waits on the person's leave.

use design_tokens::Tokens;
use gpui::Rgba;

#[derive(Clone, Copy)]
pub(crate) struct SfTheme {
    pub dark: bool,
    /// The tokens of the theme.
    pub t: Tokens,
    /// The window's ground: the colour of its space.
    pub bg: Rgba,
    /// A card on the ground.
    pub card: Rgba,
    pub ink: Rgba,
    pub ink2: Rgba,
    pub ink3: Rgba,
    pub hair: Rgba,
    pub hair2: Rgba,
    /// The wire of what was used.
    pub wire: Rgba,
    pub ok: Rgba,
}

impl SfTheme {
    /// The theme `dark` or not, on `ground`.
    pub(crate) fn new(dark: bool, ground: Rgba) -> Self {
        let t = Tokens::of(dark);
        Self {
            dark,
            t,
            bg: ground,
            card: t.card,
            ink: t.ink,
            ink2: t.ink_secondary,
            ink3: t.ink_tertiary,
            hair: t.hairline,
            hair2: t.hairline_strong,
            wire: Rgba {
                a: 0.6,
                ..t.success_dot
            },
            ok: t.success,
        }
    }
}
