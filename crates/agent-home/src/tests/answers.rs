//! Sid's words are drawn as the Markdown they are written in, and a link in them opens in the browser.

use gpui::{Bounds, Modifiers, Pixels, TestAppContext, point, px};
use sid_harness::mission::Change;

use super::Stage;
use crate::LiveRequest;

/// Where the words that begin with the link to `address` are drawn.
fn words_of(stage: &mut Stage, address: &str) -> Bounds<Pixels> {
    let name = format!("fa-link-{address}");
    stage.at(&name).unwrap_or_else(|| panic!("{name} is drawn"))
}

/// A click on the first letters of the words that begin with the link to `address`.
fn click_link(stage: &mut Stage, address: &str) {
    let start = words_of(stage, address).origin + point(px(4.), px(10.));
    stage.cx.simulate_click(start, Modifiers::none());
    stage.cx.run_until_parked();
}

fn opened(address: &str) -> LiveRequest {
    LiveRequest::OpenLink {
        address: address.into(),
    }
}

#[test]
fn a_link_in_sid_s_words_opens_in_the_browser_and_one_that_is_no_page_goes_nowhere() {
    let mut app = TestAppContext::single();
    let mut stage = Stage::open(&mut app);
    let key = stage.begin("Find me a keyboard");
    let done = Change::Finished {
        answered: true,
        text: "[AULA F75](https://www.amazon.com/dp/1) is **$66.99**.\n\n\
            - [Kisnt KN85](https://www.amazon.com/dp/2) is $48.99\n\n\
            | Name | Price |\n| - | - |\n| [AULA F108](https://www.amazon.com/dp/3) | $80.99 |\n\n\
            [Run it](javascript:alert(1)) now."
            .into(),
        sources: Vec::new(),
    };
    stage.run_says(key, done);
    stage.asked();
    // The answer's words keep the width they need: a short paragraph is one line, not a word on each.
    let paragraph = words_of(&mut stage, "https://www.amazon.com/dp/1");
    assert!(paragraph.size.height < px(30.), "{paragraph:?}");
    for address in [
        "https://www.amazon.com/dp/1",
        "https://www.amazon.com/dp/2",
        "https://www.amazon.com/dp/3",
    ] {
        click_link(&mut stage, address);
        assert_eq!(stage.asked(), [opened(address)]);
    }
    click_link(&mut stage, "javascript:alert(1)");
    assert_eq!(stage.asked(), []);
}
