//! The tray's objects, called over a private socket pair the way a tray host would call them.

use std::{
    collections::HashMap,
    os::unix::net::UnixStream,
    sync::mpsc::{self, Receiver},
    thread,
    time::Duration,
};

use zbus::{
    Guid,
    blocking::{Connection, connection::Builder},
    zvariant::{OwnedValue, Value},
};

use super::{
    model::{Config, Entry, Event, Icon, SEPARATOR_BASE},
    service::{ITEM_PATH, MENU_PATH, Step, next_step, serve},
};

const ITEM: &str = "org.kde.StatusNotifierItem";
const MENU: &str = "com.canonical.dbusmenu";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";

type Node = (i32, HashMap<String, OwnedValue>, Vec<OwnedValue>);
type ToolTip = (String, Vec<(i32, i32, Vec<u8>)>, String, String);

fn config() -> Config {
    Config {
        title: "Sid".into(),
        icon: Icon {
            width: 2,
            height: 1,
            rgba: vec![1, 2, 3, 4, 10, 20, 30, 40],
        },
        menu: vec![
            Entry::Item {
                id: 1,
                label: "Open Sid".into(),
                enabled: true,
            },
            Entry::Item {
                id: 2,
                label: "New Window".into(),
                enabled: true,
            },
            Entry::Separator,
            Entry::Item {
                id: 3,
                label: "Quit Sid".into(),
                enabled: false,
            },
        ],
    }
}

/// The served tray, a client connected to it and the events it reports.
struct Setup {
    client: Connection,
    events: Receiver<Event>,
    _server: Connection,
}

fn setup() -> Setup {
    let (server_socket, client_socket) = UnixStream::pair().unwrap();
    let (sender, events) = mpsc::channel();
    let config = config();
    let server = thread::spawn(move || {
        let builder = Builder::async_io_unix_stream(server_socket)
            .server(Guid::generate())
            .unwrap()
            .p2p();
        // The tray's own builder is zbus's blocking one; `serve` takes the async one, so build
        // the objects through the same function on the blocking connection's builder.
        serve_blocking(builder, &config, sender)
    });
    let client = Builder::async_io_unix_stream(client_socket)
        .p2p()
        .method_timeout(Duration::from_secs(10))
        .build()
        .unwrap();
    Setup {
        client,
        events,
        _server: server.join().unwrap(),
    }
}

fn serve_blocking(
    builder: Builder<'static>,
    config: &Config,
    events: mpsc::Sender<Event>,
) -> Connection {
    serve(builder, config, events).unwrap()
}

impl Setup {
    fn call<B>(
        &self,
        path: &str,
        interface: &str,
        member: &str,
        body: &B,
    ) -> zbus::Result<zbus::Message>
    where
        B: zbus::export::serde::Serialize + zbus::zvariant::DynamicType,
    {
        self.client
            .call_method(None::<&str>, path, Some(interface), member, body)
    }

    fn property(&self, path: &str, interface: &str, name: &str) -> OwnedValue {
        self.call(path, PROPERTIES, "Get", &(interface, name))
            .unwrap()
            .body()
            .deserialize()
            .unwrap()
    }

    fn layout(&self, parent: i32, depth: i32, names: &[&str]) -> zbus::Result<(u32, Node)> {
        self.call(
            MENU_PATH,
            MENU,
            "GetLayout",
            &(parent, depth, names.to_vec()),
        )
        .and_then(|reply| reply.body().deserialize())
    }

    fn no_event(&self) {
        assert!(
            self.events
                .recv_timeout(Duration::from_millis(150))
                .is_err(),
            "no event was expected"
        );
    }
}

#[test]
fn the_item_has_the_properties_a_host_reads() {
    let setup = setup();
    let all: HashMap<String, OwnedValue> = setup
        .call(ITEM_PATH, PROPERTIES, "GetAll", &ITEM)
        .unwrap()
        .body()
        .deserialize()
        .unwrap();
    let text = |name: &str| String::try_from(all[name].try_clone().unwrap()).unwrap();
    assert_eq!(text("Category"), "ApplicationStatus");
    assert_eq!(text("Id"), "org.sid.browser");
    assert_eq!(text("Title"), "Sid");
    assert_eq!(text("Status"), "Active");
    assert_eq!(text("IconName"), "");
    assert_eq!(
        u32::try_from(all["WindowId"].try_clone().unwrap()).unwrap(),
        0
    );
    assert!(!bool::try_from(all["ItemIsMenu"].try_clone().unwrap()).unwrap());
    assert_eq!(
        zbus::zvariant::OwnedObjectPath::try_from(all["Menu"].try_clone().unwrap())
            .unwrap()
            .as_str(),
        "/MenuBar"
    );
    for name in [
        "IconPixmap",
        "OverlayIconName",
        "OverlayIconPixmap",
        "AttentionIconName",
        "AttentionIconPixmap",
        "AttentionMovieName",
        "ToolTip",
    ] {
        assert!(all.contains_key(name), "missing {name}");
    }
}

#[test]
fn the_icon_travels_as_argb_with_its_size() {
    let setup = setup();
    let pixmap: Vec<(i32, i32, Vec<u8>)> = setup
        .property(ITEM_PATH, ITEM, "IconPixmap")
        .try_into()
        .unwrap();
    assert_eq!(pixmap, [(2, 1, vec![4, 1, 2, 3, 40, 10, 20, 30])]);
    let tooltip: ToolTip = setup
        .property(ITEM_PATH, ITEM, "ToolTip")
        .try_into()
        .unwrap();
    assert_eq!(tooltip.2, "Sid");
    assert_eq!(
        setup
            .property(ITEM_PATH, ITEM, "Menu")
            .value_signature()
            .to_string(),
        "o"
    );
    assert_eq!(
        setup
            .property(ITEM_PATH, ITEM, "IconPixmap")
            .value_signature()
            .to_string(),
        "a(iiay)"
    );
    assert_eq!(
        setup
            .property(ITEM_PATH, ITEM, "ToolTip")
            .value_signature()
            .to_string(),
        "(sa(iiay)ss)"
    );
}

#[test]
fn a_click_on_the_icon_is_an_activation() {
    let setup = setup();
    setup
        .call(ITEM_PATH, ITEM, "Activate", &(10i32, 20i32))
        .unwrap();
    assert_eq!(
        setup.events.recv_timeout(Duration::from_secs(5)).unwrap(),
        Event::Activate
    );
    setup
        .call(ITEM_PATH, ITEM, "SecondaryActivate", &(0i32, 0i32))
        .unwrap();
    assert_eq!(
        setup.events.recv_timeout(Duration::from_secs(5)).unwrap(),
        Event::Activate
    );
    setup
        .call(ITEM_PATH, ITEM, "ContextMenu", &(0i32, 0i32))
        .unwrap();
    setup
        .call(ITEM_PATH, ITEM, "Scroll", &(1i32, "vertical"))
        .unwrap();
    setup.no_event();
}

#[test]
fn the_layout_is_a_root_with_one_child_for_each_entry() {
    let setup = setup();
    let reply = setup
        .call(
            MENU_PATH,
            MENU,
            "GetLayout",
            &(0i32, -1i32, Vec::<&str>::new()),
        )
        .unwrap();
    // Two out arguments, the revision and the layout `(ia{sv}av)`; zvariant writes the
    // signature of several arguments in parentheses.
    assert_eq!(reply.body().signature().to_string(), "(u(ia{sv}av))");
    let (revision, (id, properties, children)): (u32, Node) = reply.body().deserialize().unwrap();
    assert_eq!((revision, id), (1, 0));
    assert_eq!(
        String::try_from(properties["children-display"].try_clone().unwrap()).unwrap(),
        "submenu"
    );
    assert_eq!(children.len(), 4);
    let labels: Vec<(i32, Option<String>, Option<String>)> = children
        .iter()
        .map(|child| {
            let (id, properties, below): Node = child.try_clone().unwrap().try_into().unwrap();
            assert!(below.is_empty());
            let text = |name: &str| {
                properties
                    .get(name)
                    .map(|value| String::try_from(value.try_clone().unwrap()).unwrap())
            };
            (id, text("label"), text("type"))
        })
        .collect();
    assert_eq!(
        labels,
        [
            (1, Some("Open Sid".into()), None),
            (2, Some("New Window".into()), None),
            (SEPARATOR_BASE + 2, None, Some("separator".into())),
            (3, Some("Quit Sid".into()), None),
        ]
    );
}

#[test]
fn the_layout_depth_and_names_are_honoured() {
    let setup = setup();
    let (_, (_, _, children)) = setup.layout(0, 0, &[]).unwrap();
    assert!(children.is_empty(), "depth 0 is the node alone");
    let (_, (_, properties, children)) = setup.layout(0, 1, &["label"]).unwrap();
    assert_eq!(children.len(), 4);
    assert!(properties.is_empty(), "the root has no `label`");
    let (_, first, _): Node = children[0].try_clone().unwrap().try_into().unwrap();
    assert_eq!(first.keys().collect::<Vec<_>>(), ["label"]);
    // A leaf's layout is the leaf.
    let (_, (id, properties, children)) = setup.layout(2, -1, &[]).unwrap();
    assert_eq!((id, children.len()), (2, 0));
    assert_eq!(properties.len(), 3);
    // An item that does not exist is an error, not an empty node.
    assert!(setup.layout(99, -1, &[]).is_err());
}

#[test]
fn group_properties_and_single_properties_are_answered() {
    let setup = setup();
    let reply = setup
        .call(
            MENU_PATH,
            MENU,
            "GetGroupProperties",
            &(vec![1i32, 99, 3], vec!["label", "enabled"]),
        )
        .unwrap();
    assert_eq!(reply.body().signature().to_string(), "a(ia{sv})");
    let groups: Vec<(i32, HashMap<String, OwnedValue>)> = reply.body().deserialize().unwrap();
    assert_eq!(groups.iter().map(|(id, _)| *id).collect::<Vec<_>>(), [1, 3]);
    assert!(bool::try_from(groups[0].1["enabled"].try_clone().unwrap()).unwrap());
    assert!(!bool::try_from(groups[1].1["enabled"].try_clone().unwrap()).unwrap());
    // No ids means every node.
    let all: Vec<(i32, HashMap<String, OwnedValue>)> = setup
        .call(
            MENU_PATH,
            MENU,
            "GetGroupProperties",
            &(Vec::<i32>::new(), Vec::<&str>::new()),
        )
        .unwrap()
        .body()
        .deserialize()
        .unwrap();
    assert_eq!(all.len(), 5);
    let label: OwnedValue = setup
        .call(MENU_PATH, MENU, "GetProperty", &(1i32, "label"))
        .unwrap()
        .body()
        .deserialize()
        .unwrap();
    assert_eq!(String::try_from(label).unwrap(), "Open Sid");
    assert!(
        setup
            .call(MENU_PATH, MENU, "GetProperty", &(1i32, "nothing"))
            .is_err()
    );
}

#[test]
fn the_menu_properties_are_what_dbusmenu_clients_expect() {
    let setup = setup();
    assert_eq!(
        u32::try_from(setup.property(MENU_PATH, MENU, "Version")).unwrap(),
        3
    );
    assert_eq!(
        String::try_from(setup.property(MENU_PATH, MENU, "TextDirection")).unwrap(),
        "ltr"
    );
    assert_eq!(
        String::try_from(setup.property(MENU_PATH, MENU, "Status")).unwrap(),
        "normal"
    );
    let themes: Vec<String> = setup
        .property(MENU_PATH, MENU, "IconThemePath")
        .try_into()
        .unwrap();
    assert!(themes.is_empty());
}

#[test]
fn a_click_on_a_menu_line_is_a_menu_event() {
    let setup = setup();
    let click = |id: i32| {
        setup.call(
            MENU_PATH,
            MENU,
            "Event",
            &(id, "clicked", Value::from(""), 0u32),
        )
    };
    click(2).unwrap();
    assert_eq!(
        setup.events.recv_timeout(Duration::from_secs(5)).unwrap(),
        Event::Menu(2)
    );
    click(1).unwrap();
    assert_eq!(
        setup.events.recv_timeout(Duration::from_secs(5)).unwrap(),
        Event::Menu(1)
    );
    // A disabled line, a separator and the root report nothing.
    click(3).unwrap();
    click(SEPARATOR_BASE + 2).unwrap();
    click(0).unwrap();
    setup.no_event();
    // Opening and closing the menu are not choices.
    for event in ["opened", "closed", "hovered"] {
        setup
            .call(
                MENU_PATH,
                MENU,
                "Event",
                &(1i32, event, Value::from(""), 0u32),
            )
            .unwrap();
    }
    setup.no_event();
    // A line that does not exist is an error.
    assert!(click(42).is_err());
}

#[test]
fn a_group_of_events_reports_the_ids_that_do_not_exist() {
    let setup = setup();
    let events = vec![
        (1i32, "clicked".to_owned(), Value::from(""), 0u32),
        (77, "clicked".to_owned(), Value::from(""), 0),
        (2, "opened".to_owned(), Value::from(""), 0),
    ];
    let reply = setup.call(MENU_PATH, MENU, "EventGroup", &events).unwrap();
    assert_eq!(reply.body().signature().to_string(), "ai");
    let failed: Vec<i32> = reply.body().deserialize().unwrap();
    assert_eq!(failed, [77]);
    assert_eq!(
        setup.events.recv_timeout(Duration::from_secs(5)).unwrap(),
        Event::Menu(1)
    );
    setup.no_event();
}

#[test]
fn the_menu_needs_no_refresh_before_it_shows() {
    let setup = setup();
    let update: bool = setup
        .call(MENU_PATH, MENU, "AboutToShow", &0i32)
        .unwrap()
        .body()
        .deserialize()
        .unwrap();
    assert!(!update);
    let (updates, errors): (Vec<i32>, Vec<i32>) = setup
        .call(MENU_PATH, MENU, "AboutToShowGroup", &vec![0i32, 1])
        .unwrap()
        .body()
        .deserialize()
        .unwrap();
    assert!(updates.is_empty() && errors.is_empty());
}

#[test]
fn the_item_is_registered_when_a_watcher_appears_and_again_when_it_changes() {
    let kde = ("org.kde.StatusNotifierWatcher", ":1.20".to_owned());
    let kde_again = ("org.kde.StatusNotifierWatcher", ":1.31".to_owned());
    let free = ("org.freedesktop.StatusNotifierWatcher", ":1.8".to_owned());
    assert_eq!(next_step(None, None), Step::Forget);
    assert_eq!(
        next_step(None, Some(&kde)),
        Step::Register("org.kde.StatusNotifierWatcher")
    );
    assert_eq!(next_step(Some(&kde), Some(&kde)), Step::Keep);
    // The shell restarted: the same name has a new owner.
    assert_eq!(
        next_step(Some(&kde), Some(&kde_again)),
        Step::Register("org.kde.StatusNotifierWatcher")
    );
    // The desktop moved to the other watcher name.
    assert_eq!(
        next_step(Some(&kde), Some(&free)),
        Step::Register("org.freedesktop.StatusNotifierWatcher")
    );
    assert_eq!(next_step(Some(&kde), None), Step::Forget);
}

#[test]
fn a_tray_that_is_not_valid_is_refused_before_the_bus_is_touched() {
    let mut invalid = config();
    invalid.menu.push(Entry::Item {
        id: 1,
        label: "Again".into(),
        enabled: true,
    });
    assert!(matches!(
        super::Tray::new(invalid),
        Err(crate::Error::Invalid(message)) if message.contains("used twice")
    ));
    let mut huge = config();
    huge.icon = Icon {
        width: 300,
        height: 1,
        rgba: vec![0; 1200],
    };
    assert!(matches!(
        super::Tray::new(huge),
        Err(crate::Error::Invalid(_))
    ));
}
