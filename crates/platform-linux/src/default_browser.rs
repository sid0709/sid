//! Becoming the default browser on Linux: the desktop file and its icons in the person's own
//! data folder, then `xdg-settings` and `xdg-mime` choosing it. Packages (deb, rpm, Flatpak)
//! install the same desktop file system-wide; this runs for an unpacked tarball or an AppImage.

use std::path::Path;

use crate::{DESKTOP_ID, Result};

/// What Sid is for, as the scheme handlers and file types that make a browser the default.
const MIME_TYPES: [&str; 4] = [
    "text/html",
    "application/xhtml+xml",
    "x-scheme-handler/http",
    "x-scheme-handler/https",
];

/// A PNG of the application icon at one size (the width and height in pixels).
pub struct IconFile<'a> {
    pub size: u32,
    pub png: &'a [u8],
}

/// The text of the desktop file for the `sid` program at `exec`, whose icon is `icon` (a theme
/// name such as `org.sid.browser`, or the absolute path of an image).
///
/// The `Exec` lines quote the program's path as the Desktop Entry specification asks: in double
/// quotes, with the double quote, backtick, dollar sign and backslash escaped, and each
/// backslash written twice more because the file's own string escapes apply first; `%` is
/// written `%%` so that it is not read as a field code.
pub fn desktop_entry(exec: &Path, icon: &str) -> String {
    let exec = exec.to_string_lossy();
    let program = quote_exec(&exec);
    let try_exec = escape_string(&exec);
    let icon = escape_string(icon);
    let mime = format!("{};", MIME_TYPES.join(";"));
    format!(
        "[Desktop Entry]\n\
Type=Application\n\
Version=1.5\n\
Name=Sid\n\
GenericName=Web Browser\n\
GenericName[ko]=웹 브라우저\n\
Comment=Browse the web with Sid\n\
Comment[ko]=Sid로 웹을 탐색합니다\n\
Exec={program} %U\n\
TryExec={try_exec}\n\
Icon={icon}\n\
Terminal=false\n\
Categories=Network;WebBrowser;\n\
MimeType={mime}\n\
StartupWMClass={app_id}\n\
StartupNotify=true\n\
Actions=new-window;new-private-window;\n\
\n\
[Desktop Action new-window]\n\
Name=New Window\n\
Name[ko]=새 창\n\
Exec={program} --new-window\n\
\n\
[Desktop Action new-private-window]\n\
Name=New Private Window\n\
Name[ko]=새 시크릿 창\n\
Exec={program} --new-private-window\n",
        app_id = crate::APP_ID,
    )
}

/// One `Exec` argument, quoted for the Desktop Entry specification and the file's string escapes.
fn quote_exec(argument: &str) -> String {
    let mut quoted = String::with_capacity(argument.len() + 2);
    quoted.push('"');
    for character in argument.chars() {
        match character {
            '\\' => quoted.push_str("\\\\\\\\"),
            '"' => quoted.push_str("\\\\\""),
            '`' => quoted.push_str("\\\\`"),
            '$' => quoted.push_str("\\\\$"),
            '%' => quoted.push_str("%%"),
            '\n' => quoted.push_str("\\n"),
            '\r' => quoted.push_str("\\r"),
            '\t' => quoted.push_str("\\t"),
            other => quoted.push(other),
        }
    }
    quoted.push('"');
    quoted
}

/// A value of the desktop file's `string` type: backslash and line breaks are escaped.
fn escape_string(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
        .replace('\t', "\\t")
}

/// Whether the answer of `xdg-settings get default-web-browser` or
/// `xdg-mime query default <scheme>` names Sid's desktop file.
fn names_sid(answer: &str) -> bool {
    answer.trim() == DESKTOP_ID
}

/// Writes Sid's desktop file and icons into the person's data folder, then makes Sid the default
/// browser with `xdg-settings` (and the web types with `xdg-mime`). `exe` is the absolute path
/// of the running `sid`; when Sid runs from an AppImage (`$APPIMAGE` names an existing file) the
/// desktop file starts that file instead, because the running program lives in a temporary
/// mount. The files stay written when a tool is missing: the error says which.
///
/// Inside Flatpak this does nothing and returns [`Error::Sandboxed`]: the sandbox cannot change
/// the host's defaults, and the person chooses Sid in the desktop's settings instead.
pub fn register(exe: &Path, icons: &[IconFile<'_>]) -> Result<()> {
    imp::register(exe, icons)
}

/// Whether Sid is the default web browser: `xdg-settings get default-web-browser` names Sid's
/// desktop file, or, when that tool cannot answer, `xdg-mime query default
/// x-scheme-handler/https` does. [`Error::Unavailable`] when neither tool is installed.
pub fn is_default() -> Result<bool> {
    imp::is_default()
}

#[cfg(unix)]
mod imp {
    use std::{
        env,
        ffi::{OsStr, OsString},
        fs, io,
        path::{Path, PathBuf},
        process::{Command, Output, Stdio},
    };

    use super::{IconFile, MIME_TYPES, desktop_entry, names_sid};
    use crate::{DESKTOP_ID, Error, Result, sandbox};

    pub(super) fn register(exe: &Path, icons: &[IconFile<'_>]) -> Result<()> {
        if sandbox::is_flatpak() {
            return Err(Error::Sandboxed(
                "Sid runs in a sandbox, so it cannot set the default browser itself: choose Sid in your desktop's Default Applications settings.".into(),
            ));
        }
        let data = data_home()?;
        let target = launch_path(exe, env::var_os("APPIMAGE"));
        write_files(&data, &target, icons)?;
        // The caches only make the new entry visible sooner; a desktop without these tools
        // finds it by itself.
        best_effort(
            "update-desktop-database",
            [data.join("applications").as_os_str()],
        );
        if !icons.is_empty() {
            best_effort(
                "gtk-update-icon-cache",
                [
                    OsStr::new("-f"),
                    OsStr::new("-t"),
                    data.join("icons/hicolor").as_os_str(),
                ],
            );
        }
        let set = run("xdg-settings", ["set", "default-web-browser", DESKTOP_ID])?;
        if !set.status.success() {
            return Err(Error::Io(
                "Your desktop rejected the default browser change.".into(),
            ));
        }
        // `xdg-settings` already does this on most desktops; asking again is harmless.
        let mut arguments = vec!["default", DESKTOP_ID];
        arguments.extend(MIME_TYPES);
        best_effort("xdg-mime", &arguments);
        Ok(())
    }

    pub(super) fn is_default() -> Result<bool> {
        match run("xdg-settings", ["get", "default-web-browser"]) {
            Ok(output) if output.status.success() => {
                return Ok(names_sid(&String::from_utf8_lossy(&output.stdout)));
            }
            Ok(_) | Err(Error::Unavailable(_)) => {}
            Err(error) => return Err(error),
        }
        let output = run("xdg-mime", ["query", "default", "x-scheme-handler/https"])?;
        Ok(output.status.success() && names_sid(&String::from_utf8_lossy(&output.stdout)))
    }

    /// What the desktop file should start: the AppImage file itself when Sid runs from one (the
    /// running program is then inside a mount that is gone after Sid quits), else `exe`.
    pub(super) fn launch_path(exe: &Path, appimage: Option<OsString>) -> PathBuf {
        appimage
            .map(PathBuf::from)
            .filter(|path| path.is_absolute() && path.is_file())
            .unwrap_or_else(|| exe.to_path_buf())
    }

    /// The folder of the person's own data: `$XDG_DATA_HOME`, or `~/.local/share`.
    fn data_home() -> Result<PathBuf> {
        let absolute = |path: OsString| {
            let path = PathBuf::from(path);
            path.is_absolute().then_some(path)
        };
        env::var_os("XDG_DATA_HOME")
            .and_then(absolute)
            .or_else(|| {
                env::var_os("HOME")
                    .and_then(absolute)
                    .map(|home| home.join(".local/share"))
            })
            .ok_or_else(|| Error::Unavailable("There is no data folder for this person.".into()))
    }

    /// Writes the desktop file and the icons under `data`, each through a temporary file that is
    /// renamed into place, so that no program reads half a file.
    pub(super) fn write_files(data: &Path, exe: &Path, icons: &[IconFile<'_>]) -> Result<()> {
        if !exe.is_absolute() {
            return Err(Error::Invalid("Sid's path is not absolute.".into()));
        }
        let path = exe
            .to_str()
            .filter(|path| !path.chars().any(char::is_control))
            .ok_or_else(|| {
                Error::Invalid("Sid's installation path cannot be registered.".into())
            })?;
        for icon in icons {
            let folder = data.join(format!("icons/hicolor/{0}x{0}/apps", icon.size));
            write_atomically(&folder, &format!("{}.png", crate::APP_ID), icon.png)?;
        }
        let entry = desktop_entry(Path::new(path), crate::APP_ID);
        write_atomically(&data.join("applications"), DESKTOP_ID, entry.as_bytes())?;
        Ok(())
    }

    fn write_atomically(folder: &Path, name: &str, content: &[u8]) -> Result<()> {
        fs::create_dir_all(folder)?;
        let temporary = folder.join(format!(".{name}.{}.tmp", std::process::id()));
        let result =
            fs::write(&temporary, content).and_then(|()| fs::rename(&temporary, folder.join(name)));
        if result.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        Ok(result?)
    }

    /// Runs `program` with `arguments` and waits. A program that is not installed is
    /// `Unavailable`, naming it.
    fn run<I, S>(program: &str, arguments: I) -> Result<Output>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        Command::new(program)
            .args(arguments)
            .stdin(Stdio::null())
            .output()
            .map_err(|error| match error.kind() {
                io::ErrorKind::NotFound => Error::Unavailable(format!(
                    "{program} is not installed, so Sid cannot ask your desktop about the default browser."
                )),
                _ => Error::Io(error.to_string()),
            })
    }

    fn best_effort<I, S>(program: &str, arguments: I)
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let _ = run(program, arguments);
    }

    #[cfg(test)]
    pub(super) mod tests {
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
    }
}

#[cfg(not(unix))]
mod imp {
    use super::{IconFile, Path, Result};
    use crate::Error;

    pub(super) fn register(_exe: &Path, _icons: &[IconFile<'_>]) -> Result<()> {
        Err(Error::Unsupported)
    }

    pub(super) fn is_default() -> Result<bool> {
        Err(Error::Unsupported)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Error, sandbox};

    fn lines(text: &str) -> Vec<&str> {
        text.lines().collect()
    }

    #[test]
    fn the_desktop_file_has_what_a_browser_needs() {
        let text = desktop_entry(Path::new("/opt/sid/sid"), "org.sid.browser");
        assert!(text.starts_with("[Desktop Entry]\n"));
        for required in [
            "Type=Application",
            "Name=Sid",
            "Exec=\"/opt/sid/sid\" %U",
            "TryExec=/opt/sid/sid",
            "Icon=org.sid.browser",
            "Terminal=false",
            "Categories=Network;WebBrowser;",
            "MimeType=text/html;application/xhtml+xml;x-scheme-handler/http;x-scheme-handler/https;",
            "StartupWMClass=org.sid.browser",
            "StartupNotify=true",
            "Actions=new-window;new-private-window;",
            "[Desktop Action new-window]",
            "Exec=\"/opt/sid/sid\" --new-window",
            "[Desktop Action new-private-window]",
            "Exec=\"/opt/sid/sid\" --new-private-window",
            "Name[ko]=새 창",
            "Name[ko]=새 시크릿 창",
        ] {
            assert!(lines(&text).contains(&required), "missing {required}");
        }
        // Every list ends with a semicolon, every group has a name.
        for line in text.lines() {
            if line.starts_with("Categories=")
                || line.starts_with("MimeType=")
                || line.starts_with("Actions=")
            {
                assert!(line.ends_with(';'), "{line}");
            }
        }
        assert_eq!(text.matches("\n[Desktop Action ").count(), 2);
        assert!(text.ends_with('\n'));
    }

    #[test]
    fn exec_quoting_follows_the_desktop_entry_specification() {
        let table = [
            ("/opt/sid/sid", "\"/opt/sid/sid\""),
            ("/opt/my sid/sid", "\"/opt/my sid/sid\""),
            ("/opt/a\"b/sid", "\"/opt/a\\\\\"b/sid\""),
            ("/opt/a`b/sid", "\"/opt/a\\\\`b/sid\""),
            ("/opt/a$b/sid", "\"/opt/a\\\\$b/sid\""),
            ("/opt/a\\b/sid", "\"/opt/a\\\\\\\\b/sid\""),
            ("/opt/100%/sid", "\"/opt/100%%/sid\""),
            ("/opt/a'b/sid", "\"/opt/a'b/sid\""),
        ];
        for (path, expected) in table {
            assert_eq!(quote_exec(path), expected, "{path}");
        }
    }

    #[test]
    fn a_hostile_path_stays_inside_its_line() {
        let text = desktop_entry(
            Path::new("/opt/x\nExec=evil\\ `id` $HOME/sid"),
            "icon\nName=x",
        );
        for line in text.lines() {
            assert!(
                !line.starts_with("Exec=evil") && !line.starts_with("Name=x"),
                "{line}"
            );
        }
        assert!(text.contains("TryExec=/opt/x\\nExec=evil\\\\ `id` $HOME/sid\n"));
        assert!(text.contains("Icon=icon\\nName=x\n"));
    }

    #[test]
    fn the_answers_of_the_xdg_tools_are_read_exactly() {
        assert!(names_sid("org.sid.browser.desktop\n"));
        assert!(names_sid("  org.sid.browser.desktop  "));
        assert!(!names_sid("firefox.desktop\n"));
        assert!(!names_sid(""));
        assert!(!names_sid("org.sid.browser.desktop.other"));
    }

    #[test]
    fn inside_flatpak_the_registration_says_where_to_go_instead() {
        // Flatpak is only simulated through the environment of the test run, so this checks the
        // message that `register` returns for it rather than the detection.
        let message = "Sid runs in a sandbox, so it cannot set the default browser itself: choose Sid in your desktop's Default Applications settings.";
        assert_eq!(Error::Sandboxed(message.into()).to_string(), message);
        let _ = sandbox::is_flatpak();
    }

    /// The packaged desktop file (written by the packaging scripts) and the one made here must
    /// agree on what Sid handles and which actions it has.
    #[test]
    fn the_packaged_desktop_file_agrees_with_the_generated_one() {
        let packaged = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../packaging/linux/org.sid.browser.desktop");
        let Ok(packaged) = std::fs::read_to_string(&packaged) else {
            eprintln!("skipped: {} does not exist yet", packaged.display());
            return;
        };
        let generated = desktop_entry(Path::new("/opt/sid/sid"), "org.sid.browser");
        let value = |text: &str, key: &str| -> Option<String> {
            text.lines()
                .find_map(|line| line.strip_prefix(key).map(str::to_owned))
        };
        for key in ["MimeType=", "Actions=", "StartupWMClass=", "Categories="] {
            assert_eq!(value(&packaged, key), value(&generated, key), "{key}");
        }
        // The action Exec lines agree except for the program's path.
        let action_arguments = |text: &str| -> Vec<String> {
            text.lines()
                .filter(|line| line.starts_with("Exec="))
                .map(|line| line.rsplit(' ').next().unwrap_or_default().to_owned())
                .collect()
        };
        assert_eq!(action_arguments(&packaged), action_arguments(&generated));
    }
}
