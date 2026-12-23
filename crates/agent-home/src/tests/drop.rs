//! Files dropped on the agent's panel go into its composer. Those dropped anywhere else on Full Agent go on to the window
//! around it, which opens them in tabs (`crates/desktop`'s `window/view.rs`): nothing else Full Agent draws keeps a drop for
//! itself.

use std::{cell::Cell, rc::Rc};

use gpui::{
    AppContext as _, Context, Entity, ExternalPaths, FileDropEvent, Focusable as _, IntoElement,
    Render, TestAppContext, VisualTestContext, Window, div, point, prelude::*, px,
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
fn files_dropped_on_the_panel_are_for_the_composer_and_others_reach_the_window(app: &mut TestAppContext) {
    app.update(crate::install_keymap);
    let drops = Rc::new(Cell::new(0));
    let counted = drops.clone();
    let (around, cx) = app.add_window_view(move |_, cx| Around {
        home: cx.new(AgentHome::new),
        drops: counted,
    });
    cx.run_until_parked();
    let home = around.read_with(cx, |around, _| around.home.clone());
    let place = |cx: &mut VisualTestContext, name: &'static str| {
        let bounds = cx.debug_bounds(name);
        bounds.unwrap_or_else(|| panic!("{name} is drawn")).center()
    };
    let drop = |cx: &mut VisualTestContext, position| {
        cx.simulate_event(FileDropEvent::Entered {
            position,
            paths: ExternalPaths::default(),
        });
        cx.simulate_event(FileDropEvent::Submit { position });
        cx.run_until_parked();
    };
    let mut others = vec![point(px(400.), px(400.))];
    for name in ["fa-drag-left", "fa-to-browser", "fa-new-mission"] {
        others.push(place(cx, name));
    }
    for (count, &position) in others.iter().enumerate() {
        drop(cx, position);
        assert_eq!(
            drops.get(),
            count + 1,
            "a drop at {position:?} reached the window"
        );
    }
    // The conversation and the composer: the files are for Sid, and the person goes on to write.
    for name in ["fa-chat", "fa-send"] {
        cx.update(|window, _| window.blur());
        let position = place(cx, name);
        drop(cx, position);
        assert_eq!(drops.get(), others.len(), "{name} keeps its drop");
        let written = home.read_with(cx, |home, cx| home.prompt.read(cx).focus_handle(cx));
        assert!(cx.update(|window, _| written.is_focused(window)));
    }
}
