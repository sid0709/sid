//! Web notifications as Windows toasts (`platform_windows::toast`), with the site's host in small
//! letters under the text, so a page cannot pass its text off as another site's or Sid's own.

use std::{fs, path::PathBuf, sync::Once, thread};

use platform_windows::toast::{self, Toast};

/// The sloth, as the picture beside a toast; Windows reads it from a file.
const ICON: &[u8] = include_bytes!("../../../../../assets/icon/AppIcon-Windows-64.png");

pub(super) fn show(site: &str, title: &str, body: &str, group: Option<&str>) {
    let [site, title, body] = [site, title, body].map(str::to_owned);
    let group = group.map(str::to_owned);
    // Naming the app writes the registry and a file, which must not hold up the window.
    let started = thread::Builder::new()
        .name("notification".into())
        .spawn(move || {
            static NAMED: Once = Once::new();
            NAMED.call_once(name_app);
            let shown = toast::show(&Toast {
                title: &title,
                body: &body,
                source: &site,
                tag: group.as_deref(),
            });
            if let Err(error) = shown {
                static REPORTED: Once = Once::new();
                REPORTED.call_once(|| {
                    eprintln!("Sid: a web notification was not shown: {error}");
                });
            }
        });
    if started.is_err() {
        eprintln!("Sid: could not start a thread to show a notification.");
    }
}

/// Windows shows toasts only for an app it knows the name of.
fn name_app() {
    let icon = icon_file();
    if let Err(error) = toast::register("Sid", icon.as_deref()) {
        eprintln!("Sid: could not register for Windows notifications: {error}");
    }
}

fn icon_file() -> Option<PathBuf> {
    let folder = crate::app::data_dir().ok()?;
    let file = folder.join("notification-icon.png");
    if fs::read(&file).ok().as_deref() != Some(ICON) {
        fs::create_dir_all(&folder).ok()?;
        fs::write(&file, ICON).ok()?;
    }
    Some(file)
}
