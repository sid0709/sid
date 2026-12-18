use std::time::{Duration, Instant};

use super::{RUN_ON, RunOn, Turn};

#[test]
fn the_engine_runs_while_pages_are_still_open() {
    let run_on = RunOn::default();
    let now = Instant::now();
    assert_eq!(run_on.turn(false, false, now), Turn::Wait);
    assert_eq!(
        run_on.turn(false, false, now + Duration::from_secs(3)),
        Turn::Wait
    );
}

#[test]
fn pages_still_open_at_the_deadline_are_given_up_on() {
    let run_on = RunOn::default();
    assert_eq!(run_on.turn(false, true, Instant::now()), Turn::GiveUp);
}

#[test]
fn the_engine_runs_on_a_while_after_the_last_page_closed() {
    let run_on = RunOn::default();
    let closed = Instant::now();
    assert_eq!(run_on.turn(true, false, closed), Turn::Wait);
    let almost = closed + RUN_ON - Duration::from_millis(1);
    assert_eq!(run_on.turn(true, false, almost), Turn::Wait);
    assert_eq!(run_on.turn(true, false, closed + RUN_ON), Turn::ShutDown);
}

#[test]
fn the_deadline_cuts_the_run_on_short() {
    let run_on = RunOn::default();
    let closed = Instant::now();
    assert_eq!(run_on.turn(true, false, closed), Turn::Wait);
    let deadline = closed + Duration::from_millis(10);
    assert_eq!(run_on.turn(true, true, deadline), Turn::ShutDown);
}

#[test]
fn a_page_that_comes_back_starts_the_run_on_again() {
    let run_on = RunOn::default();
    let closed = Instant::now();
    assert_eq!(run_on.turn(true, false, closed), Turn::Wait);
    let back = closed + Duration::from_millis(300);
    assert_eq!(run_on.turn(false, false, back), Turn::Wait);
    let closed_again = back + Duration::from_millis(100);
    assert_eq!(run_on.turn(true, false, closed_again), Turn::Wait);
    // `RUN_ON` after the first close, but only 100 ms after the second.
    assert_eq!(run_on.turn(true, false, closed + RUN_ON), Turn::Wait);
    let settled = closed_again + RUN_ON;
    assert_eq!(run_on.turn(true, false, settled), Turn::ShutDown);
}
