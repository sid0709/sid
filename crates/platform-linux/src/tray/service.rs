//! The D-Bus side of the tray: the StatusNotifierItem and dbusmenu objects, and the thread that
//! keeps the item registered with the desktop's watcher.

use std::{
    collections::HashMap,
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender},
    thread::{self, JoinHandle},
    time::Duration,
};

use zbus::{
    blocking::{Connection, connection::Builder, fdo::DBusProxy},
    fdo, interface,
    names::BusName,
    object_server::SignalEmitter,
    zvariant::{OwnedObjectPath, Structure, Value},
};

use super::model::{Config, Event, MenuModel, Prop};
use crate::{APP_ID, Error, Result, dbus};

pub(super) const ITEM_PATH: &str = "/StatusNotifierItem";
pub(super) const MENU_PATH: &str = "/MenuBar";
const WATCHER_PATH: &str = "/StatusNotifierWatcher";
/// The names a watcher answers to, KDE's (which nearly every desktop uses) first.
const WATCHERS: [&str; 2] = [
    "org.kde.StatusNotifierWatcher",
    "org.freedesktop.StatusNotifierWatcher",
];
/// How long the tray's own calls on the bus may take.
const CALL_TIMEOUT: Duration = Duration::from_secs(5);
/// How often the watcher is looked for while the item is not registered, and after it is.
const SEARCH_EVERY: Duration = Duration::from_secs(1);
const CHECK_EVERY: Duration = Duration::from_secs(5);

/// `IconPixmap`'s type: width, height and the ARGB32 bytes of each size offered.
type Pixmap = Vec<(i32, i32, Vec<u8>)>;
/// A dbusmenu node: id, properties and the children, each in a variant.
type Node = (i32, HashMap<String, Value<'static>>, Vec<Value<'static>>);

/// The item itself: what a tray host shows, and what it calls when the icon is clicked.
pub(super) struct Item {
    title: String,
    pixmap: Pixmap,
    events: Sender<Event>,
}

impl Item {
    pub(super) fn new(config: &Config, events: Sender<Event>) -> Self {
        Self {
            title: config.title.clone(),
            pixmap: vec![(
                config.icon.width as i32,
                config.icon.height as i32,
                config.icon.argb(),
            )],
            events,
        }
    }
}

#[interface(name = "org.kde.StatusNotifierItem")]
impl Item {
    #[zbus(property)]
    fn category(&self) -> String {
        "ApplicationStatus".into()
    }

    #[zbus(property)]
    fn id(&self) -> String {
        APP_ID.into()
    }

    #[zbus(property)]
    fn title(&self) -> String {
        self.title.clone()
    }

    #[zbus(property)]
    fn status(&self) -> String {
        "Active".into()
    }

    #[zbus(property)]
    fn window_id(&self) -> u32 {
        0
    }

    /// Empty: a name that the icon theme does not have shows a blank icon, so the picture goes
    /// in `IconPixmap` alone.
    #[zbus(property)]
    fn icon_name(&self) -> String {
        String::new()
    }

    #[zbus(property)]
    fn icon_pixmap(&self) -> Pixmap {
        self.pixmap.clone()
    }

    #[zbus(property)]
    fn overlay_icon_name(&self) -> String {
        String::new()
    }

    #[zbus(property)]
    fn overlay_icon_pixmap(&self) -> Pixmap {
        Vec::new()
    }

    #[zbus(property)]
    fn attention_icon_name(&self) -> String {
        String::new()
    }

    #[zbus(property)]
    fn attention_icon_pixmap(&self) -> Pixmap {
        Vec::new()
    }

    #[zbus(property)]
    fn attention_movie_name(&self) -> String {
        String::new()
    }

    #[zbus(property)]
    fn tool_tip(&self) -> (String, Pixmap, String, String) {
        (String::new(), Vec::new(), self.title.clone(), String::new())
    }

    /// False: a left click activates the item, and the menu opens on a right click.
    #[zbus(property)]
    fn item_is_menu(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn menu(&self) -> OwnedObjectPath {
        OwnedObjectPath::try_from(MENU_PATH).expect("a valid object path")
    }

    /// The host draws the menu itself from the dbusmenu object.
    fn context_menu(&self, _x: i32, _y: i32) {}

    fn activate(&self, _x: i32, _y: i32) {
        let _ = self.events.send(Event::Activate);
    }

    fn secondary_activate(&self, _x: i32, _y: i32) {
        let _ = self.events.send(Event::Activate);
    }

    fn scroll(&self, _delta: i32, _orientation: &str) {}

    #[zbus(signal)]
    async fn new_title(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn new_icon(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn new_attention_icon(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn new_overlay_icon(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn new_tool_tip(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn new_status(emitter: &SignalEmitter<'_>, status: &str) -> zbus::Result<()>;
}

/// The menu of the item, in the `com.canonical.dbusmenu` protocol.
pub(super) struct Menu {
    model: MenuModel,
    events: Sender<Event>,
}

impl Menu {
    pub(super) fn new(config: &Config, events: Sender<Event>) -> Self {
        Self {
            model: MenuModel::new(config.menu.clone()),
            events,
        }
    }

    /// The node `id` with its children `depth` levels down (all of them when `depth` is
    /// negative).
    fn node(&self, id: i32, depth: i32, names: &[String]) -> Option<Node> {
        let properties = properties(self.model.properties(id, names)?);
        let children = if id == 0 && depth != 0 {
            let below = if depth < 0 { depth } else { depth - 1 };
            self.model
                .child_ids()
                .into_iter()
                .filter_map(|child| self.node(child, below, names))
                .map(|child| Value::Structure(Structure::from(child)))
                .collect()
        } else {
            Vec::new()
        };
        Some((id, properties, children))
    }

    /// Reports an event of the menu: only a click on an enabled line is one.
    fn handle(&self, id: i32, event: &str) -> bool {
        if !self.model.exists(id) {
            return false;
        }
        if event == "clicked"
            && let Some(choice) = self.model.choice(id)
        {
            let _ = self.events.send(Event::Menu(choice));
        }
        true
    }
}

fn properties(values: Vec<(&'static str, Prop)>) -> HashMap<String, Value<'static>> {
    values
        .into_iter()
        .map(|(name, value)| {
            let value = match value {
                Prop::Text(text) => Value::from(text),
                Prop::Flag(flag) => Value::from(flag),
            };
            (name.to_owned(), value)
        })
        .collect()
}

#[interface(name = "com.canonical.dbusmenu")]
impl Menu {
    #[zbus(property)]
    fn version(&self) -> u32 {
        3
    }

    #[zbus(property)]
    fn text_direction(&self) -> String {
        "ltr".into()
    }

    #[zbus(property)]
    fn status(&self) -> String {
        "normal".into()
    }

    #[zbus(property)]
    fn icon_theme_path(&self) -> Vec<String> {
        Vec::new()
    }

    fn get_layout(
        &self,
        parent_id: i32,
        recursion_depth: i32,
        property_names: Vec<String>,
    ) -> fdo::Result<(u32, Node)> {
        let layout = self
            .node(parent_id, recursion_depth, &property_names)
            .ok_or_else(|| {
                fdo::Error::InvalidArgs(format!("There is no menu item {parent_id}."))
            })?;
        // The menu never changes, so its revision never does.
        Ok((1, layout))
    }

    fn get_group_properties(
        &self,
        ids: Vec<i32>,
        property_names: Vec<String>,
    ) -> Vec<(i32, HashMap<String, Value<'static>>)> {
        let ids = if ids.is_empty() {
            std::iter::once(0).chain(self.model.child_ids()).collect()
        } else {
            ids
        };
        ids.into_iter()
            .filter_map(|id| {
                self.model
                    .properties(id, &property_names)
                    .map(|values| (id, properties(values)))
            })
            .collect()
    }

    fn get_property(&self, id: i32, name: String) -> fdo::Result<Value<'static>> {
        self.model
            .properties(id, std::slice::from_ref(&name))
            .and_then(|values| values.into_iter().next())
            .map(|(_, value)| match value {
                Prop::Text(text) => Value::from(text),
                Prop::Flag(flag) => Value::from(flag),
            })
            .ok_or_else(|| fdo::Error::InvalidArgs(format!("There is no property {name} on {id}.")))
    }

    fn event(&self, id: i32, event_id: &str, _data: Value<'_>, _timestamp: u32) -> fdo::Result<()> {
        if self.handle(id, event_id) {
            Ok(())
        } else {
            Err(fdo::Error::InvalidArgs(format!(
                "There is no menu item {id}."
            )))
        }
    }

    /// The ids of the events that named no item.
    fn event_group(&self, events: Vec<(i32, String, Value<'_>, u32)>) -> Vec<i32> {
        events
            .into_iter()
            .filter(|(id, event, _, _)| !self.handle(*id, event))
            .map(|(id, ..)| id)
            .collect()
    }

    /// The menu is complete when it is built: nothing needs to be refreshed before it shows.
    fn about_to_show(&self, _id: i32) -> bool {
        false
    }

    fn about_to_show_group(&self, _ids: Vec<i32>) -> (Vec<i32>, Vec<i32>) {
        (Vec::new(), Vec::new())
    }

    #[zbus(signal)]
    async fn items_properties_updated(
        emitter: &SignalEmitter<'_>,
        updated: Vec<(i32, HashMap<String, Value<'_>>)>,
        removed: Vec<(i32, Vec<String>)>,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn layout_updated(
        emitter: &SignalEmitter<'_>,
        revision: u32,
        parent: i32,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn item_activation_requested(
        emitter: &SignalEmitter<'_>,
        id: i32,
        timestamp: u32,
    ) -> zbus::Result<()>;
}

/// Serves the item and its menu on the connection `builder` makes.
pub(super) fn serve(
    builder: Builder<'static>,
    config: &Config,
    events: Sender<Event>,
) -> zbus::Result<Connection> {
    builder
        .serve_at(ITEM_PATH, Item::new(config, events.clone()))?
        .serve_at(MENU_PATH, Menu::new(config, events))?
        .build()
}

/// A watcher that is there: the name it answers to and the connection that owns it.
type Owner = (&'static str, String);

/// What to do about the registration, given what it was and what the bus says now.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Step {
    /// Register with this watcher.
    Register(&'static str),
    /// The watcher went away: the registration is gone with it.
    Forget,
    /// Nothing changed.
    Keep,
}

pub(super) fn next_step(registered: Option<&Owner>, now: Option<&Owner>) -> Step {
    match (registered, now) {
        (_, None) => Step::Forget,
        (Some(before), Some(now)) if before == now => Step::Keep,
        (_, Some((name, _))) => Step::Register(name),
    }
}

/// The tray's thread and connection, until it is dropped.
pub(super) struct Running {
    connection: Option<Connection>,
    service: String,
    stop: Option<Sender<()>>,
    supervisor: Option<JoinHandle<()>>,
}

impl Running {
    pub(super) fn start(config: &Config, events: Sender<Event>) -> Result<Self> {
        let service = format!("org.kde.StatusNotifierItem-{}-1", std::process::id());
        let builder = Builder::session()
            .map_err(|error| {
                Error::Unavailable(format!(
                    "The desktop's session bus is not reachable ({error})."
                ))
            })?
            .method_timeout(CALL_TIMEOUT);
        let connection = builder
            .name(service.clone())
            .and_then(|builder| serve(builder, config, events))
            .map_err(|error| Error::Dbus {
                call: "StatusNotifierItem",
                message: error.to_string(),
            })?;
        let (stop, stopped) = mpsc::channel();
        let supervised = connection.clone();
        let name = service.clone();
        let supervisor = thread::Builder::new()
            .name("sid-tray".into())
            .spawn(move || keep_registered(&supervised, &name, &stopped))
            .map_err(|error| Error::Io(error.to_string()))?;
        Ok(Self {
            connection: Some(connection),
            service,
            stop: Some(stop),
            supervisor: Some(supervisor),
        })
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        // Closing the channel ends the supervisor's wait.
        drop(self.stop.take());
        if let Some(supervisor) = self.supervisor.take() {
            let _ = supervisor.join();
        }
        if let Some(connection) = self.connection.take() {
            // The host drops the icon when the name leaves the bus.
            let _ = connection.release_name(self.service.as_str());
            let _ = connection.close();
        }
    }
}

/// Registers the item with the watcher, and again whenever a new watcher appears, until `stopped`
/// is closed or sent to.
fn keep_registered(connection: &Connection, service: &str, stopped: &Receiver<()>) {
    let mut registered: Option<Owner> = None;
    loop {
        let now = watcher_owner(connection);
        match next_step(registered.as_ref(), now.as_ref()) {
            Step::Register(watcher) => {
                registered = register(connection, watcher, service).ok().and(now);
            }
            Step::Forget => registered = None,
            Step::Keep => {}
        }
        let wait = if registered.is_some() {
            CHECK_EVERY
        } else {
            SEARCH_EVERY
        };
        match stopped.recv_timeout(wait) {
            Err(RecvTimeoutError::Timeout) => {}
            _ => break,
        }
    }
}

/// The first watcher that has an owner on the bus.
fn watcher_owner(connection: &Connection) -> Option<Owner> {
    let bus = DBusProxy::new(connection).ok()?;
    WATCHERS.into_iter().find_map(|name| {
        let owner = bus.get_name_owner(BusName::try_from(name).ok()?).ok()?;
        Some((name, owner.to_string()))
    })
}

fn register(connection: &Connection, watcher: &str, service: &str) -> zbus::Result<()> {
    connection
        .call_method(
            Some(watcher),
            WATCHER_PATH,
            Some(watcher),
            "RegisterStatusNotifierItem",
            &service,
        )
        .map(|_| ())
}

/// Whether the session bus is reachable and has a watcher.
pub(super) fn host_available() -> bool {
    dbus::session(CALL_TIMEOUT)
        .ok()
        .is_some_and(|connection| watcher_owner(&connection).is_some())
}
