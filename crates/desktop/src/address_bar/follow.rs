//! Keeping the caret of a narrow field in view. The text slides left only as far as the caret
//! needs, and slides back when there is room again, as the field of a name in a sidebar row needs
//! and the wide fields of the address and the search do not.

/// Room kept after the caret, so that it is not on the very edge of the field.
const AFTER_CARET: f32 = 3.;

/// How far the text of a field `width` wide has slid left, given how far it had (`slid`), where the
/// caret is in the text (`caret`) and how long the text is (`text`), all in pixels. The text does
/// not move while the caret is in view; it never slides past its own start, nor further than its
/// end needs.
pub(super) fn follow(slid: f32, caret: f32, text: f32, width: f32) -> f32 {
    let reach = caret + AFTER_CARET;
    let slid = if caret < slid {
        caret
    } else if reach > slid + width {
        reach - width
    } else {
        slid
    };
    slid.min(text + AFTER_CARET - width).max(0.)
}

#[cfg(test)]
mod tests {
    use super::follow;

    #[test]
    fn the_text_stays_while_the_caret_is_in_view() {
        assert_eq!(follow(0., 40., 90., 100.), 0.);
        assert_eq!(follow(20., 60., 200., 100.), 20.);
        assert_eq!(
            follow(20., 117., 200., 100.),
            20.,
            "at the very edge it still fits"
        );
    }

    #[test]
    fn the_text_slides_left_just_as_far_as_the_caret_needs() {
        // A caret past the edge comes to the edge, with its room after it.
        assert_eq!(follow(0., 130., 130., 100.), 33.);
        // And one more letter slides it by that letter.
        assert_eq!(follow(33., 137., 137., 100.), 40.);
    }

    #[test]
    fn the_text_slides_back_when_the_caret_goes_before_what_is_shown() {
        assert_eq!(follow(33., 10., 130., 100.), 10.);
        assert_eq!(follow(33., 0., 130., 100.), 0.);
    }

    #[test]
    fn a_text_that_fits_again_is_shown_from_its_start() {
        // After most of a long name is deleted.
        assert_eq!(follow(33., 20., 20., 100.), 0.);
        assert_eq!(follow(5., 0., 0., 100.), 0.);
    }

    #[test]
    fn the_text_never_slides_past_its_end() {
        // A caret left in the middle of text that has become shorter.
        assert_eq!(follow(80., 90., 105., 100.), 8.);
    }
}
