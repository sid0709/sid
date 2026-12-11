use super::*;

#[test]
fn sid_is_ready_when_it_has_a_tab_and_is_asked_to_quit_then_made_to() {
    let folder = tempfile::tempdir().unwrap();
    let (_server, requests) = fake_app(&socket_path(folder.path()), 1);
    let (plan, mut child) = sleeper(folder.path());
    let ready = await_ready(&mut child, &plan, Duration::from_secs(10), &|| 0).unwrap();
    assert_eq!(ready.status["sid"], "9.9.9");
    assert!(ready.cdp.is_none());
    let json = ready_json(&plan, child.id(), &ready, true, false);
    assert_eq!(json["v"], 1);
    assert_eq!(json["ok"], true);
    assert_eq!(
        json["env"]["SID_DATA_DIR"],
        folder.path().display().to_string()
    );
    assert!(json["cdp"].is_null());

    // The stand-in ignores the request to quit, so the system's turn comes.
    stop(
        &mut child,
        &plan,
        Duration::from_millis(200),
        Duration::from_secs(5),
    );
    assert!(matches!(child.try_wait(), Ok(Some(_))));
    let seen: Vec<String> = requests.try_iter().collect();
    assert!(
        seen.contains(&"status".to_owned()) && seen.contains(&"quit".to_owned()),
        "{seen:?}"
    );
    // Quitting twice is harmless.
    stop(&mut child, &plan, Duration::ZERO, Duration::ZERO);
}

#[test]
fn a_sid_without_a_tab_is_not_ready_and_the_wait_ends() {
    let folder = tempfile::tempdir().unwrap();
    let (_server, _requests) = fake_app(&socket_path(folder.path()), 0);
    let (plan, mut child) = sleeper(folder.path());
    let failure = await_ready(&mut child, &plan, Duration::from_millis(400), &|| 0)
        .err()
        .unwrap();
    assert_eq!(failure.code, TIMEOUT);
    stop(&mut child, &plan, Duration::ZERO, Duration::from_secs(5));
}

#[test]
fn a_sid_that_exits_first_is_reported_with_the_end_of_its_log() {
    let folder = tempfile::tempdir().unwrap();
    let plan = Plan {
        program: "/bin/sh".into(),
        args: ["-c", "echo engine failed to start >&2; exit 3"]
            .map(OsString::from)
            .to_vec(),
        data_dir: folder.path().to_path_buf(),
        cdp_port: None,
        owner: None,
    };
    let mut child = plan.command().unwrap().spawn().unwrap();
    let failure = await_ready(&mut child, &plan, Duration::from_secs(10), &|| 0)
        .err()
        .unwrap();
    assert_eq!(failure.code, FAILED);
    assert_eq!(failure.kind, "exited");
    assert!(
        failure.message.contains("engine failed to start"),
        "{}",
        failure.message
    );
}

#[test]
fn devtools_is_read_from_json_version_over_plain_http() {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    thread::spawn(move || {
        // Like Chromium's DevTools server: HTTP/1.1 only, and the connection stays open after
        // the answer, so the body must be read to its length rather than to the end.
        let mut open = Vec::new();
        for stream in listener.incoming().take(2) {
            let mut stream = stream.unwrap();
            let mut request = Vec::new();
            while !request.ends_with(b"\r\n\r\n") {
                let mut byte = [0u8; 1];
                if std::io::Read::read(&mut stream, &mut byte).unwrap() == 0 {
                    break;
                }
                request.push(byte[0]);
            }
            let first = String::from_utf8_lossy(&request)
                .lines()
                .next()
                .unwrap_or_default()
                .to_owned();
            let body = r#"{"Browser":"Chrome/158","webSocketDebuggerUrl":"ws://127.0.0.1:1/devtools/browser/abc"}"#;
            let answer = if first == "GET /json/version HTTP/1.1" {
                format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}",
                    body.len()
                )
            } else {
                "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n".to_owned()
            };
            let _ = stream.write_all(answer.as_bytes());
            open.push(stream);
        }
        thread::sleep(Duration::from_secs(10));
    });
    assert_eq!(
        devtools_websocket(port).unwrap(),
        "ws://127.0.0.1:1/devtools/browser/abc"
    );
    assert!(http_get(port, "/nothing").is_err());
    assert!(devtools_websocket(free_port().unwrap()).is_err());
}
