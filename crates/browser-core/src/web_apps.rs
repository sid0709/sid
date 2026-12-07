//! Sites opened as apps: a window of their own with no tabs and no address bar, started from a
//! launcher on the desktop. The list belongs to the profile (the app's windows use its cookies and
//! its settings); this holds the rules of the list and the text of the launchers, so that they can
//! be tested on any system. The windows and the files are the desktop's.

use serde::{Deserialize, Serialize};
use url::Url;

use crate::{NEW_TAB, web_address};

/// Apps in a profile.
pub const MAX_APPS: usize = 100;
/// The longest an app's name may be, in characters.
pub const LONGEST_NAME: usize = 80;
/// The host of the address a launcher hands to a running Sid on a system that opens a program by
/// addresses (macOS): `https://sid-app.invalid/open?url=<the app's address>`. `.invalid` never
/// names a site, so the address cannot be mistaken for one, and it needs no scheme of its own.
pub const LAUNCH_HOST: &str = "sid-app.invalid";

/// Where an app's window was left, in points.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppBounds {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl AppBounds {
    /// The smallest and largest a window may be made.
    pub const SMALLEST: (i32, i32) = (320, 240);
    pub const LARGEST: (i32, i32) = (8192, 6144);

    /// The bounds with a size that is a window's: not smaller than the smallest, not larger than
    /// a screen could hold; a place that is not a number is left at the corner.
    pub fn clamped(self) -> Self {
        Self {
            x: self.x.clamp(-16_384, 16_384),
            y: self.y.clamp(-16_384, 16_384),
            width: self.width.clamp(Self::SMALLEST.0, Self::LARGEST.0),
            height: self.height.clamp(Self::SMALLEST.1, Self::LARGEST.1),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WebApp {
    /// Names the app in launchers and files: made from its address, so it is the same wherever
    /// the app is made.
    pub id: String,
    pub name: String,
    /// The address the app opens at.
    pub url: String,
    /// Where its window was left; none until it has been moved or sized.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bounds: Option<AppBounds>,
}

impl WebApp {
    /// The origin the app's window stays on: the page it opens at.
    pub fn origin(&self) -> Option<String> {
        origin_of(&self.url)
    }
}

/// An address as an app keeps it: a web address, the start page excluded.
pub fn app_address(address: &str) -> Option<String> {
    web_address(address.trim()).filter(|address| address != NEW_TAB)
}

/// The origin of a web address, as `https://example.com`.
pub fn origin_of(address: &str) -> Option<String> {
    let url = Url::parse(address).ok()?;
    matches!(url.scheme(), "http" | "https")
        .then(|| url.origin().ascii_serialization())
        .filter(|origin| origin != "null")
}

/// Whether following `address` from a page of an app whose origin is `scope` would leave the
/// app: a web address of another origin.
pub fn leaves(scope: &str, address: &str) -> bool {
    origin_of(address).is_some_and(|origin| origin != scope)
}

/// A short name for an address that stays the same: the first ten digits of its FNV-1a hash.
pub fn app_id(address: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in address.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}")[..10].to_owned()
}

fn checked_name(name: &str, address: &str) -> String {
    let name: String = name
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(LONGEST_NAME)
        .collect();
    if !name.is_empty() {
        return name;
    }
    // Without a name, the site's own: its host, without the `www.` every site has.
    Url::parse(address)
        .ok()
        .and_then(|url| {
            url.host_str()
                .map(|host| host.trim_start_matches("www.").to_owned())
        })
        .unwrap_or_else(|| address.to_owned())
}

/// Makes an app of a site. Its place in the list; the place of the one that is there already
/// when the site is; none when it is not a web address or there are too many.
pub fn add(apps: &mut Vec<WebApp>, name: &str, address: &str) -> Option<usize> {
    let url = app_address(address)?;
    let id = app_id(&url);
    if let Some(found) = apps.iter().position(|app| app.id == id) {
        return Some(found);
    }
    if apps.len() >= MAX_APPS {
        return None;
    }
    apps.push(WebApp {
        name: checked_name(name, &url),
        id,
        url,
        bounds: None,
    });
    Some(apps.len() - 1)
}

pub fn find<'a>(apps: &'a [WebApp], id: &str) -> Option<&'a WebApp> {
    apps.iter().find(|app| app.id == id)
}

pub fn rename(apps: &mut [WebApp], id: &str, name: &str) -> bool {
    let Some(app) = apps.iter_mut().find(|app| app.id == id) else {
        return false;
    };
    let url = app.url.clone();
    app.name = checked_name(name, &url);
    true
}

pub fn remove(apps: &mut Vec<WebApp>, id: &str) -> Option<WebApp> {
    let at = apps.iter().position(|app| app.id == id)?;
    Some(apps.remove(at))
}

/// Remembers where an app's window was left.
pub fn set_bounds(apps: &mut [WebApp], id: &str, bounds: AppBounds) -> bool {
    let bounds = bounds.clamped();
    match apps.iter_mut().find(|app| app.id == id) {
        Some(app) if app.bounds != Some(bounds) => {
            app.bounds = Some(bounds);
            true
        }
        _ => false,
    }
}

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

#[cfg(test)]
mod tests {
    use super::*;

    fn apps() -> Vec<WebApp> {
        let mut apps = Vec::new();
        add(&mut apps, "Mail", "https://mail.example.com/inbox").unwrap();
        add(&mut apps, "", "https://www.docs.example.org/").unwrap();
        apps
    }

    #[test]
    fn an_app_is_made_of_a_web_address_and_kept_once() {
        let mut apps = apps();
        assert_eq!(apps[0].name, "Mail");
        assert_eq!(
            apps[1].name, "docs.example.org",
            "no name: the site's host without www."
        );
        assert_eq!(
            add(&mut apps, "Again", "https://mail.example.com/inbox"),
            Some(0)
        );
        assert_eq!(apps.len(), 2);
        for refused in [
            "javascript:alert(1)",
            "about:blank",
            "sid://settings",
            "file:///etc/passwd",
            "not an address",
            "",
        ] {
            assert_eq!(add(&mut apps, "x", refused), None, "{refused}");
        }
        assert_eq!(apps.len(), 2);
        // A name is one line and not longer than it may be.
        let long = format!("  a\n\tb {} ", "c".repeat(300));
        let at = add(&mut apps, &long, "https://long.example/").unwrap();
        assert!(apps[at].name.starts_with("a b c"));
        assert_eq!(apps[at].name.chars().count(), LONGEST_NAME);
    }

    #[test]
    fn the_name_of_an_app_follows_its_address_and_there_are_never_too_many() {
        assert_eq!(app_id("https://a.example/"), app_id("https://a.example/"));
        assert_ne!(app_id("https://a.example/"), app_id("https://b.example/"));
        assert_eq!(app_id("https://a.example/").len(), 10);
        let mut apps = Vec::new();
        for number in 0..MAX_APPS {
            assert!(add(&mut apps, "", &format!("https://site{number}.example/")).is_some());
        }
        assert_eq!(add(&mut apps, "", "https://one-more.example/"), None);
    }

    #[test]
    fn apps_are_renamed_removed_and_remember_where_their_window_was() {
        let mut apps = apps();
        let id = apps[0].id.clone();
        assert!(rename(&mut apps, &id, "  Work   mail "));
        assert_eq!(apps[0].name, "Work mail");
        assert!(rename(&mut apps, &id, ""));
        assert_eq!(apps[0].name, "mail.example.com");
        assert!(!rename(&mut apps, "nope", "x"));
        let bounds = AppBounds {
            x: 10,
            y: 20,
            width: 100,
            height: 50_000,
        };
        assert!(set_bounds(&mut apps, &id, bounds));
        let kept = apps[0].bounds.unwrap();
        assert_eq!(
            (kept.x, kept.y, kept.width, kept.height),
            (10, 20, 320, 6144)
        );
        // The same place again is no change.
        assert!(!set_bounds(&mut apps, &id, bounds));
        assert!(!set_bounds(&mut apps, "nope", bounds));
        assert_eq!(
            remove(&mut apps, &id).map(|app| app.url),
            Some("https://mail.example.com/inbox".into())
        );
        assert!(remove(&mut apps, &id).is_none());
        assert_eq!(apps.len(), 1);
    }

    #[test]
    fn a_link_leaves_the_app_when_it_is_another_origin() {
        let scope = origin_of("https://mail.example.com/inbox").unwrap();
        assert_eq!(scope, "https://mail.example.com");
        assert!(!leaves(&scope, "https://mail.example.com/other?x=1#y"));
        assert!(leaves(&scope, "https://example.com/"));
        assert!(leaves(&scope, "https://accounts.example.com/login"));
        assert!(
            leaves(&scope, "http://mail.example.com/"),
            "another scheme is another origin"
        );
        assert!(leaves(&scope, "https://mail.example.com:8443/"));
        // What is not a web address is never a link away: it stays with the page that asked.
        assert!(!leaves(&scope, "about:blank"));
        assert!(!leaves(&scope, "sid://settings"));
        assert!(!leaves(&scope, "not an address"));
        assert_eq!(origin_of("file:///tmp/x"), None);
    }

    #[test]
    fn a_launcher_hands_over_the_address_of_its_app_and_nothing_else() {
        let address = "https://mail.example.com/inbox?a=1&b=two words#frag";
        let launch = launch_address(address, 3);
        assert!(launch.starts_with("https://sid-app.invalid/open?url="));
        assert!(launch.ends_with("&profile=3"));
        assert_eq!(
            from_launch_address(&launch),
            app_address(address).map(|address| (address, 3))
        );
        // One that names no profile is the first one's.
        assert_eq!(
            from_launch_address("https://sid-app.invalid/open?url=https%3A%2F%2Fa.example%2F"),
            Some(("https://a.example/".into(), 0))
        );
        // Only the address that names Sid's own host, and a web address in it, are taken.
        assert_eq!(
            from_launch_address("https://example.com/open?url=https%3A%2F%2Fa.example%2F"),
            None
        );
        assert_eq!(
            from_launch_address("https://sid-app.invalid/other?url=https%3A%2F%2Fa.example%2F"),
            None
        );
        assert_eq!(
            from_launch_address("https://sid-app.invalid/open?url=javascript%3Aalert%281%29"),
            None
        );
        assert_eq!(from_launch_address("https://sid-app.invalid/open"), None);
        assert_eq!(from_launch_address("nonsense"), None);
    }

    #[test]
    fn the_launcher_script_quotes_what_the_shell_would_otherwise_read() {
        let script = launcher_script(
            "/Applications/Sid's Browser.app",
            "https://a.example/?q=$(whoami)&b=`x`",
            2,
        );
        assert!(script.starts_with("#!/bin/sh\nexec /usr/bin/open -a '/Applications/Sid'\\''s Browser.app' 'https://sid-app.invalid/open?url="));
        // The address is percent-encoded, so `$`, backticks and quotes are not in it at all.
        let line = script.lines().nth(1).unwrap();
        let address = line.rsplit(" '").next().unwrap();
        assert!(!address.contains('$') && !address.contains('`') && !address.contains('('));
        assert!(script.ends_with("'\n"));
    }

    #[test]
    fn the_plist_names_the_launcher_and_escapes_what_it_holds() {
        let plist = launcher_plist("Tom & <Jerry>", "org.sid.webapp.abc", Some("icon.icns"));
        assert!(plist.contains("<string>Tom &amp; &lt;Jerry&gt;</string>"));
        assert!(plist.contains("<key>LSUIElement</key>\n\t<true/>"));
        assert!(plist.contains("<key>CFBundleIconFile</key>\n\t<string>icon.icns</string>"));
        assert!(plist.contains("<string>org.sid.webapp.abc</string>"));
        assert!(!launcher_plist("x", "y", None).contains("CFBundleIconFile"));
    }

    #[test]
    fn the_desktop_file_starts_sid_with_the_app_and_quotes_as_the_specification_asks() {
        let entry = desktop_entry(
            "Mail\nExec=evil",
            "/opt/Sid Browser/sid",
            "https://a.example/?x=100%&y=$HOME",
            2,
            "org.sid.browser",
            "org.sid.browser.webapp.abc",
        );
        assert!(entry.starts_with("[Desktop Entry]\nType=Application\n"));
        assert!(
            entry.contains("Name=Mail Exec=evil\n"),
            "a newline in a name stays inside it"
        );
        assert_eq!(entry.matches("\nExec=").count(), 1);
        assert!(entry.contains(
            "Exec=\"/opt/Sid Browser/sid\" \"--app=https://a.example/?x=100%%&y=\\\\$HOME\" --app-profile=2\n"
        ));
        assert!(entry.contains("StartupWMClass=org.sid.browser.webapp.abc\n"));
        assert!(entry.contains("Terminal=false\n"));
    }

    #[test]
    fn a_file_is_named_from_the_app_without_anything_a_system_refuses() {
        assert_eq!(file_stem("Mail"), "Mail");
        assert_eq!(file_stem("a/b\\c:d*e?f\"g<h>i|j"), "a_b_c_d_e_f_g_h_i_j");
        assert_eq!(file_stem(" .. "), "Sid app");
        assert_eq!(file_stem(&"x".repeat(200)).chars().count(), 60);
    }

    #[test]
    fn a_profile_without_apps_saves_as_it_did_and_the_list_round_trips() {
        let apps = apps();
        let text = serde_json::to_string(&apps).unwrap();
        assert!(!text.contains("bounds"), "{text}");
        let back: Vec<WebApp> = serde_json::from_str(&text).unwrap();
        assert_eq!(back, apps);
    }
}
