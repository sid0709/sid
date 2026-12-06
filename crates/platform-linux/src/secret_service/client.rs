//! The client of the Secret Service API (freedesktop.org Secret Service API 0.2).

use std::{collections::HashMap, sync::mpsc, thread, time::Duration};

use zbus::{
    MatchRule,
    blocking::{Connection, MessageIterator},
    export::serde::Serialize,
    message::{Message, Type},
    zvariant::{DynamicType, ObjectPath, OwnedObjectPath, OwnedValue, Value},
};

use crate::{
    Error, Result,
    dbus::{CALL_TIMEOUT, call_error, session},
};

const BUS_NAME: &str = "org.freedesktop.secrets";
const SERVICE_PATH: &str = "/org/freedesktop/secrets";
const SERVICE: &str = "org.freedesktop.Secret.Service";
const COLLECTION: &str = "org.freedesktop.Secret.Collection";
const ITEM: &str = "org.freedesktop.Secret.Item";
const PROMPT: &str = "org.freedesktop.Secret.Prompt";
const SESSION: &str = "org.freedesktop.Secret.Session";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
const DEFAULT_ALIAS: &str = "default";
/// "No object", which the service answers where it needs no prompt.
const NO_OBJECT: &str = "/";
const CONTENT_TYPE: &str = "text/plain; charset=utf8";
const SCHEMA: &str = "org.freedesktop.Secret.Generic";
/// How long the person may take over an unlock prompt.
pub(super) const PROMPT_TIMEOUT: Duration = Duration::from_secs(120);

/// A Secret Service session.
pub(super) struct Client {
    connection: Connection,
    /// The service's bus name; `None` on a private socket (tests), which has no names.
    destination: Option<&'static str>,
    session: OwnedObjectPath,
    prompt_timeout: Duration,
}

impl Client {
    /// Connects to the session bus and opens a session on the keyring service.
    pub(super) fn connect() -> Result<Self> {
        Self::open(session(CALL_TIMEOUT)?, Some(BUS_NAME), PROMPT_TIMEOUT)
    }

    /// Opens a session on the service the `connection` reaches.
    pub(super) fn open(
        connection: Connection,
        destination: Option<&'static str>,
        prompt_timeout: Duration,
    ) -> Result<Self> {
        let reply = call(
            &connection,
            destination,
            SERVICE_PATH,
            SERVICE,
            "OpenSession",
            &("plain", Value::from("")),
        )?;
        let (_output, session): (OwnedValue, OwnedObjectPath) = reply
            .body()
            .deserialize()
            .map_err(|error| call_error("Secret.Service.OpenSession", error))?;
        Ok(Self {
            connection,
            destination,
            session,
            prompt_timeout,
        })
    }

    fn call<B>(
        &self,
        path: &str,
        interface: &'static str,
        member: &'static str,
        body: &B,
    ) -> Result<Message>
    where
        B: Serialize + DynamicType,
    {
        call(
            &self.connection,
            self.destination,
            path,
            interface,
            member,
            body,
        )
    }

    pub(super) fn store(
        &self,
        service: &str,
        account: &str,
        label: &str,
        secret: &[u8],
    ) -> Result<()> {
        let collection = self.default_collection()?;
        self.unlock_collection(&collection)?;
        let attributes = attributes(service, account, true);
        let properties = HashMap::from([
            ("org.freedesktop.Secret.Item.Label", Value::from(label)),
            (
                "org.freedesktop.Secret.Item.Attributes",
                Value::from(attributes),
            ),
        ]);
        let secret = (
            ObjectPath::try_from(self.session.as_str()).map_err(invalid_path)?,
            Vec::<u8>::new(),
            secret.to_vec(),
            CONTENT_TYPE,
        );
        let reply = self.call(
            collection.as_str(),
            COLLECTION,
            "CreateItem",
            &(properties, secret, true),
        )?;
        let (_item, prompt): (OwnedObjectPath, OwnedObjectPath) = reply
            .body()
            .deserialize()
            .map_err(|error| call_error("Secret.Collection.CreateItem", error))?;
        self.finish_prompt(&prompt)?;
        Ok(())
    }

    pub(super) fn load(&self, service: &str, account: &str) -> Result<Option<Vec<u8>>> {
        let (unlocked, locked) = self.search(service, account)?;
        let item = match (unlocked.into_iter().next(), locked.into_iter().next()) {
            (Some(item), _) => item,
            (None, Some(item)) => {
                self.unlock(&item)?;
                item
            }
            (None, None) => return Ok(None),
        };
        let reply = self.call(
            item.as_str(),
            ITEM,
            "GetSecret",
            &ObjectPath::try_from(self.session.as_str()).map_err(invalid_path)?,
        )?;
        let ((_session, _parameters, value, _content_type),): ((
            OwnedObjectPath,
            Vec<u8>,
            Vec<u8>,
            String,
        ),) = reply
            .body()
            .deserialize()
            .map_err(|error| call_error("Secret.Item.GetSecret", error))?;
        Ok(Some(value))
    }

    pub(super) fn exists(&self, service: &str, account: &str) -> Result<bool> {
        let (unlocked, locked) = self.search(service, account)?;
        Ok(!unlocked.is_empty() || !locked.is_empty())
    }

    pub(super) fn delete(&self, service: &str, account: &str) -> Result<()> {
        let (unlocked, locked) = self.search(service, account)?;
        let mut items: Vec<(OwnedObjectPath, bool)> =
            unlocked.into_iter().map(|item| (item, false)).collect();
        items.extend(locked.into_iter().map(|item| (item, true)));
        for (item, is_locked) in items {
            if is_locked {
                self.unlock(&item)?;
            }
            let reply = self.call(item.as_str(), ITEM, "Delete", &())?;
            let prompt: OwnedObjectPath = reply
                .body()
                .deserialize()
                .map_err(|error| call_error("Secret.Item.Delete", error))?;
            self.finish_prompt(&prompt)?;
        }
        Ok(())
    }

    /// The items with the two attributes, as the service sorts them: unlocked, then locked.
    fn search(
        &self,
        service: &str,
        account: &str,
    ) -> Result<(Vec<OwnedObjectPath>, Vec<OwnedObjectPath>)> {
        let reply = self.call(
            SERVICE_PATH,
            SERVICE,
            "SearchItems",
            &attributes(service, account, false),
        )?;
        reply
            .body()
            .deserialize()
            .map_err(|error| call_error("Secret.Service.SearchItems", error))
    }

    /// The collection the `default` alias names; one is made when there is none.
    fn default_collection(&self) -> Result<OwnedObjectPath> {
        let reply = self.call(SERVICE_PATH, SERVICE, "ReadAlias", &DEFAULT_ALIAS)?;
        let collection: OwnedObjectPath = reply
            .body()
            .deserialize()
            .map_err(|error| call_error("Secret.Service.ReadAlias", error))?;
        if collection.as_str() != NO_OBJECT {
            return Ok(collection);
        }
        let properties = HashMap::from([(
            "org.freedesktop.Secret.Collection.Label",
            Value::from("Default keyring"),
        )]);
        let reply = self.call(
            SERVICE_PATH,
            SERVICE,
            "CreateCollection",
            &(properties, DEFAULT_ALIAS),
        )?;
        let (created, prompt): (OwnedObjectPath, OwnedObjectPath) = reply
            .body()
            .deserialize()
            .map_err(|error| call_error("Secret.Service.CreateCollection", error))?;
        match self.finish_prompt(&prompt)? {
            // The collection a prompt makes is named in the prompt's result.
            Some(result) if created.as_str() == NO_OBJECT => OwnedObjectPath::try_from(result)
                .map_err(|_| {
                    Error::Unavailable("The keyring service made no default keyring.".into())
                }),
            _ => Ok(created),
        }
    }

    /// Unlocks a collection when its `Locked` property says it is.
    fn unlock_collection(&self, collection: &OwnedObjectPath) -> Result<()> {
        let reply = self.call(
            collection.as_str(),
            PROPERTIES,
            "Get",
            &(COLLECTION, "Locked"),
        )?;
        let locked: OwnedValue = reply
            .body()
            .deserialize()
            .map_err(|error| call_error("Properties.Get", error))?;
        if bool::try_from(locked).unwrap_or(false) {
            self.unlock(collection)?;
        }
        Ok(())
    }

    /// Unlocks an item or a collection, through the desktop's prompt if it asks for one.
    fn unlock(&self, object: &OwnedObjectPath) -> Result<()> {
        let reply = self.call(
            SERVICE_PATH,
            SERVICE,
            "Unlock",
            &vec![ObjectPath::try_from(object.as_str()).map_err(invalid_path)?],
        )?;
        let (_unlocked, prompt): (Vec<OwnedObjectPath>, OwnedObjectPath) = reply
            .body()
            .deserialize()
            .map_err(|error| call_error("Secret.Service.Unlock", error))?;
        self.finish_prompt(&prompt)?;
        Ok(())
    }

    /// Runs the prompt a service answered with, unless it answered "no object". Returns the
    /// prompt's result when it was accepted.
    fn finish_prompt(&self, prompt: &OwnedObjectPath) -> Result<Option<OwnedValue>> {
        if prompt.as_str() == NO_OBJECT {
            return Ok(None);
        }
        // The signal can come as soon as the prompt starts, so the listener exists before it.
        let rule = MatchRule::builder()
            .msg_type(Type::Signal)
            .interface(PROMPT)
            .and_then(|builder| builder.member("Completed"))
            .and_then(|builder| builder.path(prompt.as_str()))
            .map(|builder| builder.build())
            .map_err(|error| call_error("Secret.Prompt.Completed", error))?;
        let mut signals = MessageIterator::for_match_rule(rule, &self.connection, None)
            .map_err(|error| call_error("Secret.Prompt.Completed", error))?;
        let (sender, receiver) = mpsc::channel();
        thread::spawn(move || {
            while let Some(Ok(message)) = signals.next() {
                if let Ok((dismissed, result)) = message.body().deserialize::<(bool, OwnedValue)>()
                {
                    let _ = sender.send((dismissed, result));
                    break;
                }
            }
        });
        if let Err(error) = self.call(prompt.as_str(), PROMPT, "Prompt", &"") {
            // Ending the connection ends the listener's wait.
            let _ = self.connection.clone().close();
            return Err(error);
        }
        match receiver.recv_timeout(self.prompt_timeout) {
            Ok((false, result)) => Ok(Some(result)),
            Ok((true, _)) => Err(Error::Locked(
                "The keyring stays locked: the unlock prompt was dismissed.".into(),
            )),
            Err(_) => {
                // Ending the connection ends the listener's wait.
                let _ = self.connection.clone().close();
                Err(Error::Locked(
                    "The keyring stays locked: the unlock prompt was not answered in time.".into(),
                ))
            }
        }
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        // The session is only an entry in the service; a service that is gone has dropped it.
        let _ = self.call(self.session.as_str(), SESSION, "Close", &());
    }
}

/// The attributes an item is found by, as `secret-tool` names them; items made here also carry
/// libsecret's schema attribute.
fn attributes<'a>(
    service: &'a str,
    account: &'a str,
    with_schema: bool,
) -> HashMap<&'a str, &'a str> {
    let mut attributes = HashMap::from([("service", service), ("account", account)]);
    if with_schema {
        attributes.insert("xdg:schema", SCHEMA);
    }
    attributes
}

fn invalid_path(error: zbus::zvariant::Error) -> Error {
    Error::Dbus {
        call: "Secret.Service",
        message: error.to_string(),
    }
}

fn call<B>(
    connection: &Connection,
    destination: Option<&'static str>,
    path: &str,
    interface: &'static str,
    member: &'static str,
    body: &B,
) -> Result<Message>
where
    B: Serialize + DynamicType,
{
    connection
        .call_method(destination, path, Some(interface), member, body)
        .map_err(|error| call_error(interface_member(interface, member), error))
}

/// `Interface.Member` for an error message, from the few calls this module makes.
fn interface_member(interface: &'static str, member: &'static str) -> &'static str {
    match (interface, member) {
        (SERVICE, "OpenSession") => "Secret.Service.OpenSession",
        (SERVICE, "SearchItems") => "Secret.Service.SearchItems",
        (SERVICE, "ReadAlias") => "Secret.Service.ReadAlias",
        (SERVICE, "CreateCollection") => "Secret.Service.CreateCollection",
        (SERVICE, "Unlock") => "Secret.Service.Unlock",
        (COLLECTION, "CreateItem") => "Secret.Collection.CreateItem",
        (ITEM, "GetSecret") => "Secret.Item.GetSecret",
        (ITEM, "Delete") => "Secret.Item.Delete",
        (PROMPT, "Prompt") => "Secret.Prompt.Prompt",
        (SESSION, "Close") => "Secret.Session.Close",
        (PROPERTIES, "Get") => "Properties.Get",
        _ => "Secret Service call",
    }
}
