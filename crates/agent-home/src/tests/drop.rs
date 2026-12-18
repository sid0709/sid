//! Files dropped anywhere on Full Agent go on to the window around it, which opens them in tabs (`crates/desktop`'s
//! `window/view.rs`): nothing Full Agent draws keeps a drop for itself.

use std::{cell::Cell, rc::Rc};

use gpui::{
    AppContext as _, Context, Entity, ExternalPaths, FileDropEvent, IntoElement, Render,
    TestAppContext, Window, div, point, prelude::*, px,
};

use crate::AgentHome;

/// The window around Full Agent, which counts the drops that reach it.
struct Around {
    home: Entity<AgentHome>,
    drops: Rc<Cell<usize>>,
}

impl Render for Around {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let drops = self.drops.clone();
        div()
            .size_full()
            .on_drop(move |_: &ExternalPaths, _, _| drops.set(drops.get() + 1))
            .child(self.home.clone())
    }
}

#[gpui::test]
fn files_dropped_on_full_agent_reach_the_window(app: &mut TestAppContext) {
    app.update(crate::install_keymap);
    let drops = Rc::new(Cell::new(0));
    let counted = drops.clone();
    let (around, cx) = app.add_window_view(move |_, cx| Around {
        home: cx.new(AgentHome::new),
        drops: counted,
    });
    let home = around.read_with(cx, |around, _| around.home.clone());
    home.update(cx, |home, cx| home.toggle_calm(cx));
    cx.run_until_parked();
    let mut places = vec![point(px(400.), px(400.))];
    for name in ["fa-drag-left", "fa-to-browser", "fa-today", "fa-send"] {
        let bounds = cx.debug_bounds(name);
        places.push(bounds.unwrap_or_else(|| panic!("{name} is drawn")).center());
    }
    for (count, &position) in places.iter().enumerate() {
        cx.simulate_event(FileDropEvent::Entered {
            position,
            paths: ExternalPaths::default(),
        });
        cx.simulate_event(FileDropEvent::Submit { position });
        cx.run_until_parked();
        assert_eq!(
            drops.get(),
            count + 1,
            "a drop at {position:?} reached the window"
        );
    }
}
