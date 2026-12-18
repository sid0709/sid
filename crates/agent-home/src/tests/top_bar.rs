//! The rows at the top are the window's title bar wherever nothing on them is to be pressed for itself.

use std::{cell::Cell, rc::Rc};

use gpui::TestAppContext;

use super::Stage;

#[gpui::test]
fn the_top_rows_move_the_window_by_their_empty_places(app: &mut TestAppContext) {
    let mut stage = Stage::open(app);
    let presses = Rc::new(Cell::new(0));
    let counted = presses.clone();
    stage.home.update(stage.cx, |home, _| {
        home.moves_window(move |_, _, _| counted.set(counted.get() + 1));
    });
    for place in ["fa-drag-name", "fa-drag-left", "fa-drag-right"] {
        let before = presses.get();
        stage.click(place);
        assert_eq!(
            presses.get(),
            before + 1,
            "a press on {place} moves the window"
        );
    }
    // What is pressed for itself takes the window nowhere.
    for button in ["fa-new-mission", "fa-to-browser"] {
        stage.click(button);
    }
    assert_eq!(presses.get(), 3);
}
