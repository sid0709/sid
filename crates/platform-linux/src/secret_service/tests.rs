//! The client against a mock Secret Service, over a private socket pair instead of a session
//! bus. The mock declares the argument and reply types the specification gives, so a call the
//! client makes with another signature is refused by it, as a real service would refuse it.

use std::{
    collections::{BTreeMap, HashMap},
    os::unix::net::UnixStream,
    sync::{Arc, Mutex, MutexGuard},
    thread,
    time::Duration,
};

use zbus::{
    Guid, ObjectServer,
    blocking::{Connection, connection::Builder},
    interface,
    object_server::SignalEmitter,
    zvariant::{ObjectPath, OwnedObjectPath, OwnedValue, Value},
};

use super::client::Client;
use crate::Error;

const SERVICE: &str = "org.freedesktop.secrets";
const COLLECTION: &str = "/org/freedesktop/secrets/collection/login";
const SESSION: &str = "/org/freedesktop/secrets/session/s1";
const PROMPT: &str = "/org/freedesktop/secrets/prompt/p1";

struct Entry {
    attributes: HashMap<String, String>,
    label: String,
    secret: Vec<u8>,
    content_type: String,
}

#[derive(Default)]
struct State {
    /// The collection and its items are locked until a prompt is accepted.
    locked: bool,
    /// The person dismisses the prompt instead of accepting it.
    dismiss: bool,
    /// The service never answers the prompt.
    silent: bool,
    /// There is no default collection until one is made.
    no_default: bool,
    entries: BTreeMap<u32, Entry>,
    next: u32,
    log: Vec<String>,
}

type Shared = Arc<Mutex<State>>;

fn lock(state: &Shared) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(|error| error.into_inner())
}

fn path(text: &str) -> OwnedObjectPath {
    OwnedObjectPath::try_from(text).unwrap()
}

fn item_path(id: u32) -> String {
    format!("{COLLECTION}/{id}")
}

struct MockService(Shared);

#[interface(name = "org.freedesktop.Secret.Service")]
impl MockService {
    fn open_session(
        &self,
        algorithm: &str,
        input: Value<'_>,
    ) -> zbus::fdo::Result<(OwnedValue, OwnedObjectPath)> {
        lock(&self.0)
            .log
            .push(format!("OpenSession {algorithm} {input:?}"));
        if algorithm != "plain" {
            return Err(zbus::fdo::Error::NotSupported(algorithm.into()));
        }
        Ok((
            OwnedValue::try_from(Value::from("")).unwrap(),
            path(SESSION),
        ))
    }

    fn search_items(
        &self,
        attributes: HashMap<String, String>,
    ) -> (Vec<OwnedObjectPath>, Vec<OwnedObjectPath>) {
        let mut state = lock(&self.0);
        state.log.push(format!("SearchItems {}", attributes.len()));
        let found: Vec<OwnedObjectPath> = state
            .entries
            .iter()
            .filter(|(_, entry)| {
                attributes
                    .iter()
                    .all(|(key, value)| entry.attributes.get(key) == Some(value))
            })
            .map(|(id, _)| path(&item_path(*id)))
            .collect();
        if state.locked {
            (Vec::new(), found)
        } else {
            (found, Vec::new())
        }
    }

    fn unlock(&self, objects: Vec<ObjectPath<'_>>) -> (Vec<OwnedObjectPath>, OwnedObjectPath) {
        let mut state = lock(&self.0);
        state.log.push(format!("Unlock {}", objects.len()));
        if state.locked {
            (Vec::new(), path(PROMPT))
        } else {
            (
                objects.iter().map(|object| path(object.as_str())).collect(),
                path("/"),
            )
        }
    }

    fn read_alias(&self, name: &str) -> OwnedObjectPath {
        let state = lock(&self.0);
        if name == "default" && !state.no_default {
            path(COLLECTION)
        } else {
            path("/")
        }
    }

    fn create_collection(
        &self,
        properties: HashMap<String, OwnedValue>,
        alias: &str,
    ) -> (OwnedObjectPath, OwnedObjectPath) {
        let mut state = lock(&self.0);
        state
            .log
            .push(format!("CreateCollection {} {alias}", properties.len()));
        state.no_default = false;
        (path(COLLECTION), path("/"))
    }
}

struct MockCollection(Shared);

#[interface(name = "org.freedesktop.Secret.Collection")]
impl MockCollection {
    #[zbus(property)]
    fn locked(&self) -> bool {
        lock(&self.0).locked
    }

    async fn create_item(
        &self,
        properties: HashMap<String, OwnedValue>,
        secret: Secret,
        replace: bool,
        #[zbus(object_server)] server: &ObjectServer,
    ) -> zbus::fdo::Result<(OwnedObjectPath, OwnedObjectPath)> {
        let attributes: HashMap<String, String> = properties
            .get("org.freedesktop.Secret.Item.Attributes")
            .and_then(|value| value.try_clone().ok())
            .and_then(|value| HashMap::<String, String>::try_from(value).ok())
            .ok_or_else(|| zbus::fdo::Error::InvalidArgs("no attributes".into()))?;
        let label = properties
            .get("org.freedesktop.Secret.Item.Label")
            .and_then(|value| value.try_clone().ok())
            .and_then(|value| String::try_from(value).ok())
            .ok_or_else(|| zbus::fdo::Error::InvalidArgs("no label".into()))?;
        let id = {
            let mut state = lock(&self.0);
            if state.locked {
                return Err(zbus::fdo::Error::Failed("IsLocked".into()));
            }
            state.log.push(format!(
                "CreateItem replace={replace} session={}",
                secret.0.as_str()
            ));
            let existing = state
                .entries
                .iter()
                .find(|(_, entry)| replace && entry.attributes == attributes)
                .map(|(id, _)| *id);
            let id = existing.unwrap_or_else(|| {
                state.next += 1;
                state.next
            });
            state.entries.insert(
                id,
                Entry {
                    attributes,
                    label,
                    secret: secret.2,
                    content_type: secret.3,
                },
            );
            id
        };
        let item = MockItem(self.0.clone(), id);
        // Replacing an item registers its object again: that is not an error here.
        let _ = server.at(item_path(id), item).await;
        Ok((path(&item_path(id)), path("/")))
    }
}

/// A secret as the API sends it: session, parameters, value and content type.
type Secret = (OwnedObjectPath, Vec<u8>, Vec<u8>, String);

struct MockItem(Shared, u32);

#[interface(name = "org.freedesktop.Secret.Item")]
impl MockItem {
    #[zbus(property)]
    fn locked(&self) -> bool {
        lock(&self.0).locked
    }

    fn get_secret(&self, session: ObjectPath<'_>) -> zbus::fdo::Result<(Secret,)> {
        let state = lock(&self.0);
        if state.locked {
            return Err(zbus::fdo::Error::Failed("IsLocked".into()));
        }
        let entry = state
            .entries
            .get(&self.1)
            .ok_or_else(|| zbus::fdo::Error::Failed("no such item".into()))?;
        Ok(((
            path(session.as_str()),
            Vec::new(),
            entry.secret.clone(),
            entry.content_type.clone(),
        ),))
    }

    fn delete(&self) -> zbus::fdo::Result<OwnedObjectPath> {
        let mut state = lock(&self.0);
        if state.locked {
            return Err(zbus::fdo::Error::Failed("IsLocked".into()));
        }
        state.log.push("Delete".into());
        state.entries.remove(&self.1);
        Ok(path("/"))
    }
}

struct MockSession(Shared);

#[interface(name = "org.freedesktop.Secret.Session")]
impl MockSession {
    fn close(&self) {
        lock(&self.0).log.push("Close".into());
    }
}

struct MockPrompt(Shared);

#[interface(name = "org.freedesktop.Secret.Prompt")]
impl MockPrompt {
    async fn prompt(
        &self,
        window_id: &str,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> zbus::fdo::Result<()> {
        let (dismissed, silent) = {
            let mut state = lock(&self.0);
            state.log.push(format!("Prompt {window_id:?}"));
            if !state.dismiss && !state.silent {
                state.locked = false;
            }
            (state.dismiss, state.silent)
        };
        if !silent {
            Self::completed(&emitter, dismissed, Value::from("/")).await?;
        }
        Ok(())
    }

    #[zbus(signal)]
    async fn completed(
        emitter: &SignalEmitter<'_>,
        dismissed: bool,
        result: Value<'_>,
    ) -> zbus::Result<()>;
}

/// A mock service and a client connection to it.
struct Setup {
    state: Shared,
    client: Option<Client>,
    _server: Connection,
}

fn setup(configure: impl FnOnce(&mut State)) -> Setup {
    let mut state = State::default();
    configure(&mut state);
    let state: Shared = Arc::new(Mutex::new(state));
    let (server_socket, client_socket) = UnixStream::pair().unwrap();
    let served = state.clone();
    let server = thread::spawn(move || {
        Builder::async_io_unix_stream(server_socket)
            .server(Guid::generate())
            .unwrap()
            .p2p()
            .serve_at("/org/freedesktop/secrets", MockService(served.clone()))
            .unwrap()
            .serve_at(COLLECTION, MockCollection(served.clone()))
            .unwrap()
            .serve_at(SESSION, MockSession(served.clone()))
            .unwrap()
            .serve_at(PROMPT, MockPrompt(served))
            .unwrap()
            .build()
            .unwrap()
    });
    let connection = Builder::async_io_unix_stream(client_socket)
        .p2p()
        .method_timeout(Duration::from_secs(10))
        .build()
        .unwrap();
    let _server = server.join().unwrap();
    let client = Client::open(connection, None, Duration::from_secs(5)).unwrap();
    Setup {
        state,
        client: Some(client),
        _server,
    }
}

impl Setup {
    fn client(&self) -> &Client {
        self.client.as_ref().unwrap()
    }

    fn log(&self) -> Vec<String> {
        lock(&self.state).log.clone()
    }
}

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
