//! An empty chat: what the panel is for, and ways to begin (`sent.rs` has what a press on one puts in the field).

use design_tokens::Tokens;
use gpui::{Context, Div, Focusable as _, FontWeight, Window, div, prelude::*, px};

use super::{
    super::{Sidebar, sent},
    parts::suggestion,
};
use crate::{chrome::KeepsPress, lively::Palette, locale::t, window::BrowserWindow};

impl Sidebar {
    pub(super) fn empty_chat(
        &self,
        flow: Div,
        browser: &BrowserWindow,
        palette: Palette,
        cx: &Context<BrowserWindow>,
    ) -> Div {
        begin(
            flow,
            browser.kind.is_private(),
            palette,
            cx,
            |browser: &mut BrowserWindow, words, window, cx| {
                let input = &browser.sidebar.input;
                input.update(cx, |input, cx| input.set_text(words, cx));
                window.focus(&input.read(cx).focus_handle(cx));
            },
        )
    }
}

/// What an empty chat says and offers, on its `flow`. `fill` puts what the pressed way holds in the field.
fn begin<V: 'static>(
    flow: Div,
    private: bool,
    palette: Palette,
    cx: &Context<V>,
    fill: impl Fn(&mut V, &'static str, &mut Window, &mut Context<V>) + Clone + 'static,
) -> Div {
    let tokens = Tokens::of(palette.dark);
    flow.child(
        div()
            .keeps_press()
            .flex()
            .flex_col()
            .gap(px(6.))
            .px(px(2.))
            .pt(px(6.))
            .pb(px(2.))
            .child(
                div()
                    .text_size(px(20.))
                    .line_height(px(28.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .debug_selector(|| "empty title".into())
                    .child(t("Ask about this tab, or hand me a task.")),
            )
            .child(
                div()
                    .text_size(px(13.))
                    .line_height(px(20.))
                    .text_color(tokens.ink_secondary)
                    .debug_selector(|| "empty words".into())
                    .child(t("Watch Sid work on the page and stop it anytime.")),
            ),
    )
    .child(
        div().flex().flex_col().gap(px(6.)).children(
            sent::suggestions(private)
                .into_iter()
                .enumerate()
                .map(|(index, way)| {
                    let fill = fill.clone();
                    suggestion(("sid-suggestion", index).into(), &way, palette)
                        .debug_selector(|| format!("way {}", way.glyph))
                        .on_click(cx.listener(move |view, _, window, cx| {
                            fill(view, way.fills, window, cx);
                        }))
                }),
        ),
    )
}

#[cfg(test)]
mod tests {
    use design_tokens::agent;
    use gpui::{Entity, TestAppContext, VisualTestContext};

    use super::{
        super::stage::{Stage, measured, press, staged},
        *,
    };
    use crate::{lively::LIGHT, locale::testing::drawn_in};

    /// An empty chat as wide as its flow is in a panel of `panel`, which keeps the words that went to the field.
    fn empty(
        app: &mut TestAppContext,
        panel: f32,
        private: bool,
    ) -> (Entity<Stage<&'static str>>, &mut VisualTestContext) {
        let width = panel - 2. * f32::from(agent::FLOW_PAD_X);
        staged(app, width, move |_, cx| {
            let flow = div().flex().flex_col().gap(agent::FLOW_GAP);
            let keep = |stage: &mut Stage<&'static str>,
                        words,
                        _: &mut Window,
                        _: &mut Context<_>| { stage.pressed.push(words) };
            begin(flow, private, LIGHT, cx, keep).into_any_element()
        })
    }

    #[test]
    fn an_empty_chat_has_the_measures_of_the_canvas() {
        // Every letter of a test is as wide as every other, and wider than the font's: the panel is wide enough here
        // for the title to stand on one line, as it does in a panel of 400 in the font.
        let mut app = TestAppContext::single();
        let (_, cx) = empty(&mut app, 600., false);
        assert_eq!(measured(cx, "empty title"), [2., 6., 568., 28.]);
        assert_eq!(measured(cx, "empty words"), [2., 40., 568., 20.]);
        // The rows begin 14 under that, 6 from one another.
        for (row, top) in [
            ("way star", 76.),
            ("way compose", 134.),
            ("way document", 192.),
            ("way history", 250.),
        ] {
            assert_eq!(measured(cx, row), [0., top, 572., 52.], "{row}");
        }
        for tile in ["tile star", "tile compose"] {
            let [left, _, width, height] = measured(cx, tile);
            assert_eq!([left, width, height], [12., 30., 30.], "{tile}");
        }
        assert_eq!(measured(cx, "words star")[0], 54.);
    }

    #[test]
    fn a_way_that_is_said_on_two_lines_has_a_row_of_the_same_height() {
        let mut app = TestAppContext::single();
        let (_, cx) = empty(&mut app, 400., false);
        assert_eq!(measured(cx, "words compose")[3], 36.);
        assert_eq!(measured(cx, "way compose")[3], 52.);
    }

    #[test]
    fn a_press_on_a_way_puts_its_own_words_in_the_field() {
        for private in [false, true] {
            let mut app = TestAppContext::single();
            let (stage, cx) = empty(&mut app, 400., private);
            let mut ways = vec!["way star", "way compose", "way document"];
            if private {
                assert!(cx.debug_bounds("way history").is_none());
            } else {
                ways.push("way history");
            }
            for way in ways {
                press(cx, way);
            }
            let fills: Vec<_> = sent::suggestions(private)
                .into_iter()
                .map(|way| way.fills)
                .collect();
            stage.read_with(cx, |stage, _| assert_eq!(stage.pressed, fills));
        }
    }

    #[test]
    fn only_the_way_that_has_sid_act_on_the_page_is_marked_as_a_task() {
        let acts: Vec<_> = sent::suggestions(false)
            .into_iter()
            .map(|way| (way.glyph, way.acts))
            .collect();
        assert_eq!(
            acts,
            [
                ("star", false),
                ("compose", true),
                ("document", false),
                ("history", false)
            ]
        );
    }

    #[test]
    fn an_empty_chat_speaks_korean() {
        let (_, untold) = drawn_in(true, || {
            let mut app = TestAppContext::single();
            empty(&mut app, 400., false);
        });
        assert!(untold.is_empty(), "no Korean for {untold:?}");
    }
}
