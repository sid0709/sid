//! A window for the tests of the panel's parts: it draws one part, as wide as the test says, and keeps which of the
//! part's buttons were pressed.

use gpui::{
    AnyElement, Bounds, Context, Entity, Modifiers, Pixels, Render, TestAppContext,
    VisualTestContext, Window, div, prelude::*, px,
};

type Part<P> = Box<dyn Fn(&mut Window, &mut Context<Stage<P>>) -> AnyElement>;

/// The view a part is drawn in, as the browser's window is for the panel.
pub(in crate::sidebar) struct Stage<P: 'static> {
    width: f32,
    part: Part<P>,
    /// What was pressed, the first first.
    pub(in crate::sidebar) pressed: Vec<P>,
}

impl<P> Render for Stage<P> {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let part = (self.part)(window, cx);
        div()
            .relative()
            .w(px(self.width))
            .flex()
            .flex_col()
            .text_size(px(13.))
            .line_height(px(17.))
            .child(part)
    }
}

/// A window with `part` in it, `width` wide.
pub(in crate::sidebar) fn staged<P: 'static>(
    app: &mut TestAppContext,
    width: f32,
    part: impl Fn(&mut Window, &mut Context<Stage<P>>) -> AnyElement + 'static,
) -> (Entity<Stage<P>>, &mut VisualTestContext) {
    let (stage, cx) = app.add_window_view(move |_, _| Stage {
        width,
        part: Box::new(part),
        pressed: Vec::new(),
    });
    cx.run_until_parked();
    (stage, cx)
}

/// Where the piece named `name` was drawn.
pub(in crate::sidebar) fn place(cx: &mut VisualTestContext, name: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(name)
        .unwrap_or_else(|| panic!("nothing named {name} is drawn"))
}

/// The left, the top, the width and the height of the piece named `name`.
pub(in crate::sidebar) fn measured(cx: &mut VisualTestContext, name: &'static str) -> [f32; 4] {
    let at = place(cx, name);
    [at.origin.x, at.origin.y, at.size.width, at.size.height].map(f32::from)
}

/// Presses the piece named `name` in its middle.
pub(in crate::sidebar) fn press(cx: &mut VisualTestContext, name: &'static str) {
    let middle = place(cx, name).center();
    cx.simulate_click(middle, Modifiers::none());
    cx.run_until_parked();
}
