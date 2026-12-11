use std::time::{Duration, Instant};

use super::*;

fn at(start: Instant, millis: u64) -> Instant {
    start + Duration::from_millis(millis)
}

#[test]
fn letting_go_too_soon_keeps_sid_open() {
    let start = Instant::now();
    let mut keys = QuitKeys::default();
    assert_eq!(keys.press(start), Press::Hold);
    // The key repeats while it is held: nothing new starts.
    assert_eq!(keys.press(at(start, 500)), Press::Repeat);
    assert_eq!(keys.step(true, true, at(start, 700)), Step::Holding);
    assert_eq!(keys.step(false, true, at(start, 900)), Step::Released);
    // Over: the keys are not watched any more.
    assert_eq!(keys.step(true, true, at(start, 1000)), Step::Released);
}

#[test]
fn letting_go_of_command_first_is_letting_go_too() {
    let start = Instant::now();
    let mut keys = QuitKeys::default();
    keys.press(start);
    assert_eq!(keys.step(true, false, at(start, 300)), Step::Released);
}

#[test]
fn a_hold_long_enough_hides_the_windows_then_quits_when_q_comes_up() {
    let start = Instant::now();
    let mut keys = QuitKeys::default();
    keys.press(start);
    assert_eq!(keys.step(true, true, at(start, 1499)), Step::Holding);
    assert_eq!(keys.step(true, true, at(start, 1500)), Step::Hide);
    // Hidden: Q alone is waited for, since it is Q that repeats.
    assert_eq!(keys.step(true, false, at(start, 1700)), Step::Holding);
    assert_eq!(keys.step(false, false, at(start, 1800)), Step::Quit);
}

#[test]
fn a_second_press_soon_after_the_first_quits_once_q_is_up() {
    let start = Instant::now();
    let mut keys = QuitKeys::default();
    keys.press(start);
    assert_eq!(keys.step(false, true, at(start, 200)), Step::Released);
    assert_eq!(keys.press(at(start, 600)), Press::Again);
    assert_eq!(keys.step(true, true, at(start, 650)), Step::Holding);
    assert_eq!(keys.step(false, true, at(start, 700)), Step::Quit);
}

#[test]
fn a_press_long_after_the_last_starts_a_new_hold() {
    let start = Instant::now();
    let mut keys = QuitKeys::default();
    keys.press(start);
    keys.step(false, false, at(start, 100));
    assert_eq!(keys.press(at(start, 1100)), Press::Hold);
}
