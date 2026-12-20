//! Dino, the game Chromium plays when there is no connection, as the page played it: press Space or
//! click the game to jump. Its steps are in `dino/game.rs`; this draws them, a frame after a frame
//! while the game runs.

mod game;

use std::time::Instant;

use design_tokens::Tokens;
use gpui::{
    AnyElement, App, Context, Entity, FocusHandle, Focusable, IntoElement, KeyDownEvent,
    RenderOnce, Window, div, prelude::*, px,
};

use super::super::Look;
use crate::{locale::phrase, window::BrowserWindow};
use game::{
    GROUND, Game, HEIGHT, OBSTACLE_HEIGHT, OBSTACLE_WIDTH, PLAYER_LEFT, PLAYER_SIZE, WIDTH,
};

/// The game, and the keyboard it plays with.
struct Playing {
    game: Game,
    focus: FocusHandle,
    /// Whether the game has taken the keyboard once: it does when it is first drawn.
    taken: bool,
}

impl Focusable for Playing {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

#[derive(IntoElement)]
struct Dino {
    tk: Tokens,
}

impl RenderOnce for Dino {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tk = self.tk;
        let playing: Entity<Playing> = window.use_keyed_state("dino", cx, |_, cx| Playing {
            game: Game::new(),
            focus: cx.focus_handle(),
            taken: false,
        });
        let (focus, taken) = {
            let state = playing.read(cx);
            (state.focus.clone(), state.taken)
        };
        if !taken {
            playing.update(cx, |state, _| state.taken = true);
            window.focus(&focus);
        }
        let (alive, score, y, obstacles) = playing.update(cx, |state, _| {
            state.game.advance(Instant::now());
            (
                state.game.alive,
                state.game.score(),
                state.game.y,
                state.game.obstacles.clone(),
            )
        });
        if alive {
            window.request_animation_frame();
        }
        let jump = {
            let playing = playing.clone();
            move |window: &mut Window, cx: &mut App| {
                playing.update(cx, |state, _| state.game.jump());
                window.refresh();
            }
        };
        let said = if alive {
            phrase("Score {}", &[&score])
        } else {
            phrase("Score {} · click to try again", &[&score])
        };
        let field = div()
            .id("dino")
            .track_focus(&focus)
            .relative()
            .w(px(WIDTH))
            .h(px(HEIGHT))
            .overflow_hidden()
            .rounded(design_tokens::radius::ROW)
            .bg(tk.tile)
            .cursor_pointer()
            .on_key_down({
                let jump = jump.clone();
                move |event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "space" {
                        cx.stop_propagation();
                        jump(window, cx);
                    }
                }
            })
            .on_click(move |_, window, cx| {
                window.focus(&focus);
                jump(window, cx);
            })
            .child(
                div()
                    .absolute()
                    .left(px(PLAYER_LEFT))
                    .top(px(GROUND - 30.0 - y))
                    .size(px(PLAYER_SIZE))
                    .bg(tk.link),
            )
            .child(
                div()
                    .absolute()
                    .left_0()
                    .top(px(GROUND))
                    .w(px(WIDTH))
                    .h(px(2.))
                    .bg(tk.hairline),
            )
            .children(obstacles.into_iter().map(|left| {
                div()
                    .absolute()
                    .left(px(left))
                    .top(px(GROUND - OBSTACLE_HEIGHT))
                    .w(px(OBSTACLE_WIDTH))
                    .h(px(OBSTACLE_HEIGHT))
                    .bg(tk.ink)
            }));
        div()
            .flex()
            .flex_col()
            .gap(design_tokens::row::GAP)
            .child(field)
            .child(div().text_color(tk.ink_secondary).child(said))
    }
}

pub(super) fn render(look: &Look, _: &Context<BrowserWindow>) -> Vec<AnyElement> {
    vec![Dino { tk: look.tk }.into_any_element()]
}
