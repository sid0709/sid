//! How large a picture is shown and which part of it is in view: as large as fits, or enlarged about the place the pointer
//! is at, and never moved so far that there is nothing of it to see.

/// How much larger than it is a picture can be shown, at the least: a small one more than that, to eight times what fits.
const MOST: f32 = 8.;
/// The room around a picture that is shown whole.
const AROUND: f32 = 24.;

type Place = (f32, f32);

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Frame {
    /// The picture's own size.
    picture: Place,
    /// The left, the top, the width and the height it is shown in.
    stage: (f32, f32, f32, f32),
    /// Points to a pixel of the picture. None: as much as shows all of it.
    zoom: Option<f32>,
    /// How far the picture's middle is from the stage's.
    off: Place,
}

impl Frame {
    pub(super) fn new(picture: Place) -> Self {
        Self {
            picture,
            stage: (0., 0., 1., 1.),
            zoom: None,
            off: (0., 0.),
        }
    }

    /// The window has this room for it now.
    pub(super) fn stand_in(&mut self, stage: (f32, f32, f32, f32)) {
        self.stage = stage;
        self.hold();
    }

    /// What shows all of the picture, which is never made larger than it is for that.
    fn fit(&self) -> f32 {
        let room = |side: f32| (side - 2. * AROUND).max(1.);
        (room(self.stage.2) / self.picture.0)
            .min(room(self.stage.3) / self.picture.1)
            .min(1.)
    }

    pub(super) fn zoom(&self) -> f32 {
        self.zoom.unwrap_or_else(|| self.fit())
    }

    pub(super) fn is_whole(&self) -> bool {
        self.zoom.is_none()
    }

    /// The left, the top, the width and the height of the picture, in the stage.
    pub(super) fn shown(&self) -> (f32, f32, f32, f32) {
        let zoom = self.zoom();
        let (width, height) = (self.picture.0 * zoom, self.picture.1 * zoom);
        (
            (self.stage.2 - width) / 2. + self.off.0,
            (self.stage.3 - height) / 2. + self.off.1,
            width,
            height,
        )
    }

    /// Whether this place of the window is on the picture.
    pub(super) fn holds(&self, at: Place) -> bool {
        let (left, top, width, height) = self.shown();
        let (x, y) = (at.0 - self.stage.0 - left, at.1 - self.stage.1 - top);
        (0. ..width).contains(&x) && (0. ..height).contains(&y)
    }

    /// Whether some of it is out of sight, so that it can be moved.
    pub(super) fn moves(&self) -> bool {
        let (_, _, width, height) = self.shown();
        width > self.stage.2 + 0.5 || height > self.stage.3 + 0.5
    }

    /// Makes it `times` as large. What is at the place `about` of the window stays there; none: the middle does.
    pub(super) fn enlarge(&mut self, times: f32, about: Option<Place>) {
        let (before, fit) = (self.zoom(), self.fit());
        let zoom = (before * times).clamp(fit, MOST.max(fit * MOST));
        let middle = (
            self.stage.0 + self.stage.2 / 2.,
            self.stage.1 + self.stage.3 / 2.,
        );
        let about = about.unwrap_or(middle);
        let by = zoom / before;
        let keep = |about: f32, middle: f32, off: f32| {
            let from = about - middle;
            from - (from - off) * by
        };
        self.off = (
            keep(about.0, middle.0, self.off.0),
            keep(about.1, middle.1, self.off.1),
        );
        self.zoom = (zoom > fit * 1.0001).then_some(zoom);
        self.hold();
    }

    pub(super) fn show_whole(&mut self) {
        self.zoom = None;
        self.hold();
    }

    pub(super) fn push(&mut self, by: Place) {
        self.off = (self.off.0 + by.0, self.off.1 + by.1);
        self.hold();
    }

    /// A side that has room is in the middle, and one that has none leaves no gap at its edges.
    fn hold(&mut self) {
        let zoom = self.zoom();
        let within = |picture: f32, stage: f32, off: f32| {
            let past = ((picture * zoom - stage) / 2.).max(0.);
            off.clamp(-past, past)
        };
        self.off = (
            within(self.picture.0, self.stage.2, self.off.0),
            within(self.picture.1, self.stage.3, self.off.1),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(picture: Place) -> Frame {
        let mut frame = Frame::new(picture);
        frame.stand_in((0., 50., 1048., 548.));
        frame
    }

    #[test]
    fn a_picture_is_shown_whole_and_never_larger_than_it_is() {
        assert_eq!(frame((2000., 1000.)).shown(), (24., 24., 1000., 500.));
        assert_eq!(frame((100., 50.)).shown(), (474., 249., 100., 50.));
        assert!(!frame((2000., 1000.)).moves());
    }

    #[test]
    fn what_is_under_the_pointer_stays_there_as_it_grows() {
        let mut frame = frame((2000., 1000.));
        let at = (700., 300.);
        let spot = |frame: &Frame| {
            let (left, top, ..) = frame.shown();
            let zoom = frame.zoom();
            ((at.0 - left) / zoom, (at.1 - 50. - top) / zoom)
        };
        let before = spot(&frame);
        for _ in 0..4 {
            frame.enlarge(1.4, Some(at));
            let now = spot(&frame);
            assert!((now.0 - before.0).abs() < 0.1 && (now.1 - before.1).abs() < 0.1);
        }
        assert!(frame.moves());
    }

    #[test]
    fn it_goes_no_smaller_than_whole_and_no_larger_than_its_most() {
        let mut frame = frame((2000., 1000.));
        frame.enlarge(3., Some((900., 500.)));
        assert!(!frame.is_whole());
        frame.enlarge(0.01, Some((10., 60.)));
        assert!(frame.is_whole());
        assert_eq!(frame.shown(), (24., 24., 1000., 500.));
        frame.enlarge(1000., None);
        assert_eq!(frame.zoom(), 8.);
    }

    #[test]
    fn it_is_moved_as_far_as_its_edges() {
        let mut frame = frame((2000., 1000.));
        frame.push((50., 50.));
        assert_eq!(frame.shown().0, 24., "all of it is in view");
        frame.enlarge(2., None);
        assert_eq!(frame.shown(), (-476., -226., 2000., 1000.));
        frame.push((30., -20.));
        assert_eq!(frame.shown(), (-446., -246., 2000., 1000.));
        frame.push((9000., -9000.));
        assert_eq!(frame.shown(), (0., -452., 2000., 1000.));
        // A window made larger shows no gap beside it.
        frame.stand_in((0., 50., 1500., 548.));
        assert_eq!(frame.shown().0, 0.);
    }

    #[test]
    fn a_place_is_on_the_picture_or_beside_it() {
        let frame = frame((2000., 1000.));
        assert!(frame.holds((30., 80.)));
        assert!(!frame.holds((10., 80.)));
        assert!(!frame.holds((30., 60.)));
    }
}
