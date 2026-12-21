use super::*;

#[test]
fn a_command_gets_the_environment_and_its_exit_code_comes_back() {
    let envs = [("SID_DATA_DIR", OsString::from("/tmp/sid-x"))];
    let command = |script: &str| ["/bin/sh", "-c", script].map(OsString::from).to_vec();
    assert_eq!(run_command(&command("exit 0"), &envs, &|| 0).unwrap(), 0);
    assert_eq!(run_command(&command("exit 7"), &envs, &|| 0).unwrap(), 7);
    assert_eq!(
        run_command(
            &command(r#"[ "$SID_DATA_DIR" = /tmp/sid-x ]"#),
            &envs,
            &|| 0
        )
        .unwrap(),
        0
    );
    assert_eq!(
        run_command(&command("kill -9 $$"), &envs, &|| 0).unwrap(),
        137
    );
    let missing = run_command(&[OsString::from("/no/such/program")], &envs, &|| 0)
        .err()
        .unwrap();
    assert_eq!(missing.kind, "command");
}

#[test]
fn a_signal_that_stops_the_launcher_goes_on_to_the_command() {
    let command = [
        "/bin/sh",
        "-c",
        "trap 'exit 42' TERM; while :; do sleep 0.05; done",
    ]
    .map(OsString::from)
    .to_vec();
    let started = Instant::now();
    let code = run_command(&command, &[], &|| {
        if started.elapsed() > Duration::from_millis(300) {
            libc::SIGTERM
        } else {
            0
        }
    })
    .unwrap();
    assert_eq!(code, 42);
}

#[test]
fn sid_quit_waits_for_the_process_and_deletes_only_a_marked_folder() {
    // A fake Sid in this very process: it reports a pid that is already gone.
    let gone = Command::new("/bin/sh")
        .args(["-c", "exit 0"])
        .spawn()
        .unwrap();
    let gone_pid = i32::try_from(gone.id()).unwrap();
    let mut gone = gone;
    gone.wait().unwrap();
    assert!(!process_exists(gone_pid));
    assert!(process_exists(i32::try_from(std::process::id()).unwrap()));

    let folder = tempfile::tempdir().unwrap();
    let data = folder.path().join("owned");
    fs::create_dir_all(&data).unwrap();
    let (events, incoming) = mpsc::channel();
    let _server = Server::start(&socket_path(&data), events, Arc::new(|_| true)).unwrap();
    thread::spawn(move || {
        while let Ok(event) = incoming.recv() {
            if let Event::Request { request, reply } = event {
                let answer = if request.method == "status" {
                    json!({ "pid": gone_pid, "automation": true })
                } else {
                    json!({ "quitting": true })
                };
                let _ = reply.send(Response::answer(request.id, Ok(answer)));
            }
        }
    });
    let session = |data: &Path| Session::new(socket_path(data), None, "cli");

    // Not marked: it is quit, and the folder stays.
    let answer = quit(&data, &mut session(&data), Duration::from_secs(5)).unwrap();
    assert_eq!(answer["quit"], true);
    assert_eq!(answer["removed_data_dir"], false);
    assert!(data.is_dir());

    // Marked as temporary by sid launch: the folder goes.
    fs::write(data.join(TEMPORARY_MARK), b"").unwrap();
    let answer = quit(&data, &mut session(&data), Duration::from_secs(5)).unwrap();
    assert_eq!(answer["removed_data_dir"], true);
    assert!(!data.exists());
}

#[test]
fn a_sid_the_person_runs_is_never_quit_from_the_command_line() {
    let folder = tempfile::tempdir().unwrap();
    let (events, incoming) = mpsc::channel();
    let _server = Server::start(&socket_path(folder.path()), events, Arc::new(|_| true)).unwrap();
    thread::spawn(move || {
        while let Ok(event) = incoming.recv() {
            if let Event::Request { request, reply } = event {
                let _ = reply.send(Response::answer(
                    request.id,
                    Ok(json!({ "pid": 1, "automation": false })),
                ));
            }
        }
    });
    let mut session = Session::new(socket_path(folder.path()), None, "cli");
    let failure = quit(folder.path(), &mut session, Duration::from_secs(1))
        .err()
        .unwrap();
    assert_eq!(failure.kind, "not_owned");
    assert!(folder.path().is_dir());
}

/// In debug mode the person's Sid is asked to quit (2.9.0 let the app quit, and the command line
/// still refused), and its data folder stays.
#[test]
fn a_sid_in_debug_mode_is_asked_to_quit_and_its_folder_stays() {
    let folder = tempfile::tempdir().unwrap();
    let (events, incoming) = mpsc::channel();
    let _server = Server::start(&socket_path(folder.path()), events, Arc::new(|_| true)).unwrap();
    let (asked, methods) = mpsc::channel();
    thread::spawn(move || {
        while let Ok(event) = incoming.recv() {
            if let Event::Request { request, reply } = event {
                let _ = asked.send(request.method.clone());
                let _ = reply.send(Response::answer(
                    request.id,
                    Ok(json!({ "automation": false, "debug": true, "quitting": true })),
                ));
            }
        }
    });
    let mut session = Session::new(socket_path(folder.path()), None, "cli");
    let answer = quit(folder.path(), &mut session, Duration::from_secs(1)).unwrap();
    assert_eq!(answer["quit"], true);
    assert_eq!(answer["removed_data_dir"], false);
    assert_eq!(methods.try_iter().collect::<Vec<_>>(), ["status", "quit"]);
    assert!(folder.path().is_dir());
}

#[test]
fn a_command_runs_with_sid_up_then_sid_is_quit_and_the_temporary_folder_goes() {
    let options = Options {
        command: command("exit 3"),
        ..Options::default()
    };
    let folder = Folder::prepare(&options).unwrap();
    let path = folder.path.clone();
    let app = fake_app_soon(socket_path(&path), 1);
    let plan = sleeper_plan(&path);
    let code = see_through(&options, folder, &plan, &|| 0, Duration::from_millis(100)).unwrap();
    assert_eq!(code, 3, "the command's own exit code");
    assert!(!path.exists(), "the temporary folder is deleted");
    let (_server, requests) = app.recv().unwrap();
    let seen: Vec<String> = requests.try_iter().collect();
    assert!(seen.contains(&"quit".to_owned()), "{seen:?}");
}

#[test]
fn keep_leaves_the_temporary_folder_after_a_launch_and_after_a_failed_one() {
    let options = Options {
        command: command("exit 0"),
        keep: true,
        ..Options::default()
    };
    let folder = Folder::prepare(&options).unwrap();
    let path = folder.path.clone();
    let app = fake_app_soon(socket_path(&path), 1);
    let plan = sleeper_plan(&path);
    let code = see_through(&options, folder, &plan, &|| 0, Duration::from_millis(100)).unwrap();
    assert_eq!(code, 0);
    assert!(path.is_dir(), "asked to stay");
    assert!(path.join("sid.log").is_file());
    drop(app.recv().unwrap());
    fs::remove_dir_all(&path).unwrap();

    // A launch that failed keeps it too: the log is what explains the failure.
    let folder = Folder::prepare(&options).unwrap();
    let path = folder.path.clone();
    let mut plan = sleeper_plan(&path);
    plan.program = "/no/such/sid".into();
    assert!(see_through(&options, folder, &plan, &|| 0, Duration::ZERO).is_err());
    assert!(path.is_dir());
    fs::remove_dir_all(&path).unwrap();
}

#[test]
fn in_the_foreground_sid_runs_until_the_launcher_is_told_to_stop() {
    let options = Options::default();
    let folder = Folder::prepare(&options).unwrap();
    let path = folder.path.clone();
    let app = fake_app_soon(socket_path(&path), 1);
    let plan = sleeper_plan(&path);
    let started = Instant::now();
    let stop_after = Duration::from_millis(900);
    let code = see_through(
        &options,
        folder,
        &plan,
        &|| {
            if started.elapsed() > stop_after {
                libc::SIGTERM
            } else {
                0
            }
        },
        Duration::from_millis(100),
    )
    .unwrap();
    assert_eq!(code, 0);
    assert!(started.elapsed() >= stop_after);
    assert!(!path.exists());
    let (_server, requests) = app.recv().unwrap();
    assert!(requests.try_iter().any(|method| method == "quit"));
}

#[test]
fn a_detached_sid_is_left_running_in_a_folder_marked_for_sid_quit() {
    let options = Options {
        detach: true,
        json: true,
        ..Options::default()
    };
    let folder = Folder::prepare(&options).unwrap();
    let path = folder.path.clone();
    let app = fake_app_soon(socket_path(&path), 1);
    let mut plan = sleeper_plan(&path);
    // The pid goes to a file in the data folder (the stand-in's own folder is the test's).
    let script = format!("echo $$ > '{}/child.pid'; exec sleep 60", path.display());
    plan.args = ["-c", script.as_str()].map(OsString::from).to_vec();
    let code = see_through(&options, folder, &plan, &|| 0, Duration::ZERO).unwrap();
    assert_eq!(code, 0);
    assert!(
        path.join(TEMPORARY_MARK).is_file(),
        "sid quit may delete it"
    );
    // It was not told to quit.
    let deadline = Instant::now() + Duration::from_secs(5);
    let pid = loop {
        if let Some(pid) = fs::read_to_string(path.join("child.pid"))
            .ok()
            .and_then(|text| text.trim().parse::<i32>().ok())
        {
            break pid;
        }
        assert!(
            Instant::now() < deadline,
            "the stand-in never wrote its pid"
        );
        thread::sleep(STEP);
    };
    assert!(process_exists(pid));
    // SAFETY: the pid is the stand-in's own.
    unsafe { libc::kill(pid, libc::SIGKILL) };
    let (_server, requests) = app.recv().unwrap();
    assert!(requests.try_iter().all(|method| method != "quit"));
    let _ = fs::remove_dir_all(&path);
}

#[test]
fn a_folder_that_has_its_sid_already_is_not_launched_into() {
    let options = Options::default();
    let folder = Folder::prepare(&options).unwrap();
    let path = folder.path.clone();
    let (_server, _requests) = fake_app(&socket_path(&path), 1);
    let plan = sleeper_plan(&path);
    let failure = see_through(&options, folder, &plan, &|| 0, Duration::ZERO)
        .err()
        .unwrap();
    assert_eq!(failure.kind, "running");
    assert!(failure.message.contains("sid quit"), "{}", failure.message);
}

#[test]
fn a_stop_while_sid_is_starting_ends_the_wait_at_once() {
    let folder = tempfile::tempdir().unwrap();
    let (_server, _requests) = fake_app(&socket_path(folder.path()), 0);
    let (plan, mut child) = sleeper(folder.path());
    let started = Instant::now();
    let failure = await_ready(&mut child, &plan, Duration::from_secs(30), &|| {
        if started.elapsed() > Duration::from_millis(200) {
            libc::SIGINT
        } else {
            0
        }
    })
    .err()
    .unwrap();
    assert_eq!(failure.kind, "interrupted");
    assert!(started.elapsed() < Duration::from_secs(10));
    stop(&mut child, &plan, Duration::ZERO, Duration::from_secs(5));
}

#[test]
fn a_launch_that_cannot_start_its_program_says_so() {
    // Its temporary folder goes with the failure: the folder is dropped on the way out
    // (the folder test shows that dropping deletes it).
    let failure = launch(&Options::default(), "/no/such/sid".into(), &|| 0)
        .err()
        .unwrap();
    assert_eq!(failure.code, FAILED);
    assert!(
        failure.message.contains("could not be started"),
        "{}",
        failure.message
    );
}
