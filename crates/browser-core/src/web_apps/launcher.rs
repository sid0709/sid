//! What a launcher says: its address, its script and its desktop files.

use super::*;

/// The host of the address a launcher hands to a running Sid on a system that opens a program by
/// addresses (macOS): `https://sid-app.invalid/open?url=<the app's address>`. `.invalid` never
/// names a site, so the address cannot be mistaken for one, and it needs no scheme of its own.
pub const LAUNCH_HOST: &str = "sid-app.invalid";

// --- What a launcher says ---------------------------------------------------------------------

/// The address a launcher hands to a Sid that is running: the app's address, and the profile it
/// belongs to, inside an address of Sid's own that no site has.
pub fn launch_address(app_address: &str, profile: u64) -> String {
    let encoded: String = url::form_urlencoded::byte_serialize(app_address.as_bytes()).collect();
    format!("https://{LAUNCH_HOST}/open?url={encoded}&profile={profile}")
}

/// The app address and the profile a launcher's address carries, when it is one and carries a web
/// address. A launcher without a profile means the first.
pub fn from_launch_address(address: &str) -> Option<(String, u64)> {
    let url = Url::parse(address).ok()?;
    if url.host_str() != Some(LAUNCH_HOST) || url.path() != "/open" {
        return None;
    }
    let mut app = None;
    let mut profile = 0;
    for (key, value) in url.query_pairs() {
        match key.as_ref() {
            "url" => app = app_address(&value),
            "profile" => profile = value.parse().unwrap_or(0),
            _ => {}
        }
    }
    Some((app?, profile))
}

/// A word for a single-quoted shell string.
fn shell_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

/// The program of a macOS launcher: it asks the Sid at `sid_app` (the `.app` folder) to open the
/// app. `open` starts Sid when it is not running and gives the address to the one that is.
pub fn launcher_script(sid_app: &str, app_address: &str, profile: u64) -> String {
    format!(
        "#!/bin/sh\nexec /usr/bin/open -a {} {}\n",
        shell_quote(sid_app),
        shell_quote(&launch_address(app_address, profile)),
    )
}

fn xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// The `Info.plist` of a macOS launcher: no Dock icon and no menu of its own, since it only
/// starts the app and ends.
pub fn launcher_plist(name: &str, bundle_id: &str, icon_file: Option<&str>) -> String {
    let icon = icon_file.map_or_else(String::new, |file| {
        format!(
            "\t<key>CFBundleIconFile</key>\n\t<string>{}</string>\n",
            xml(file)
        )
    });
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
<plist version=\"1.0\">\n<dict>\n\
\t<key>CFBundleName</key>\n\t<string>{name}</string>\n\
\t<key>CFBundleDisplayName</key>\n\t<string>{name}</string>\n\
\t<key>CFBundleIdentifier</key>\n\t<string>{id}</string>\n\
\t<key>CFBundleExecutable</key>\n\t<string>launch</string>\n\
\t<key>CFBundlePackageType</key>\n\t<string>APPL</string>\n\
\t<key>CFBundleVersion</key>\n\t<string>1</string>\n\
\t<key>LSUIElement</key>\n\t<true/>\n\
{icon}</dict>\n</plist>\n",
        name = xml(name),
        id = xml(bundle_id),
    )
}

/// One `Exec` argument quoted for the Desktop Entry specification: in double quotes, with the
/// double quote, backtick, dollar sign and backslash escaped (each backslash twice more, because
/// the file's own string escapes apply first), and `%` written `%%` so that it is no field code.
fn exec_argument(argument: &str) -> String {
    let mut quoted = String::with_capacity(argument.len() + 2);
    quoted.push('"');
    for character in argument.chars() {
        match character {
            '\\' => quoted.push_str("\\\\\\\\"),
            '"' => quoted.push_str("\\\\\""),
            '`' => quoted.push_str("\\\\`"),
            '$' => quoted.push_str("\\\\$"),
            '%' => quoted.push_str("%%"),
            '\n' | '\r' => quoted.push(' '),
            other => quoted.push(other),
        }
    }
    quoted.push('"');
    quoted
}

/// A value of a desktop file: a line, with a backslash and a newline escaped.
fn desktop_value(text: &str) -> String {
    text.replace('\\', "\\\\").replace(['\n', '\r'], " ")
}

/// The desktop file of an app on Linux, which starts the `sid` program at `exec` with the app's
/// address. `window_class` is what the app's windows are named by (`StartupWMClass`), so that the
/// desktop groups them under this launcher.
pub fn desktop_entry(
    name: &str,
    exec: &str,
    app_address: &str,
    profile: u64,
    icon: &str,
    window_class: &str,
) -> String {
    format!(
        "[Desktop Entry]\n\
Type=Application\n\
Version=1.5\n\
Name={name}\n\
Comment={comment}\n\
Exec={exec} {argument} --app-profile={profile}\n\
Icon={icon}\n\
Terminal=false\n\
Categories=Network;WebBrowser;\n\
StartupWMClass={class}\n\
StartupNotify=true\n",
        name = desktop_value(name),
        comment = desktop_value(app_address),
        exec = exec_argument(exec),
        argument = exec_argument(&format!("--app={app_address}")),
        icon = desktop_value(icon),
        class = desktop_value(window_class),
    )
}

/// A file name that is safe on every system, from an app's name.
pub fn file_stem(name: &str) -> String {
    let stem: String = name
        .chars()
        .map(|character| {
            if character.is_control() || "/\\:*?\"<>|".contains(character) {
                '_'
            } else {
                character
            }
        })
        .collect();
    let stem = stem.trim().trim_matches('.');
    if stem.is_empty() {
        "Sid app".to_owned()
    } else {
        stem.chars().take(60).collect()
    }
}
