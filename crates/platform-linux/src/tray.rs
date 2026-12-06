//! A notification-area icon with a menu, for running in the background after the last window
//! closed. It speaks the StatusNotifierItem protocol, which KDE Plasma, GNOME with the
//! AppIndicator extension, Xfce, Cinnamon, MATE, Budgie, Sway's waybar and most other desktops
//! show, and the dbusmenu protocol for the menu that opens with a right click.
//!
//! The icon is served from a thread of this process and registers with the desktop's
//! `StatusNotifierWatcher`. When the desktop has no watcher yet (or its shell restarts, which
//! makes the icon vanish) the tray registers again as soon as one appears, so [`Tray::new`]
//! succeeds without a tray host; [`is_available`] says whether there is one now. The person's
//! clicks arrive as [`Event`]s on [`Tray::events`]; Sid polls them from its own loop.

mod model;
#[cfg(unix)]
mod service;
#[cfg(all(test, unix))]
mod tests;

use std::sync::mpsc::Receiver;

pub use model::{Config, Entry, Event, Icon};

#[cfg(not(unix))]
use crate::Error;
use crate::Result;

/// A tray icon shown for as long as this value lives; dropping it removes the icon.
pub struct Tray {
    events: Receiver<Event>,
    #[cfg(unix)]
    _running: service::Running,
}

impl Tray {
    /// Shows the icon with `config`'s title, picture and menu.
    ///
    /// [`Error::Unavailable`](crate::Error::Unavailable) when the session bus is not reachable;
    /// [`Error::Invalid`](crate::Error::Invalid) when `config` is not valid (an icon larger than
    /// 256 pixels, a menu id that is zero or used twice, an empty label).
    pub fn new(config: Config) -> Result<Tray> {
        config.validate()?;
        #[cfg(unix)]
        {
            let (sender, events) = std::sync::mpsc::channel();
            let running = service::Running::start(&config, sender)?;
            Ok(Tray {
                events,
                _running: running,
            })
        }
        #[cfg(not(unix))]
        {
            Err(Error::Unsupported)
        }
    }

    /// What the person did with the icon since it was last read.
    pub fn events(&self) -> &Receiver<Event> {
        &self.events
    }
}

/// Whether the session bus is reachable and a StatusNotifierWatcher (`org.kde.` or
/// `org.freedesktop.StatusNotifierWatcher`) owns its name, which is what shows an icon.
pub fn is_available() -> bool {
    #[cfg(unix)]
    {
        service::host_available()
    }
    #[cfg(not(unix))]
    {
        false
    }
}
