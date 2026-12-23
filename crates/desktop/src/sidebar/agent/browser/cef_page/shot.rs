//! A picture of the run's page to keep as a file (`Page::shot`): a part of it whether it shows or not, or the page as a PDF.

use std::time::Duration;

use base64::{Engine as _, engine::general_purpose::STANDARD};
use engine_cef::PageRequest;
use serde_json::Value;
use sid_harness::browse::{PageError, PageId, Shot};

use super::{super::Event, CefPage, failed};

/// The most pixels of the screen a picture is long. A graphics processor draws no surface past it: a longer picture shows its
/// start again, or nothing.
const LONGEST: f64 = 16_384.;
/// How long a picture of a long page, or its PDF, may take: the whole page is laid out and drawn for it.
const KEEP_WAIT: Duration = Duration::from_secs(30);

impl CefPage {
    pub(super) fn keep(&self, shot: Shot) -> Result<Vec<u8>, PageError> {
        let request = match shot {
            Shot::Part { x, y, w, h } => {
                let sizes = self
                    .ask(PageId::Run, PageRequest::LayoutMetrics)
                    .map_err(failed)?;
                part(&sizes, [x, y, w, h])
            }
            Shot::Print => PageRequest::Print,
        };
        let drawn = self
            .call_for(|reply| Event::Page(request, reply), KEEP_WAIT)
            .map_err(failed)?;
        drawn["data"]
            .as_str()
            .filter(|data| !data.is_empty())
            .and_then(|data| STANDARD.decode(data).ok())
            .ok_or_else(|| PageError::new("Chromium returned nothing to keep."))
    }
}

/// The request for a part of the page given in CSS pixels. DevTools takes the browser's own pixels, which are more of them on a
/// page that is zoomed in, and draws the screen's, which are two for one on most Macs: a part that would be longer than a
/// surface can be is drawn smaller, whole.
fn part(sizes: &Value, place: [f64; 4]) -> PageRequest {
    let over = |value: Option<f64>, otherwise: f64| value.filter(|value| value.is_finite() && *value > 0.).unwrap_or(otherwise);
    let zoom = over(sizes["cssVisualViewport"]["zoom"].as_f64(), 1.);
    // The page's size comes twice, in the screen's pixels and in CSS ones. When it does not, the screen may be the denser kind.
    let size = |name: &str| sizes[name]["width"].as_f64();
    let dense = over(size("contentSize").zip(size("cssContentSize")).map(|(screen, css)| screen / css), 2. * zoom);
    let [x, y, width, height] = place.map(|value| value * zoom);
    let longest = place[2].max(place[3]) * dense;
    PageRequest::Part { x, y, width, height, scale: (LONGEST / longest).min(1.) }
}

#[cfg(test)]
mod tests {
    use engine_cef::PageRequest;
    use serde_json::{Value, json};

    use super::{LONGEST, part};

    fn asked(sizes: Value, place: [f64; 4]) -> [f64; 5] {
        let PageRequest::Part { x, y, width, height, scale } = part(&sizes, place) else {
            panic!("a part is asked for as a part");
        };
        [x, y, width, height, scale]
    }

    fn sizes(zoom: f64, dense: f64) -> Value {
        json!({"cssVisualViewport": {"zoom": zoom}, "contentSize": {"width": 1000. * dense}, "cssContentSize": {"width": 1000.}})
    }

    #[test]
    fn a_part_is_asked_for_in_the_browsers_pixels() {
        assert_eq!(asked(sizes(1., 2.), [10., 900., 300., 200.]), [10., 900., 300., 200., 1.]);
        assert_eq!(asked(sizes(1.5, 3.), [10., 900., 300., 200.]), [15., 1350., 450., 300., 1.]);
    }

    #[test]
    fn a_part_longer_than_a_surface_is_drawn_smaller_and_whole() {
        // On a screen of one pixel for one, this page fits; on one of two for one, it is drawn at half its size.
        assert_eq!(asked(sizes(1., 1.), [0., 0., 1000., LONGEST])[4], 1.);
        assert_eq!(asked(sizes(1., 2.), [0., 0., 1000., LONGEST]), [0., 0., 1000., LONGEST, 0.5]);
        assert_eq!(asked(sizes(1., 2.), [0., 0., LONGEST * 2., 100.])[4], 0.25, "a wide one too");
        // Sizes that did not come are taken to be of the denser screen.
        assert_eq!(asked(json!({}), [0., 0., 1000., LONGEST])[4], 0.5);
    }
}
