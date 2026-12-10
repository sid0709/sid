//! The client against a mock Secret Service, over a private socket pair instead of a session
//! bus. The mock declares the argument and reply types the specification gives, so a call the
//! client makes with another signature is refused by it, as a real service would refuse it.

mod mock;

use std::{
    collections::HashMap,
    os::unix::net::UnixStream,
    thread,
    time::Duration,
};

use zbus::{
    Guid,
    blocking::connection::Builder,
    interface,
    zvariant::{OwnedObjectPath, OwnedValue, Value},
};

use super::client::Client;
use crate::Error;
use mock::*;

#[test]
fn a_secret_is_stored_found_read_and_forgotten() {
    let setup = setup(|_| {});
    let client = setup.client();
    assert_eq!(
        client.load("org.sid.browser.test", "profile").unwrap(),
        None
    );
    assert!(!client.exists("org.sid.browser.test", "profile").unwrap());

    client
        .store("org.sid.browser.test", "profile", "Sid test key", b"first")
        .unwrap();
    assert!(client.exists("org.sid.browser.test", "profile").unwrap());
    assert_eq!(
        client
            .load("org.sid.browser.test", "profile")
            .unwrap()
            .as_deref(),
        Some(&b"first"[..])
    );
    // Another account of the same service is a different item.
    assert_eq!(client.load("org.sid.browser.test", "other").unwrap(), None);

    // Storing again replaces the item instead of adding another.
    client
        .store("org.sid.browser.test", "profile", "Sid test key", b"second")
        .unwrap();
    assert_eq!(
        client
            .load("org.sid.browser.test", "profile")
            .unwrap()
            .as_deref(),
        Some(&b"second"[..])
    );
    assert_eq!(lock(&setup.state).entries.len(), 1);

    client.delete("org.sid.browser.test", "profile").unwrap();
    assert_eq!(
        client.load("org.sid.browser.test", "profile").unwrap(),
        None
    );
    // Forgetting what is not there is not an error.
    client.delete("org.sid.browser.test", "profile").unwrap();
}

#[test]
fn an_item_has_the_attributes_secret_tool_gave_and_libsecrets_schema() {
    let setup = setup(|_| {});
    setup
        .client()
        .store(
            "org.sid.browser.vault",
            "abc:note",
            "Sid memory vault",
            b"v",
        )
        .unwrap();
    let state = lock(&setup.state);
    let entry = state.entries.values().next().unwrap();
    assert_eq!(entry.label, "Sid memory vault");
    assert_eq!(entry.content_type, "text/plain; charset=utf8");
    assert_eq!(
        entry.attributes,
        HashMap::from([
            ("service".to_owned(), "org.sid.browser.vault".to_owned()),
            ("account".to_owned(), "abc:note".to_owned()),
            (
                "xdg:schema".to_owned(),
                "org.freedesktop.Secret.Generic".to_owned()
            ),
        ])
    );
    let log = state.log.join("\n");
    assert!(log.contains("OpenSession plain"));
    assert!(log.contains(&format!("CreateItem replace=true session={SESSION}")));
}

#[test]
fn an_item_written_by_secret_tool_without_the_schema_is_found() {
    let setup = setup(|state| {
        state.next = 7;
        state.entries.insert(
            7,
            Entry {
                attributes: HashMap::from([
                    (
                        "service".to_owned(),
                        "org.sid.browser.private-data".to_owned(),
                    ),
                    ("account".to_owned(), "folder".to_owned()),
                ]),
                label: "Sid profile encryption key".into(),
                secret: b"old key".to_vec(),
                content_type: "text/plain".into(),
            },
        );
    });
    // The mock has no object for an item that was there before it started: give it one.
    setup
        ._server
        .object_server()
        .at(item_path(7), MockItem(setup.state.clone(), 7))
        .unwrap();
    assert!(
        setup
            .client()
            .exists("org.sid.browser.private-data", "folder")
            .unwrap()
    );
    assert_eq!(
        setup
            .client()
            .load("org.sid.browser.private-data", "folder")
            .unwrap()
            .as_deref(),
        Some(&b"old key"[..])
    );
}

#[test]
fn binary_secrets_survive() {
    let setup = setup(|_| {});
    let bytes: Vec<u8> = (0..=255).collect();
    setup
        .client()
        .store("s", "binary", "label", &bytes)
        .unwrap();
    assert_eq!(setup.client().load("s", "binary").unwrap(), Some(bytes));
    setup.client().store("s", "empty", "label", b"").unwrap();
    assert_eq!(setup.client().load("s", "empty").unwrap(), Some(Vec::new()));
}

#[test]
fn a_locked_keyring_is_unlocked_through_its_prompt() {
    let setup = setup(|state| {
        state.locked = true;
        state.entries.insert(
            1,
            Entry {
                attributes: HashMap::from([
                    ("service".to_owned(), "s".to_owned()),
                    ("account".to_owned(), "a".to_owned()),
                ]),
                label: "l".into(),
                secret: b"kept".to_vec(),
                content_type: "text/plain".into(),
            },
        );
        state.next = 1;
    });
    setup
        ._server
        .object_server()
        .at(item_path(1), MockItem(setup.state.clone(), 1))
        .unwrap();
    // Asking whether it exists never prompts.
    assert!(setup.client().exists("s", "a").unwrap());
    assert!(lock(&setup.state).locked);
    assert!(!setup.log().iter().any(|line| line.starts_with("Prompt")));
    // Reading does.
    assert_eq!(
        setup.client().load("s", "a").unwrap().as_deref(),
        Some(&b"kept"[..])
    );
    assert!(!lock(&setup.state).locked);
    assert!(setup.log().iter().any(|line| line == "Prompt \"\""));
}

#[test]
fn storing_into_a_locked_collection_unlocks_it_first() {
    let setup = setup(|state| state.locked = true);
    setup.client().store("s", "a", "l", b"new").unwrap();
    assert!(!lock(&setup.state).locked);
    assert_eq!(
        setup.client().load("s", "a").unwrap().as_deref(),
        Some(&b"new"[..])
    );
}

#[test]
fn a_dismissed_prompt_leaves_the_keyring_locked() {
    let setup = setup(|state| {
        state.locked = true;
        state.dismiss = true;
    });
    let error = setup.client().store("s", "a", "l", b"x").unwrap_err();
    assert!(
        matches!(error, Error::Locked(ref message) if message.contains("dismissed")),
        "{error:?}"
    );
    assert!(lock(&setup.state).entries.is_empty());
}

#[test]
fn a_prompt_nobody_answers_times_out_as_locked() {
    let setup = setup(|state| {
        state.locked = true;
        state.silent = true;
    });
    let error = setup.client().store("s", "a", "l", b"x").unwrap_err();
    assert!(
        matches!(error, Error::Locked(ref message) if message.contains("in time")),
        "{error:?}"
    );
}

#[test]
fn a_missing_default_keyring_is_made() {
    let setup = setup(|state| state.no_default = true);
    setup.client().store("s", "a", "l", b"x").unwrap();
    assert!(
        setup
            .log()
            .iter()
            .any(|line| line == "CreateCollection 1 default")
    );
    assert_eq!(
        setup.client().load("s", "a").unwrap().as_deref(),
        Some(&b"x"[..])
    );
}

#[test]
fn the_session_is_closed_when_the_client_is_dropped() {
    let mut setup = setup(|_| {});
    setup.client().exists("s", "a").unwrap();
    drop(setup.client.take());
    let started = std::time::Instant::now();
    while !setup.log().iter().any(|line| line == "Close") {
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "{:?}",
            setup.log()
        );
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn a_service_that_refuses_the_session_is_reported_by_its_call() {
    // A service that only speaks "dh-ietf1024..." would answer NotSupported to "plain".
    let (server_socket, client_socket) = UnixStream::pair().unwrap();
    struct Refusing;
    #[interface(name = "org.freedesktop.Secret.Service")]
    impl Refusing {
        fn open_session(
            &self,
            _algorithm: &str,
            _input: Value<'_>,
        ) -> zbus::fdo::Result<(OwnedValue, OwnedObjectPath)> {
            Err(zbus::fdo::Error::NotSupported(
                "only encrypted sessions".into(),
            ))
        }
    }
    let server = thread::spawn(move || {
        Builder::async_io_unix_stream(server_socket)
            .server(Guid::generate())
            .unwrap()
            .p2p()
            .serve_at("/org/freedesktop/secrets", Refusing)
            .unwrap()
            .build()
            .unwrap()
    });
    let connection = Builder::async_io_unix_stream(client_socket)
        .p2p()
        .build()
        .unwrap();
    let _server = server.join().unwrap();
    let error = Client::open(connection, None, Duration::from_secs(1))
        .err()
        .unwrap();
    assert!(
        matches!(&error, Error::Dbus { call: "Secret.Service.OpenSession", message } if message.contains("only encrypted sessions")),
        "{error:?}"
    );
    let _ = SERVICE;
}
