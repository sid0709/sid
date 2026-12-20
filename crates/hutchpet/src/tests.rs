use crate::{
    CLIP_MS, Character, Clip, Director, FPS, FRAMES, Playing, SLEEP_AFTER_MS, STUCK_MS, Want,
    decode, frame_at,
};

/// Asks the director every 83 ms (the app's 12 fps) from `from` to `to`, and gives the clips shown, each once, in
/// order, with when they began.
fn run(director: &mut Director, want: Want, from: u64, to: u64) -> Vec<Playing> {
    let mut shown: Vec<Playing> = Vec::new();
    let mut now = from;
    while now <= to {
        let playing = director.update(want, now);
        if shown.last() != Some(&playing) {
            shown.push(playing);
        }
        now += 1000 / FPS;
    }
    shown
}

fn clips(shown: &[Playing]) -> Vec<Clip> {
    shown.iter().map(|playing| playing.clip).collect()
}

#[test]
fn it_starts_on_the_want_of_the_moment_with_no_reaction() {
    assert_eq!(
        Director::new(Want::Idle, 0).update(Want::Idle, 0).clip,
        Clip::Idle
    );
    assert_eq!(
        Director::new(Want::Working, 0)
            .update(Want::Working, 0)
            .clip,
        Clip::Working
    );
}

#[test]
fn a_task_arriving_wakes_the_sloth_at_the_end_of_its_pass_then_it_works() {
    let mut director = Director::new(Want::Idle, 0);
    run(&mut director, Want::Idle, 0, 1_000);
    let shown = run(&mut director, Want::Working, 1_100, 3 * CLIP_MS);
    assert_eq!(clips(&shown), [Clip::Idle, Clip::Wake, Clip::Working]);
    // The idle pass ran to its end before the wake began, and the work began where the wake ended.
    assert_eq!(shown[1].start_ms, CLIP_MS);
    assert_eq!(shown[2].start_ms, 2 * CLIP_MS);
}

#[test]
fn a_task_done_cheers_once_then_rests_and_a_failure_scratches_its_head_a_while() {
    let mut director = Director::new(Want::Working, 0);
    let done = run(&mut director, Want::Done, 0, 3 * CLIP_MS);
    assert_eq!(clips(&done), [Clip::Working, Clip::Completed, Clip::Idle]);

    let mut director = Director::new(Want::Working, 0);
    let failed = run(&mut director, Want::Failed, 0, STUCK_MS + 2 * CLIP_MS);
    assert_eq!(
        clips(&failed),
        [Clip::Working, Clip::Failed, Clip::Stuck, Clip::Idle]
    );
}

#[test]
fn the_tab_given_back_resumes_and_waiting_on_the_person_calls_without_a_one_shot() {
    let mut director = Director::new(Want::Taken, 0);
    let back = run(&mut director, Want::Working, 0, 3 * CLIP_MS);
    assert_eq!(clips(&back), [Clip::Taken, Clip::Resume, Clip::Working]);

    let mut director = Director::new(Want::Working, 0);
    let asks = run(&mut director, Want::NeedsYou, 0, 2 * CLIP_MS);
    assert_eq!(clips(&asks), [Clip::Working, Clip::NeedsYou]);
}

#[test]
fn a_loop_keeps_its_start_from_pass_to_pass_and_falls_asleep_after_a_long_rest() {
    let mut director = Director::new(Want::Idle, 0);
    let rested = SLEEP_AFTER_MS + 2 * CLIP_MS + 1_000;
    let shown = run(&mut director, Want::Idle, 0, rested);
    assert_eq!(clips(&shown), [Clip::Idle, Clip::Sleeping]);
    assert_eq!(
        shown[1].start_ms % CLIP_MS,
        0,
        "it falls asleep where an idle pass ends"
    );
    let woken = run(
        &mut director,
        Want::Thinking,
        rested + 1000 / FPS,
        rested + 3 * CLIP_MS,
    );
    assert_eq!(clips(&woken), [Clip::Sleeping, Clip::Wake, Clip::Thinking]);
}

#[test]
fn a_dance_plays_once_at_once_then_the_loop_comes_back() {
    let mut director = Director::new(Want::Idle, 0);
    run(&mut director, Want::Idle, 0, 1_000);
    director.dance(1_000);
    let shown = run(&mut director, Want::Idle, 1_000, 1_000 + 2 * CLIP_MS);
    assert_eq!(clips(&shown), [Clip::Dancing, Clip::Idle]);
    assert_eq!(shown[0].start_ms, 1_000);
}

#[test]
fn a_loops_last_frame_is_its_first_and_a_one_shot_holds_its_last() {
    let last = CLIP_MS - 1000 / FPS / 2;
    assert_eq!(frame_at(Clip::Idle, 0, 0), 0);
    assert_eq!(
        frame_at(Clip::Idle, 0, last),
        0,
        "the last frame of a loop is drawn as its first"
    );
    assert_eq!(frame_at(Clip::Idle, 0, last - 1000 / FPS), FRAMES - 2);
    assert_eq!(frame_at(Clip::Idle, 0, CLIP_MS + 100), 1);
    assert_eq!(frame_at(Clip::Wake, 0, last), FRAMES - 1);
    assert_eq!(frame_at(Clip::Wake, 0, 10 * CLIP_MS), FRAMES - 1);
}

#[test]
fn every_clip_of_both_characters_is_an_animated_webp() {
    for character in [Character::Male, Character::Female] {
        for clip in Clip::ALL {
            let bytes = clip.bytes(character);
            assert!(
                &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP",
                "{clip:?} {character:?}"
            );
            assert!(
                bytes.windows(4).any(|chunk| chunk == b"ANIM"),
                "{clip:?} {character:?} is not animated"
            );
            let decoder =
                image::codecs::webp::WebPDecoder::new(std::io::Cursor::new(bytes)).unwrap();
            assert_eq!(
                image::ImageDecoder::dimensions(&decoder),
                character.canvas(),
                "{clip:?} {character:?} is not on its character's canvas"
            );
        }
    }
}

#[test]
fn a_clip_decodes_to_its_frames_with_a_clear_background() {
    let frames = decode(Clip::Idle.bytes(Character::Female)).unwrap();
    assert_eq!(frames.len(), FRAMES);
    let first = frames[0].buffer();
    assert_eq!(first.height(), 256);
    assert!(
        first.pixels().any(|pixel| pixel[3] == 0),
        "the background is clear"
    );
    assert!(
        first.pixels().any(|pixel| pixel[3] == 255),
        "the sloth is solid"
    );
}
