use gpui::{Window, WindowAppearance};

pub(crate) fn system_is_light(window: &Window) -> bool {
    matches!(
        window.appearance(),
        WindowAppearance::Light | WindowAppearance::VibrantLight
    )
}
