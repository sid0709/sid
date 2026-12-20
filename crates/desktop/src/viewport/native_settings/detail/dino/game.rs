//! The game of Dino as the page played it: a square that jumps over what comes at it, on a field
//! 640 by 180 whose ground is at 162. It runs at 60 steps a second, whatever the screen's rate.

use std::time::{Duration, Instant};

/// How many steps run in a second.
const RATE: u32 = 60;
/// The most steps one frame runs, so that a window that was away does not play for a while.
const CATCH_UP: u32 = 5;

pub(super) const WIDTH: f32 = 640.0;
pub(super) const HEIGHT: f32 = 180.0;
pub(super) const GROUND: f32 = 162.0;
pub(super) const PLAYER_LEFT: f32 = 48.0;
pub(super) const PLAYER_SIZE: f32 = 28.0;
pub(super) const OBSTACLE_WIDTH: f32 = 16.0;
pub(super) const OBSTACLE_HEIGHT: f32 = 28.0;

const GRAVITY: f32 = 0.55;
const JUMP: f32 = 11.0;
const SPEED: f32 = 4.0;
/// Where an obstacle comes in, and how far along the one before it has to be.
const ENTRY: f32 = 680.0;
const GAP: f32 = 340.0;
const GONE: f32 = -30.0;

pub(super) struct Game {
    /// How high the square is above the ground.
    pub(super) y: f32,
    velocity: f32,
    tick: u32,
    pub(super) alive: bool,
    /// The left edge of each obstacle.
    pub(super) obstacles: Vec<f32>,
    last: Option<Instant>,
    spare: Duration,
}

impl Game {
    pub(super) fn new() -> Self {
        Self {
            y: 0.0,
            velocity: 0.0,
            tick: 0,
            alive: true,
            obstacles: vec![520.0],
            last: None,
            spare: Duration::ZERO,
        }
    }

    /// What the score is: one for every eight steps survived.
    pub(super) fn score(&self) -> u32 {
        self.tick / 8
    }

    /// A press: the square jumps from the ground, or a game that is over starts again.
    pub(super) fn jump(&mut self) {
        if !self.alive {
            *self = Self::new();
        } else if self.y == 0.0 {
            self.velocity = JUMP;
        }
    }

    /// Plays the time since the last frame, in steps of a sixtieth of a second.
    pub(super) fn advance(&mut self, now: Instant) {
        let before = self.last.replace(now).unwrap_or(now);
        self.spare += now.saturating_duration_since(before);
        let step = Duration::from_secs(1) / RATE;
        let mut played = 0;
        while self.spare >= step && played < CATCH_UP && self.alive {
            self.spare -= step;
            self.step();
            played += 1;
        }
        if played == CATCH_UP || !self.alive {
            self.spare = Duration::ZERO;
        }
    }

    /// One step: gravity, what comes at the square, and whether it hit.
    pub(super) fn step(&mut self) {
        if !self.alive {
            return;
        }
        self.tick += 1;
        if self.y > 0.0 || self.velocity != 0.0 {
            self.velocity -= GRAVITY;
            self.y = (self.y + self.velocity).max(0.0);
            if self.y == 0.0 {
                self.velocity = 0.0;
            }
        }
        self.obstacles = self
            .obstacles
            .iter()
            .map(|item| item - SPEED)
            .filter(|item| *item > GONE)
            .collect();
        if self.obstacles.last().is_some_and(|last| *last < GAP) {
            self.obstacles.push(ENTRY);
        }
        if self
            .obstacles
            .iter()
            .any(|item| *item < 76.0 && *item > 32.0 && self.y < 30.0)
        {
            self.alive = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Steps until `done`, at most `limit` of them.
    fn until(game: &mut Game, limit: u32, mut done: impl FnMut(&Game) -> bool) -> u32 {
        for count in 0..limit {
            if done(game) {
                return count;
            }
            game.step();
        }
        limit
    }

    #[test]
    fn a_jump_rises_and_comes_down_to_the_ground() {
        let mut game = Game::new();
        game.jump();
        game.step();
        assert!(game.y > 0.0);
        let mut highest = game.y;
        let landed = until(&mut game, 100, |game| {
            highest = highest.max(game.y);
            game.y == 0.0
        });
        assert!(landed < 100 && highest > 50.0, "{landed} {highest}");
        // A press in the air does not jump again.
        let mut game = Game::new();
        game.jump();
        game.step();
        let velocity = game.velocity;
        game.jump();
        assert_eq!(game.velocity, velocity);
    }

    #[test]
    fn the_first_obstacle_kills_a_square_that_stays_on_the_ground() {
        let mut game = Game::new();
        let steps = until(&mut game, 200, |game| !game.alive);
        // The obstacle comes in at 520 and is on the square when it passes 76: 4 a step.
        assert_eq!(steps, 112);
        assert_eq!(game.score(), game.tick / 8);
    }

    #[test]
    fn a_square_that_jumps_in_time_clears_the_obstacle_and_the_next_comes() {
        let mut game = Game::new();
        // The obstacle is 4 a step from 520; the jump starts a little before it reaches 76.
        until(&mut game, 200, |game| game.obstacles[0] <= 130.0);
        game.jump();
        until(&mut game, 200, |game| game.obstacles[0] < 20.0);
        assert!(game.alive, "{:?}", game.obstacles);
        until(&mut game, 200, |game| game.obstacles.len() > 1);
        assert!(game.obstacles.contains(&ENTRY) || game.obstacles.len() > 1);
    }

    #[test]
    fn a_press_when_the_game_is_over_starts_it_again() {
        let mut game = Game::new();
        until(&mut game, 200, |game| !game.alive);
        game.step();
        let at = game.tick;
        game.step();
        assert_eq!(game.tick, at, "a game that is over does not run");
        game.jump();
        assert!(game.alive && game.tick == 0 && game.obstacles == [520.0]);
    }

    #[test]
    fn it_runs_at_sixty_steps_a_second_whatever_the_rate_of_the_frames() {
        let start = Instant::now();
        let mut game = Game::new();
        game.advance(start);
        // Frames at 144 a second: about 60 steps in the second that follows.
        for frame in 1..=144 {
            game.advance(start + Duration::from_secs_f64(f64::from(frame) / 144.0));
        }
        let steps = game.tick;
        assert!((55..=60).contains(&steps) || !game.alive, "{steps}");
        // A long wait is not played back.
        let mut game = Game::new();
        game.advance(start);
        game.advance(start + Duration::from_secs(30));
        assert!(game.tick <= CATCH_UP);
    }
}
