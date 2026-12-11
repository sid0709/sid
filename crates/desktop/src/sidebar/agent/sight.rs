//! What a run may take a picture of. Its page on screen, always. Out of sight, a run the person
//! started (in the panel or in Full Agent) also pictures its page while the page is parked beside
//! the window: there it is still laid out and painted (`Engine::prepare_background`), so Chromium
//! has a frame to capture. A page hidden outright presents no frame, and a capture of it would
//! wait for one, so it is refused at once. Background and scheduled runs read their pages as maps
//! and take no picture out of sight.
//!
//! Before 1.27.5 a run took no picture whenever its page was off screen. A Full Agent mission,
//! whose page is never on screen while Full Agent is shown, saw only the page map at each look,
//! in `hybrid` mode too.

/// Whether a run may take a picture of its page: `on_screen` when the window shows it,
/// `sees_parked` for a run the person started, `parked` when the page is parked.
pub(super) fn may_picture(on_screen: bool, sees_parked: bool, parked: bool) -> bool {
    on_screen || (sees_parked && parked)
}

#[cfg(test)]
mod tests {
    use super::may_picture;

    #[test]
    fn a_run_the_person_started_pictures_its_parked_page() {
        assert!(may_picture(false, true, true));
    }

    #[test]
    fn a_page_on_screen_is_pictured_for_every_run() {
        assert!(may_picture(true, true, false));
        assert!(may_picture(true, false, false));
    }

    #[test]
    fn a_hidden_page_and_a_background_run_take_no_picture_out_of_sight() {
        assert!(!may_picture(false, true, false));
        assert!(!may_picture(false, false, true));
        assert!(!may_picture(false, false, false));
    }
}
