//! The apps of a profile: what Settings > Web Apps asks for (a site added, opened, renamed, given
//! a launcher, taken away) and "Open Site as App" for the page that is open. The rules of the list
//! are `browser_core::web_apps`; the windows and the launcher files are `app::web_apps`.

use browser_core::web_apps;
use gpui::Context;

use super::BrowserWindow;

/// A change asked for on the Web Apps page.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum WebAppEdit {
    /// A site as an app; the launcher is made with it.
    Add {
        name: String,
        address: String,
    },
    Open(String),
    Rename {
        id: String,
        name: String,
    },
    /// Makes the launcher again, or for the first time.
    Launcher(String),
    Remove(String),
}

impl WebAppEdit {
    pub(crate) fn parse<'a>(action: &str, field: &'a dyn Fn(&str) -> &'a str) -> Option<Self> {
        let value = field("value").trim();
        let id = |text: &str| {
            let text = text.trim();
            (!text.is_empty()
                && text.len() <= 20
                && text.bytes().all(|byte| byte.is_ascii_hexdigit()))
            .then(|| text.to_owned())
        };
        let name = |text: &str| {
            text.trim()
                .chars()
                .take(web_apps::LONGEST_NAME)
                .collect::<String>()
        };
        Some(match action {
            "webapp-add" => Self::Add {
                name: name(field("name")),
                address: web_apps::app_address(field("address"))?,
            },
            "webapp-open" => Self::Open(id(value)?),
            "webapp-rename" => Self::Rename {
                id: id(field("id"))?,
                name: name(field("name")),
            },
            "webapp-launcher" => Self::Launcher(id(value)?),
            "webapp-remove" => Self::Remove(id(value)?),
            _ => return None,
        })
    }
}

impl BrowserWindow {
    /// Opens the page that is open as an app: it is added to the profile's list, given a launcher
    /// and shown in a window of its own.
    pub(crate) fn open_site_as_app(&mut self, cx: &mut Context<Self>) {
        let Some((title, address)) = self
            .tabs
            .active()
            .map(|tab| (tab.title.clone(), tab.address.clone()))
        else {
            return;
        };
        self.edit_web_apps(
            WebAppEdit::Add {
                name: title,
                address,
            },
            true,
            cx,
        );
    }

    /// Carries out a change asked for on the Web Apps page.
    pub(crate) fn edit_web_apps(&mut self, edit: WebAppEdit, open: bool, cx: &mut Context<Self>) {
        let Some(profile) = self.kind.id() else {
            return;
        };
        let done = match edit {
            WebAppEdit::Add { name, address } => {
                match web_apps::add(&mut self.profile.web_apps, &name, &address) {
                    Some(at) => {
                        let app = self.profile.web_apps[at].clone();
                        self.save_profile();
                        self.make_launcher(profile, &app);
                        if open
                            && let Err(error) = crate::app::web_apps::open(profile, app, true, cx)
                        {
                            self.internal_pages
                                .status(format!("Could not open the app: {error}"), true);
                        }
                        true
                    }
                    None => {
                        self.internal_pages
                            .status("This site cannot be opened as an app.", true);
                        self.publish_internal_pages(cx);
                        self.refresh_settings_page();
                        return;
                    }
                }
            }
            WebAppEdit::Open(id) => match web_apps::find(&self.profile.web_apps, &id).cloned() {
                Some(app) => {
                    if let Err(error) = crate::app::web_apps::open(profile, app, true, cx) {
                        self.internal_pages
                            .status(format!("Could not open the app: {error}"), true);
                    }
                    true
                }
                None => false,
            },
            WebAppEdit::Rename { id, name } => {
                let before = web_apps::find(&self.profile.web_apps, &id).cloned();
                match before {
                    Some(before) if web_apps::rename(&mut self.profile.web_apps, &id, &name) => {
                        // The launcher is named for the app: it follows the name.
                        let launched = crate::app::web_apps::launcher_path(&before)
                            .is_some_and(|path| path.exists());
                        if launched
                            && let Some(after) =
                                web_apps::find(&self.profile.web_apps, &id).cloned()
                        {
                            let _ = crate::app::web_apps::remove_launcher(&before);
                            self.make_launcher(profile, &after);
                        }
                        self.save_profile();
                        true
                    }
                    _ => false,
                }
            }
            WebAppEdit::Launcher(id) => {
                match web_apps::find(&self.profile.web_apps, &id).cloned() {
                    Some(app) => {
                        self.make_launcher(profile, &app);
                        true
                    }
                    None => false,
                }
            }
            WebAppEdit::Remove(id) => match web_apps::remove(&mut self.profile.web_apps, &id) {
                Some(app) => {
                    let _ = crate::app::web_apps::remove_launcher(&app);
                    self.save_profile();
                    self.internal_pages.status("The app was removed.", false);
                    true
                }
                None => false,
            },
        };
        if !done {
            self.internal_pages
                .status("The apps changed meanwhile: nothing was done.", true);
        }
        self.publish_internal_pages(cx);
        self.refresh_settings_page();
        cx.notify();
    }

    /// Writes the launcher of an app and says where it is, or why it could not be made.
    fn make_launcher(&mut self, profile: u64, app: &browser_core::WebApp) {
        match crate::app::web_apps::create_launcher(profile, app) {
            Ok(path) => self
                .internal_pages
                .status(format!("The shortcut is at {}.", path.display()), false),
            Err(error) => self
                .internal_pages
                .status(format!("The shortcut could not be made: {error}"), true),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(action: &str, pairs: &'static [(&'static str, &'static str)]) -> Option<WebAppEdit> {
        let field = move |name: &str| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map_or("", |(_, value)| *value)
        };
        WebAppEdit::parse(action, &field)
    }

    #[test]
    fn page_forms_become_changes_to_the_list_of_apps() {
        assert_eq!(
            parse(
                "webapp-add",
                &[
                    ("name", "  Mail "),
                    ("address", "https://mail.example.com/")
                ]
            ),
            Some(WebAppEdit::Add {
                name: "Mail".into(),
                address: "https://mail.example.com/".into()
            })
        );
        // Only a web address is a site to open as an app.
        assert_eq!(
            parse(
                "webapp-add",
                &[("name", "x"), ("address", "javascript:alert(1)")]
            ),
            None
        );
        assert_eq!(parse("webapp-add", &[("name", "x"), ("address", "")]), None);
        assert_eq!(
            parse("webapp-open", &[("value", "00ff00ff00")]),
            Some(WebAppEdit::Open("00ff00ff00".into()))
        );
        // An app is named by the id of its address, which is hexadecimal and short.
        assert_eq!(parse("webapp-open", &[("value", "../etc")]), None);
        assert_eq!(parse("webapp-remove", &[("value", "")]), None);
        assert_eq!(
            parse("webapp-rename", &[("id", "abc123"), ("name", " Work ")]),
            Some(WebAppEdit::Rename {
                id: "abc123".into(),
                name: "Work".into()
            })
        );
        assert_eq!(
            parse("webapp-launcher", &[("value", "abc123")]),
            Some(WebAppEdit::Launcher("abc123".into()))
        );
        assert_eq!(parse("webapp-other", &[("value", "abc123")]), None);
    }
}
