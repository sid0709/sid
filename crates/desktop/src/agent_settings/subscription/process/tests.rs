use super::*;

fn shell(script: &str, input: &str, timeout: Duration) -> Result<Finished, Trouble> {
    run(Call {
        program: Path::new("/bin/sh"),
        args: vec!["-c".into(), script.into()],
        input: input.as_bytes().to_vec(),
        folder: &std::env::temp_dir(),
        unset: &[],
        set: &[("SID_TEST_SET", "yes")],
        answered: Some(|line| line == "answered"),
        silence: None,
        timeout,
    })
}

#[test]
fn a_program_that_has_answered_is_not_waited_for_and_sees_what_the_call_sets() {
    let started = Instant::now();
    let done = shell(
        "echo \"$SID_TEST_SET\"; echo answered; sleep 30",
        "",
        Duration::from_secs(20),
    )
    .unwrap();
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "{:?}",
        started.elapsed()
    );
    assert!(done.success);
    assert_eq!(String::from_utf8_lossy(&done.stdout), "yes\nanswered\n");
}

#[test]
fn what_goes_in_comes_out_and_the_error_stream_is_kept_apart() {
    let done = shell("cat; echo trouble >&2", "hello", Duration::from_secs(20)).unwrap();
    assert!(done.success);
    assert_eq!(String::from_utf8_lossy(&done.stdout), "hello");
    assert_eq!(done.stderr.trim(), "trouble");
}

#[test]
fn a_failing_program_says_so() {
    let done = shell("echo oops >&2; exit 3", "", Duration::from_secs(20)).unwrap();
    assert!(!done.success);
    assert_eq!(done.stderr.trim(), "oops");
}

#[test]
fn a_stop_kills_the_program_at_once() {
    let stop = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&stop);
    let started = Instant::now();
    let call = thread::spawn(move || {
        stop_calls_with(flag);
        shell("exec sleep 30", "", Duration::from_secs(20))
    });
    thread::sleep(Duration::from_millis(300));
    stop.store(true, Ordering::Release);
    let ended = call.join().unwrap();
    assert!(matches!(ended, Err(Trouble::Stopped)), "{ended:?}");
    assert!(started.elapsed() < Duration::from_secs(5));
}

#[test]
fn a_stop_on_another_thread_leaves_this_threads_calls_alone() {
    let stop = Arc::new(AtomicBool::new(true));
    let other = thread::spawn(move || stop_calls_with(stop));
    other.join().unwrap();
    let done = shell("echo answered", "", Duration::from_secs(20)).unwrap();
    assert!(done.success);
}

#[test]
fn a_slow_program_is_killed_at_the_limit() {
    let started = Instant::now();
    let slow = shell("exec sleep 30", "", Duration::from_millis(200));
    assert!(matches!(slow, Err(Trouble::TooSlow { .. })));
    assert!(started.elapsed() < Duration::from_secs(10));
}

#[test]
fn what_a_program_gave_up_on_had_written_is_said_in_a_few_words() {
    let nothing = shell("exec sleep 30", "", Duration::from_millis(200));
    let Err(Trouble::TooSlow { stdout, stderr, .. }) = nothing else {
        panic!("it should have been given up on");
    };
    assert_eq!(heard(&stdout, &stderr), " It had written nothing.");
    let events = br#"{"type":"system","subtype":"init"}
{"type":"system","subtype":"thinking_tokens"}
{"type":"system","subtype":"thinking_tokens"}
{"type":"system","subtype":"api_retry","attempt":3,"error_status":529}
"#;
    assert_eq!(
        heard(events, "  \nsome warning\n"),
        " It had written: system:init, system:thinking_tokens x2, system:api_retry (attempt 3, status 529); on its error stream: \"some warning\"."
    );
    // Not events: the last line, clipped; and only an error stream.
    assert_eq!(
        heard(b"loading...\nstill loading\n", ""),
        " It had written: \"still loading\"."
    );
    assert_eq!(
        heard(b"", "no tty"),
        " It had written nothing but \"no tty\" on its error stream."
    );
    // Only the last events are named.
    let many: String = (0..12)
        .map(|n| format!("{{\"type\":\"e{n}\"}}\n"))
        .collect();
    let said = heard(many.as_bytes(), "");
    assert!(said.starts_with(" It had written: ... e4, e5"), "{said}");
    assert!(said.ends_with("e11."), "{said}");
}

#[test]
fn a_program_that_is_not_there_is_a_trouble_to_start() {
    let missing = run(Call {
        program: Path::new("/nonexistent/sid-test-program"),
        args: Vec::new(),
        input: Vec::new(),
        folder: &std::env::temp_dir(),
        unset: &[],
        set: &[],
        answered: None,
        silence: None,
        timeout: Duration::from_secs(5),
    });
    assert!(matches!(missing, Err(Trouble::Start(_))));
}

#[test]
fn what_the_call_unsets_the_program_does_not_see() {
    let call = |unset: &'static [&'static str]| {
        run(Call {
            program: Path::new("/bin/sh"),
            args: vec!["-c".into(), "printf '%s' \"${HOME-unset}\"".into()],
            input: Vec::new(),
            folder: &std::env::temp_dir(),
            unset,
            set: &[],
            answered: None,
            silence: None,
            timeout: Duration::from_secs(20),
        })
        .unwrap()
    };
    assert_eq!(String::from_utf8_lossy(&call(&["HOME"]).stdout), "unset");
}

#[test]
fn the_path_the_program_runs_with_starts_at_its_own_folder() {
    let done = shell("printf '%s' \"$PATH\"", "", Duration::from_secs(20)).unwrap();
    assert!(!done.stdout.is_empty());
    let first = String::from_utf8_lossy(&done.stdout)
        .split(':')
        .next()
        .map(str::to_owned)
        .unwrap();
    assert_eq!(first, "/bin");
}

#[test]
fn a_program_that_writes_nothing_for_too_long_is_taken_to_have_stopped() {
    let call = |script: &str| {
        run(Call {
            program: Path::new("/bin/sh"),
            args: vec!["-c".into(), script.into()],
            input: Vec::new(),
            folder: &std::env::temp_dir(),
            unset: &[],
            set: &[],
            answered: None,
            silence: Some(Duration::from_millis(400)),
            timeout: Duration::from_secs(20),
        })
    };
    let started = Instant::now();
    let stalled = call("echo started; exec sleep 30");
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "{:?}",
        started.elapsed()
    );
    let Err(Trouble::Stalled { stdout, .. }) = stalled else {
        panic!("it should have been taken to have stopped: {stalled:?}");
    };
    assert_eq!(String::from_utf8_lossy(&stdout), "started\n");
    // One that keeps writing is let run, however long it takes in all.
    let chatty = call("for n in 1 2 3 4 5 6; do echo $n; sleep 0.2; done").unwrap();
    assert!(chatty.success);
    assert_eq!(String::from_utf8_lossy(&chatty.stdout).lines().count(), 6);
}
