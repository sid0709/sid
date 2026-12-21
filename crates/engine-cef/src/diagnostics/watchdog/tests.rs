use super::{Event, Reading, Watch, waits_for_events};

fn at(now: u64, depth: u32, entered: u64, left: u64) -> Reading {
    Reading {
        now,
        depth,
        entered,
        left,
        ..Reading::default()
    }
}

/// Wakes the watchdog every 250 ms from `from` through `to`, as its thread does.
fn walk(watch: &mut Watch, from: u64, to: u64, reading: impl Fn(u64) -> Reading) -> Vec<Event> {
    let mut events = Vec::new();
    let mut now = from;
    while now <= to {
        events.extend(watch.step(reading(now)));
        now += 250;
    }
    events
}

#[test]
fn chromiums_work_that_does_not_return_is_said_then_its_stack_then_its_end() {
    let mut watch = Watch::default();
    let held = |now| Reading {
        menus: 1,
        menu_since: 1_050,
        ..at(now, 1, 1_000, 900)
    };
    assert_eq!(
        walk(&mut watch, 1_100, 33_100, held),
        vec![
            Event::EngineHeld {
                ms: 2_100,
                nested: 0,
                menus: 1,
                menu_ms: 2_050
            },
            Event::EngineStack,
            Event::EngineStill { ms: 32_100 },
        ]
    );
    let back = Reading {
        nested: 3,
        ..at(33_350, 0, 1_000, 33_300)
    };
    assert_eq!(
        watch.step(back),
        vec![Event::EngineBack {
            ms: 32_300,
            nested: 3
        }]
    );
    assert!(
        walk(&mut watch, 33_600, 34_600, |now| at(
            now,
            1,
            now - 10,
            33_300
        ))
        .is_empty(),
        "short runs say nothing"
    );
}

#[test]
fn sids_loop_that_does_not_come_back_is_said_and_its_return() {
    let mut watch = Watch::default();
    assert!(
        watch.step(at(500, 0, 0, 0)).is_empty(),
        "not counted before Chromium's work first ran"
    );
    assert_eq!(
        walk(&mut watch, 750, 6_000, |now| at(now, 0, 900, 1_000)),
        vec![Event::LoopHeld { ms: 5_000 }]
    );
    assert_eq!(
        watch.step(at(6_250, 0, 6_100, 6_150)),
        vec![Event::LoopBack { ms: 5_150 }]
    );
}

#[test]
fn a_loop_that_only_waits_for_macos_is_not_said_again() {
    let mut watch = Watch::default();
    let napping = |now| at(now, 0, 900, 1_000);
    assert_eq!(
        walk(&mut watch, 1_000, 6_000, napping),
        vec![Event::LoopHeld { ms: 5_000 }]
    );
    watch.quiet_loop();
    assert!(
        walk(&mut watch, 6_250, 40_000, napping).is_empty(),
        "no line while it naps"
    );
    assert!(
        watch.step(at(40_250, 0, 900, 40_100)).is_empty(),
        "nor when it wakes"
    );
}

#[test]
fn a_mac_that_slept_is_said_and_not_counted() {
    let mut watch = Watch::default();
    assert!(watch.step(at(1_000, 0, 900, 950)).is_empty());
    assert_eq!(
        watch.step(at(3_601_000, 0, 900, 950)),
        vec![Event::Slept { ms: 3_600_000 }]
    );
    assert!(
        walk(&mut watch, 3_601_250, 3_605_000, |now| at(now, 0, 900, 950)).is_empty(),
        "the time asleep is no stop"
    );
}

#[test]
fn a_main_thread_waiting_in_the_run_loop_is_told_from_a_busy_one() {
    let waiting = [
        "libsystem_kernel.dylib+0x1c20 mach_msg2_trap+0x8",
        "libsystem_kernel.dylib+0xe8e0 mach_msg2_internal+0x4c",
        "libsystem_kernel.dylib+0x8a28 mach_msg_overwrite+0x1e0",
        "CoreFoundation+0x9fac8 __CFRunLoopServiceMachPort+0xa0",
    ]
    .map(String::from);
    assert!(waits_for_events(&waiting));
    let busy = [
        "AppKit+0x5f8 -[NSMenu popUpMenuPositioningItem:atLocation:inView:]+0x40",
        "SID+0x1234 sid_app::window::engine::poll+0x10",
    ]
    .map(String::from);
    assert!(!waits_for_events(&busy));
}
