use super::*;

#[cfg(target_os = "macos")]
pub(super) fn open_system_settings(default_browser: bool, cx: &gpui::App) {
    let page = if default_browser {
        "x-apple.systempreferences:com.apple.Desktop-Settings.extension"
    } else {
        "x-apple.systempreferences:com.apple.Network-Settings.extension"
    };
    cx.open_url(page);
}

#[cfg(target_os = "windows")]
pub(super) fn open_system_settings(default_browser: bool, cx: &gpui::App) {
    cx.open_url(if default_browser {
        "ms-settings:defaultapps"
    } else {
        "ms-settings:network-proxy"
    });
}

#[cfg(target_os = "linux")]
pub(super) fn open_system_settings(default_browser: bool, cx: &gpui::App) {
    let desktop = std::env::var("XDG_CURRENT_DESKTOP")
        .unwrap_or_default()
        .to_ascii_lowercase();
    let (control, panel) = if desktop.contains("kde") {
        (
            "systemsettings",
            if default_browser {
                "kcm_componentchooser"
            } else {
                "kcm_proxy"
            },
        )
    } else {
        (
            "gnome-control-center",
            if default_browser {
                "default-apps"
            } else {
                "network"
            },
        )
    };
    cx.spawn(async move |cx| {
        let result = cx
            .background_spawn(
                async move { std::process::Command::new(control).arg(panel).status() },
            )
            .await;
        if let Err(error) = result {
            eprintln!("Sid: could not open system settings: {error}");
        }
    })
    .detach();
}

/// The CEF license packaging puts with the app: in the bundle's resources on macOS, beside the
/// program elsewhere. None for a build run from Cargo's folder.
pub(super) fn license_file() -> Option<PathBuf> {
    let program = std::env::current_exe().ok()?;
    let folder = program.parent()?;
    let candidates = [
        folder.join("../Resources/CEF/LICENSE.txt"),
        folder.join("CEF-LICENSE.txt"),
    ];
    candidates.into_iter().find(|file| file.is_file())
}
