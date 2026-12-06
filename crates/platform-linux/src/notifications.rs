//! Desktop notifications (`org.freedesktop.Notifications`), for what a website shows through the
//! Notification API. The notification carries Sid's desktop-entry hint, so the desktop groups it
//! under Sid and shows Sid's icon.

#[cfg(not(unix))]
use crate::Error;
use crate::Result;

/// Shows a notification and returns its id. `replaces_id` is the id of an earlier notification to
/// replace in place (what a web notification's `tag` asks for), or 0 for a new one.
///
/// `body` is plain text. When the notification server supports markup in the body (its
/// capabilities list `body-markup`) the characters `&`, `<` and `>` are escaped, so that a page
/// cannot pass links or formatting off as its own.
pub fn show(app_name: &str, summary: &str, body: &str, replaces_id: u32) -> Result<u32> {
    #[cfg(unix)]
    {
        let connection = crate::dbus::session(crate::dbus::CALL_TIMEOUT)?;
        client::notify(
            &connection,
            Some(client::BUS_NAME),
            app_name,
            summary,
            body,
            replaces_id,
        )
    }
    #[cfg(not(unix))]
    {
        let _ = (app_name, summary, body, replaces_id);
        Err(Error::Unsupported)
    }
}

/// The text with the characters of the notification markup escaped.
fn escape_markup(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(unix)]
mod client {
    use std::collections::HashMap;

    use zbus::{blocking::Connection, zvariant::Value};

    use super::escape_markup;
    use crate::{APP_ID, Result, dbus::call_error};

    pub(super) const BUS_NAME: &str = "org.freedesktop.Notifications";
    const PATH: &str = "/org/freedesktop/Notifications";

    pub(super) fn notify(
        connection: &Connection,
        destination: Option<&'static str>,
        app_name: &str,
        summary: &str,
        body: &str,
        replaces_id: u32,
    ) -> Result<u32> {
        let capabilities: Vec<String> = connection
            .call_method(destination, PATH, Some(BUS_NAME), "GetCapabilities", &())
            .and_then(|reply| reply.body().deserialize())
            .map_err(|error| call_error("Notifications.GetCapabilities", error))?;
        let body = if capabilities.iter().any(|name| name == "body-markup") {
            escape_markup(body)
        } else {
            body.to_owned()
        };
        let hints = HashMap::from([("desktop-entry", Value::from(APP_ID))]);
        connection
            .call_method(
                destination,
                PATH,
                Some(BUS_NAME),
                "Notify",
                &(
                    app_name,
                    replaces_id,
                    "",
                    summary,
                    body.as_str(),
                    Vec::<&str>::new(),
                    hints,
                    -1i32,
                ),
            )
            .and_then(|reply| reply.body().deserialize())
            .map_err(|error| call_error("Notifications.Notify", error))
    }

    #[cfg(test)]
    mod tests {
        use std::{
            os::unix::net::UnixStream,
            sync::{Arc, Mutex},
            thread,
        };

        use zbus::{Guid, blocking::connection::Builder, interface, zvariant::OwnedValue};

        use super::*;

        type Seen = Arc<Mutex<Vec<(String, u32, String, String, HashMap<String, String>, i32)>>>;

        struct Mock {
            markup: bool,
            seen: Seen,
        }

        #[interface(name = "org.freedesktop.Notifications")]
        impl Mock {
            fn get_capabilities(&self) -> Vec<String> {
                let mut capabilities = vec!["body".to_owned()];
                if self.markup {
                    capabilities.push("body-markup".into());
                }
                capabilities
            }

            #[allow(clippy::too_many_arguments)]
            fn notify(
                &self,
                app_name: String,
                replaces_id: u32,
                _app_icon: String,
                summary: String,
                body: String,
                actions: Vec<String>,
                hints: HashMap<String, OwnedValue>,
                expire_timeout: i32,
            ) -> u32 {
                assert!(actions.is_empty());
                let hints = hints
                    .into_iter()
                    .map(|(name, value)| (name, String::try_from(value).unwrap()))
                    .collect();
                let mut seen = self.seen.lock().unwrap();
                seen.push((app_name, replaces_id, summary, body, hints, expire_timeout));
                if replaces_id == 0 { 41 } else { replaces_id }
            }
        }

        fn run(markup: bool, replaces_id: u32, body: &str) -> (u32, Seen) {
            let seen: Seen = Arc::default();
            let (server_socket, client_socket) = UnixStream::pair().unwrap();
            let served = Mock {
                markup,
                seen: seen.clone(),
            };
            let server = thread::spawn(move || {
                Builder::async_io_unix_stream(server_socket)
                    .server(Guid::generate())
                    .unwrap()
                    .p2p()
                    .serve_at(PATH, served)
                    .unwrap()
                    .build()
                    .unwrap()
            });
            let connection = Builder::async_io_unix_stream(client_socket)
                .p2p()
                .build()
                .unwrap();
            let _server = server.join().unwrap();
            let id = notify(&connection, None, "Sid", "example.com", body, replaces_id).unwrap();
            (id, seen)
        }

        #[test]
        fn a_notification_names_sid_and_asks_for_the_servers_default_timeout() {
            let (id, seen) = run(false, 0, "Hello <b>there</b> & you");
            assert_eq!(id, 41);
            let seen = seen.lock().unwrap();
            assert_eq!(
                seen[0],
                (
                    "Sid".to_owned(),
                    0,
                    "example.com".to_owned(),
                    // A server without markup shows the text as it is.
                    "Hello <b>there</b> & you".to_owned(),
                    HashMap::from([("desktop-entry".to_owned(), "org.sid.browser".to_owned())]),
                    -1
                )
            );
        }

        #[test]
        fn markup_is_escaped_where_the_server_would_read_it() {
            let (_, seen) = run(
                true,
                0,
                "<a href=\"https://evil.example\">click</a> & <b>go</b>",
            );
            assert_eq!(
                seen.lock().unwrap()[0].3,
                "&lt;a href=\"https://evil.example\"&gt;click&lt;/a&gt; &amp; &lt;b&gt;go&lt;/b&gt;"
            );
        }

        #[test]
        fn a_tagged_notification_replaces_the_earlier_one() {
            let (id, seen) = run(false, 7, "again");
            assert_eq!(id, 7);
            assert_eq!(seen.lock().unwrap()[0].1, 7);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::escape_markup;

    #[test]
    fn the_three_markup_characters_are_escaped_once() {
        assert_eq!(escape_markup("a & b < c > d"), "a &amp; b &lt; c &gt; d");
        assert_eq!(escape_markup("&lt;"), "&amp;lt;");
        assert_eq!(escape_markup("plain 한글"), "plain 한글");
    }
}
