use super::*;

pub(in super::super) fn scratch(name: &str) -> PathBuf {
    let path =
        env::temp_dir().join(format!("sid-platform-linux-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

#[test]
fn files_are_written_where_the_desktop_looks() {
    let data = scratch("register");
    let icons = [
        IconFile {
            size: 32,
            png: b"\x89PNG small",
        },
        IconFile {
            size: 256,
            png: b"\x89PNG large",
        },
    ];
    write_files(&data, Path::new("/opt/sid app/sid"), &icons).unwrap();
    let entry =
        fs::read_to_string(data.join("applications/org.sid.browser.desktop")).unwrap();
    assert!(entry.contains("Exec=\"/opt/sid app/sid\" %U\n"));
    assert_eq!(
        fs::read(data.join("icons/hicolor/256x256/apps/org.sid.browser.png")).unwrap(),
        b"\x89PNG large"
    );
    assert!(
        data.join("icons/hicolor/32x32/apps/org.sid.browser.png")
            .is_file()
    );
    // No temporary file is left behind.
    let leftovers: Vec<_> = fs::read_dir(data.join("applications"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(leftovers, ["org.sid.browser.desktop"]);
    // A second registration replaces the first.
    write_files(&data, Path::new("/usr/bin/sid"), &[]).unwrap();
    let entry =
        fs::read_to_string(data.join("applications/org.sid.browser.desktop")).unwrap();
    assert!(entry.contains("Exec=\"/usr/bin/sid\" %U\n"));
    let _ = fs::remove_dir_all(&data);
}

#[test]
fn a_path_that_cannot_be_written_is_refused() {
    let data = scratch("refused");
    for bad in ["relative/sid", "/opt/line\nbreak/sid"] {
        assert!(matches!(
            write_files(&data, Path::new(bad), &[]),
            Err(Error::Invalid(_))
        ));
    }
    assert!(!data.join("applications").exists());
    let _ = fs::remove_dir_all(&data);
}

#[test]
fn an_appimage_is_started_by_its_own_path() {
    let folder = scratch("appimage");
    let image = folder.join("Sid.AppImage");
    fs::write(&image, b"image").unwrap();
    let inside = Path::new("/tmp/.mount_SidXYZ/usr/bin/sid");
    assert_eq!(launch_path(inside, Some(image.clone().into())), image);
    // Without the variable, or with one that names nothing, the running program is used.
    assert_eq!(launch_path(inside, None), inside);
    assert_eq!(
        launch_path(inside, Some(folder.join("gone").into())),
        inside
    );
    assert_eq!(
        launch_path(inside, Some("relative/Sid.AppImage".into())),
        inside
    );
    let _ = fs::remove_dir_all(&folder);
}

#[test]
fn a_missing_tool_is_reported_by_name() {
    let error = run("sid-no-such-tool-xyz", ["--help"]).unwrap_err();
    assert_eq!(
        error,
        Error::Unavailable(
            "sid-no-such-tool-xyz is not installed, so Sid cannot ask your desktop about the default browser.".into()
        )
    );
}
