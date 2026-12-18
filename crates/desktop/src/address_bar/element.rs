use super::{AddressBar, follow::follow};
use gpui::{
    App, Bounds, Context, CursorStyle, ElementId, ElementInputHandler, Entity, GlobalElementId,
    MouseButton, PaintQuad, Pixels, ShapedLine, Style, Styled, TextRun, UnderlineStyle, Window,
    div, fill, point, prelude::*, px, relative, rgba, size,
};

struct AddressElement {
    input: Entity<AddressBar>,
}

struct AddressPaint {
    line: ShapedLine,
    cursor: Option<PaintQuad>,
    selection: Option<PaintQuad>,
    /// How far the text is drawn to the left of the field's edge.
    slid: Pixels,
}

impl gpui::IntoElement for AddressElement {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl gpui::Element for AddressElement {
    type RequestLayoutState = ();
    type PrepaintState = AddressPaint;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (gpui::LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = window.line_height().into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> AddressPaint {
        let input = self.input.read(cx);
        let style = window.text_style();
        let (display, color) = if input.content.is_empty() {
            (
                input.placeholder.clone(),
                gpui::Hsla {
                    a: input.placeholder_strength,
                    ..style.color
                },
            )
        } else {
            (input.drawn(), style.color)
        };
        let base = TextRun {
            len: display.len(),
            font: style.font(),
            color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let runs = if let Some(marked) = input
            .marked_range
            .as_ref()
            .map(|marked| input.drawn_offset(marked.start)..input.drawn_offset(marked.end))
        {
            vec![
                TextRun {
                    len: marked.start,
                    ..base.clone()
                },
                TextRun {
                    len: marked.end.saturating_sub(marked.start),
                    underline: Some(UnderlineStyle {
                        color: Some(base.color),
                        thickness: px(1.0),
                        wavy: false,
                    }),
                    ..base.clone()
                },
                TextRun {
                    len: display.len().saturating_sub(marked.end),
                    ..base
                },
            ]
            .into_iter()
            .filter(|run| run.len > 0)
            .collect()
        } else {
            vec![base]
        };
        let font_size = style.font_size.to_pixels(window.rem_size());
        let line = window
            .text_system()
            .shape_line(display, font_size, &runs, None);
        let caret = line.x_for_index(input.drawn_offset(input.cursor_offset()));
        let slid = if input.follows_caret {
            px(follow(
                f32::from(input.slid),
                f32::from(caret),
                f32::from(line.width),
                f32::from(bounds.size.width),
            ))
        } else {
            px(0.)
        };
        let cursor_x = caret - slid;
        let (selection, cursor) = if input.selected_range.is_empty() {
            (
                None,
                Some(fill(
                    Bounds::new(
                        point(bounds.left() + cursor_x, bounds.top()),
                        size(px(1.5), bounds.size.height),
                    ),
                    gpui::rgb(crate::lively::ACCENT),
                )),
            )
        } else {
            (
                Some(fill(
                    Bounds::from_corners(
                        point(
                            bounds.left() - slid
                                + line.x_for_index(input.drawn_offset(input.selected_range.start)),
                            bounds.top(),
                        ),
                        point(
                            bounds.left() - slid
                                + line.x_for_index(input.drawn_offset(input.selected_range.end)),
                            bounds.bottom(),
                        ),
                    ),
                    rgba(0x3d6cf540),
                )),
                None,
            )
        };
        AddressPaint {
            line,
            cursor,
            selection,
            slid,
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        prepaint: &mut AddressPaint,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus_handle = self.input.read(cx).focus_handle.clone();
        window.handle_input(
            &focus_handle,
            ElementInputHandler::new(bounds, self.input.clone()),
            cx,
        );
        if focus_handle.is_focused(window)
            && let Some(selection) = prepaint.selection.take()
        {
            window.paint_quad(selection);
        }
        prepaint
            .line
            .paint(
                point(bounds.origin.x - prepaint.slid, bounds.origin.y),
                window.line_height(),
                window,
                cx,
            )
            .ok();
        if focus_handle.is_focused(window)
            && let Some(cursor) = prepaint.cursor.take()
        {
            window.paint_quad(cursor);
        }
        self.input.update(cx, |input, _| {
            input.last_layout = Some(prepaint.line.clone());
            input.last_bounds = Some(bounds);
            input.slid = prepaint.slid;
        });
    }
}

impl gpui::Render for AddressBar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl gpui::IntoElement {
        let field = div()
            .flex()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .track_focus(&self.focus_handle)
            .cursor(CursorStyle::IBeam)
            .on_action(cx.listener(Self::backspace))
            .on_action(cx.listener(Self::delete))
            .on_action(cx.listener(Self::left))
            .on_action(cx.listener(Self::right))
            .on_action(cx.listener(Self::select_left))
            .on_action(cx.listener(Self::select_right))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(Self::home))
            .on_action(cx.listener(Self::end))
            .on_action(cx.listener(Self::show_character_palette))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(Self::cut))
            .on_action(cx.listener(Self::copy))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up));
        if self.multiline.is_some() {
            return self.in_rows(field, cx);
        }
        field
            .key_context("AddressBar")
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .h(px(32.))
            .items_center()
            .child(AddressElement { input: cx.entity() })
    }
}
