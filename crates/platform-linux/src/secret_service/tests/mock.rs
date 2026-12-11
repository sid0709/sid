//! The mock Secret Service the client is tested against, and the setup that connects them.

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

use super::super::client::Client;

pub(super) const SERVICE: &str = "org.freedesktop.secrets";
pub(super) const COLLECTION: &str = "/org/freedesktop/secrets/collection/login";
pub(super) const SESSION: &str = "/org/freedesktop/secrets/session/s1";
pub(super) const PROMPT: &str = "/org/freedesktop/secrets/prompt/p1";

pub(super) struct Entry {
    pub(super) attributes: HashMap<String, String>,
    pub(super) label: String,
    pub(super) secret: Vec<u8>,
    pub(super) content_type: String,
}

#[derive(Default)]
pub(super) struct State {
    /// The collection and its items are locked until a prompt is accepted.
    pub(super) locked: bool,
    /// The person dismisses the prompt instead of accepting it.
    pub(super) dismiss: bool,
    /// The service never answers the prompt.
    pub(super) silent: bool,
    /// There is no default collection until one is made.
    pub(super) no_default: bool,
    pub(super) entries: BTreeMap<u32, Entry>,
    pub(super) next: u32,
    pub(super) log: Vec<String>,
}

pub(super) type Shared = Arc<Mutex<State>>;

pub(super) fn lock(state: &Shared) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(|error| error.into_inner())
}

fn path(text: &str) -> OwnedObjectPath {
    OwnedObjectPath::try_from(text).unwrap()
}

pub(super) fn item_path(id: u32) -> String {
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

pub(super) struct MockItem(pub(super) Shared, pub(super) u32);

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
pub(super) struct Setup {
    pub(super) state: Shared,
    pub(super) client: Option<Client>,
    pub(super) _server: Connection,
}

pub(super) fn setup(configure: impl FnOnce(&mut State)) -> Setup {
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
    pub(super) fn client(&self) -> &Client {
        self.client.as_ref().unwrap()
    }

    pub(super) fn log(&self) -> Vec<String> {
        lock(&self.state).log.clone()
    }
}
