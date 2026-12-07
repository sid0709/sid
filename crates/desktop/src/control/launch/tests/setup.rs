use super::*;

#[test]
fn launch_arguments_are_told_apart() {
    let options = parse(&words(
        "example.com --cdp --json --timeout 5 --data-dir /tmp/x",
    ))
    .unwrap();
    assert_eq!(options.url.as_deref(), Some("example.com"));
    assert_eq!(options.cdp, Some(None));
    assert!(options.json);
    assert_eq!(options.seconds, Some(5.));
    assert_eq!(options.data_dir, Some("/tmp/x".into()));
    assert_eq!(parse(&words("--cdp=9333")).unwrap().cdp, Some(Some(9333)));
    assert!(parse(&words("--cdp=80")).is_err());
    // A time that is no time would panic where a duration is made of it.
    assert!(parse(&words("--timeout nan")).is_err());
    assert!(parse(&words("--timeout -3")).is_err());
    assert!(parse(&words("--timeout 0")).is_err());
    assert!(parse(&words("--cdp=abc")).is_err());
    assert!(parse(&words("--hidden")).is_err());
    assert!(parse(&words("--data-dir")).is_err());
    assert!(parse(&words("one.com two.com")).is_err());
    // Isolated is what every launch is: the word changes nothing.
    assert_eq!(parse(&words("--isolated")).unwrap(), Options::default());
}

#[test]
fn what_follows_two_dashes_is_the_command_and_is_not_read_as_flags() {
    let options = parse(&words("--cdp -- npm test --json -x")).unwrap();
    assert_eq!(options.cdp, Some(None));
    assert!(!options.json);
    assert_eq!(
        options.command,
        ["npm", "test", "--json", "-x"].map(OsString::from)
    );
    assert!(parse(&words("--")).is_err());
    assert!(parse(&words("--detach -- true")).is_err());
}

#[test]
fn a_launch_starts_sid_and_nothing_else_with_the_owner_environment() {
    let options = parse(&words("https://example.com --cdp=9333")).unwrap();
    let folder = Folder::prepare(&options).unwrap();
    let plan = Plan::new(
        &options,
        "/Applications/SID.app/Contents/MacOS/SID".into(),
        &folder,
    )
    .unwrap();
    assert_eq!(
        plan.program,
        Path::new("/Applications/SID.app/Contents/MacOS/SID")
    );
    // A window is asked for, so the first-run screens stay away, then the address.
    assert_eq!(
        plan.args,
        ["--new-window", "https://example.com"].map(OsString::from)
    );
    let command = plan.command().unwrap();
    let env: std::collections::HashMap<_, _> = command
        .get_envs()
        .map(|(name, value)| {
            (
                name.to_string_lossy().into_owned(),
                value.map(|v| v.to_string_lossy().into_owned()),
            )
        })
        .collect();
    assert_eq!(env["SID_AUTOMATION"].as_deref(), Some("1"));
    assert_eq!(
        env["SID_DATA_DIR"].as_deref(),
        Some(plan.data_dir.to_str().unwrap())
    );
    assert_eq!(env["SID_REMOTE_DEBUGGING_PORT"].as_deref(), Some("9333"));
    assert_eq!(
        env["SID_AUTOMATION_PARENT"].as_deref(),
        Some(std::process::id().to_string().as_str())
    );
    assert_eq!(command.get_program(), plan.program.as_os_str());
}

#[test]
fn without_cdp_an_inherited_debugging_port_is_removed_and_a_detached_sid_has_no_owner() {
    let options = parse(&words("--detach")).unwrap();
    let folder = Folder::prepare(&options).unwrap();
    let plan = Plan::new(&options, "/sid".into(), &folder).unwrap();
    assert_eq!(plan.cdp_port, None);
    assert_eq!(plan.owner, None);
    let command = plan.command().unwrap();
    let env: std::collections::HashMap<_, _> = command
        .get_envs()
        .map(|(name, value)| (name.to_string_lossy().into_owned(), value.is_some()))
        .collect();
    // Present with no value: removed from what the child inherits.
    assert!(!env["SID_REMOTE_DEBUGGING_PORT"]);
    assert!(!env["SID_AUTOMATION_PARENT"]);
}

#[test]
fn the_data_folder_is_temporary_and_private_unless_one_is_given() {
    let options = Options::default();
    let folder = Folder::prepare(&options).unwrap();
    assert!(folder.disposable(&options));
    let path = folder.path.clone();
    assert!(path.is_dir());
    assert_eq!(
        std::os::unix::fs::PermissionsExt::mode(&fs::metadata(&path).unwrap().permissions())
            & 0o777,
        0o700
    );
    assert!(socket_path(&path).as_os_str().len() <= SOCKET_PATH_LIMIT);
    drop(folder);
    assert!(!path.exists());

    let given = tempfile::tempdir().unwrap();
    let options = Options {
        data_dir: Some(given.path().join("profile")),
        ..Options::default()
    };
    let folder = Folder::prepare(&options).unwrap();
    assert!(!folder.disposable(&options));
    drop(folder);
    assert!(
        given.path().join("profile").is_dir(),
        "a folder that was asked for stays"
    );

    let kept = Options {
        keep: true,
        ..Options::default()
    };
    assert!(!Folder::prepare(&kept).unwrap().disposable(&kept));
}

#[test]
fn a_devtools_port_that_is_taken_is_refused_so_another_browser_is_never_mistaken_for_sid() {
    let taken = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = taken.local_addr().unwrap().port();
    let options = Options {
        cdp: Some(Some(port)),
        ..Options::default()
    };
    let folder = Folder::prepare(&options).unwrap();
    let failure = Plan::new(&options, "/sid".into(), &folder).err().unwrap();
    assert_eq!(failure.code, USAGE);
    assert!(failure.message.contains("not free"), "{}", failure.message);
    drop(taken);
    // Once it is free it is used as asked.
    let plan = Plan::new(&options, "/sid".into(), &folder).unwrap();
    assert_eq!(plan.cdp_port, Some(port));
}

#[test]
fn a_folder_whose_socket_path_cannot_fit_is_refused() {
    let given = tempfile::tempdir().unwrap();
    let options = Options {
        data_dir: Some(given.path().join("x".repeat(120))),
        ..Options::default()
    };
    let failure = Folder::prepare(&options).err().unwrap();
    assert_eq!(failure.code, USAGE);
    assert!(failure.message.contains("too long"), "{}", failure.message);
}
