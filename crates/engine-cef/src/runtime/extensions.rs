use std::{io, sync::atomic::Ordering};

use cef::*;

use super::Engine;

#[derive(Clone)]
pub enum ExtensionsPage {
    Manager,
    Shortcuts,
    Store,
    Details(String),
}

impl ExtensionsPage {
    /// The address of the page: Chromium's own for the manager, its shortcuts and an extension's
    /// details, the Chrome Web Store's for the store.
    pub fn address(&self) -> io::Result<String> {
        Ok(match self {
            Self::Manager => "chrome://extensions/".into(),
            Self::Shortcuts => "chrome://extensions/shortcuts".into(),
            Self::Store => "https://chromewebstore.google.com/".into(),
            Self::Details(id) if crate::extensions::is_extension_id(id) => {
                format!("chrome://extensions/?id={id}")
            }
            Self::Details(_) => return Err(io::Error::other("Invalid extension ID")),
        })
    }

    /// Whether the page is one of Chromium's own (`chrome://`), which only a page of Chrome
    /// style can show.
    pub fn is_chromium_page(&self) -> bool {
        !matches!(self, Self::Store)
    }
}

impl Engine {
    pub fn installed_extensions(&self) -> Vec<crate::Extension> {
        if self.guest {
            return Vec::new();
        }
        self.context
            .as_ref()
            .map(crate::scheme::extension_records)
            .unwrap_or_default()
    }

    /// Opens an extension's popup page under the button that was pressed: `anchor` is a point of
    /// the window, in points from its top left. The popup is a window of Chrome style of its own
    /// (`extensions/popup.rs`); it closes when the keyboard goes elsewhere.
    pub fn open_extension_popup(
        &mut self,
        id: &str,
        parent: raw_window_handle::WindowHandle<'_>,
        anchor: (i32, i32),
    ) -> io::Result<()> {
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            let _ = (id, parent, anchor);
            Err(crate::extensions::unsupported())
        }
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        {
            if self.guest || !crate::runtime_style::chrome() {
                return Err(io::Error::other(
                    "Extension popups need pages of Chrome style, in a regular window.",
                ));
            }
            let extension = self
                .installed_extensions()
                .into_iter()
                .find(|extension| extension.id == id && extension.enabled)
                .ok_or_else(|| io::Error::other("That extension is not on."))?;
            let address = extension
                .popup
                .as_deref()
                .and_then(|page| crate::extensions::popup_address(id, page))
                .ok_or_else(|| io::Error::other("That extension has no popup."))?;
            self.close_extension_popup();
            if !self.context_ready()? {
                return Err(io::Error::other(
                    "This profile is still starting. Try again in a moment.",
                ));
            }
            let mut context = self
                .context
                .clone()
                .ok_or_else(|| io::Error::other("This profile is not ready."))?;
            // Where Sid's own engine can be told, the page in front is the popup's owner.
            let owner = self
                .has_extension_actions()
                .then(|| self.active_browser_id())
                .flatten();
            let popup = crate::extensions::ExtensionPopup::open(
                parent,
                anchor,
                &address,
                &mut context,
                owner,
            )?;
            *self.extension_popup.borrow_mut() = Some(popup);
            Ok(())
        }
    }

    /// Closes the extension popup, when one is open.
    pub fn close_extension_popup(&self) {
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        if let Some(popup) = self.extension_popup.borrow_mut().take() {
            popup.close();
        }
    }

    /// Whether an extension popup is open. One closes itself when its page closes it, Escape is
    /// pressed or the keyboard goes to another window.
    pub fn extension_popup_open(&self) -> bool {
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        {
            self.extension_popup.borrow().is_some()
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            false
        }
    }

    /// The form the extension popup is seen in, in the window's pixels. It is a window inside the
    /// app's, whose shadow the app casts for it.
    #[cfg(target_os = "windows")]
    pub fn extension_popup_form(&self) -> Option<platform_windows::region::Rounded> {
        self.extension_popup.borrow().as_ref()?.form()
    }

    /// Closes the extension popup that should close: called every turn.
    pub(super) fn watch_extension_popup(&self) {
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        {
            let closing = self
                .extension_popup
                .borrow()
                .as_ref()
                .is_some_and(|popup| !popup.tick());
            if closing {
                self.close_extension_popup();
            }
        }
    }

    /// Pins an extension to the toolbar, or takes it off. The profile's list is the one Chromium's
    /// own toolbar model reads. False when Chromium would not take it.
    pub fn set_extension_pinned(&self, id: &str, pinned: bool) -> bool {
        !self.guest
            && self
                .context
                .as_ref()
                .is_some_and(|context| crate::extensions::set_pinned(context, id, pinned))
    }

    /// Makes tab `id`'s page one of Chromium's own (`chrome://extensions`), which a page of Chrome
    /// style can show in a tab as Chrome does. The tab's page starts there when it is made, or
    /// goes there if it exists. The address the tab shows; an error where Chrome style is off.
    pub fn open_extensions_in_tab(
        &mut self,
        id: browser_core::TabId,
        page: &ExtensionsPage,
    ) -> io::Result<String> {
        if self.guest || !crate::runtime_style::chrome() {
            return Err(io::Error::other(
                "Chromium's extension pages need pages of Chrome style, in a regular window.",
            ));
        }
        let address = page.address()?;
        match self.pages.get(&id) {
            Some(page) => page.load_address(&address),
            None => {
                self.start_overrides.insert(id, address.clone());
            }
        }
        Ok(address)
    }

    pub fn open_extensions(
        &mut self,
        page: ExtensionsPage,
        exclude_from_capture: bool,
    ) -> io::Result<()> {
        self.open_chromium_tool(&page.address()?, exclude_from_capture)
    }

    pub fn open_certificate_manager(&mut self, exclude_from_capture: bool) -> io::Result<()> {
        self.open_chromium_tool("chrome://certificate-manager/", exclude_from_capture)
    }

    fn open_chromium_tool(&mut self, address: &str, exclude_from_capture: bool) -> io::Result<()> {
        if self.guest || self.runtime.is_quitting() || !self.runtime.0.ready.load(Ordering::Acquire)
        {
            return Err(io::Error::other(
                "This Chromium tool needs a regular profile and a ready browser.",
            ));
        }
        #[cfg(not(target_os = "windows"))]
        let _ = exclude_from_capture;
        #[cfg(target_os = "windows")]
        self.update_extensions_capture(exclude_from_capture)?;
        let address = CefString::from(address);
        if let Some(window) = &self.extensions_window
            && window.is_closed() == 0
        {
            let frame = window
                .child_view_at(0)
                .and_then(|view| view.as_browser_view())
                .and_then(|view| view.browser())
                .and_then(|browser| browser.main_frame())
                .ok_or_else(|| io::Error::other("The extensions manager is opening."))?;
            frame.load_url(Some(&address));
            window.activate();
            return Ok(());
        }

        if !self.context_ready()? {
            return Err(io::Error::other(
                "This profile is still starting. Try again in a moment.",
            ));
        }
        let mut client = ManagerClient::new();
        let mut browser_delegate = ChromeView::new();
        let view = browser_view_create(
            Some(&mut client),
            Some(&address),
            Some(&BrowserSettings::default()),
            None,
            self.context.as_mut(),
            Some(&mut browser_delegate),
        )
        .ok_or_else(|| io::Error::other("Chromium could not create an extensions page."))?;
        let mut delegate = ManagerWindow::new(view.clone());
        let window = window_create_top_level(Some(&mut delegate))
            .ok_or_else(|| io::Error::other("Chromium could not open the extensions manager."))?;
        self.extensions_window = Some(window.clone());
        #[cfg(target_os = "windows")]
        {
            self.extensions_capture = Default::default();
            self.extensions_excluded = false;
            self.update_extensions_capture(exclude_from_capture)?;
        }
        window.show();
        window.activate();
        view.request_focus();
        Ok(())
    }

    #[cfg(target_os = "windows")]
    pub fn update_extensions_capture(&mut self, exclude: bool) -> io::Result<()> {
        if let Some(window) = &self.extensions_window
            && window.is_closed() == 0
            && exclude != self.extensions_excluded
        {
            if let Err(error) = self.extensions_capture.apply_cef(window, exclude) {
                window.hide();
                self.retire_extensions();
                return Err(error);
            }
            self.extensions_excluded = exclude;
        }
        Ok(())
    }
}

wrap_client! {
    struct ManagerClient;
    impl Client {}
}

wrap_browser_view_delegate! {
    struct ChromeView {}
    impl ViewDelegate {}
    impl BrowserViewDelegate {
        fn browser_runtime_style(&self) -> RuntimeStyle { RuntimeStyle::CHROME }
        fn chrome_toolbar_type(&self, _view: Option<&mut BrowserView>) -> ChromeToolbarType {
            ChromeToolbarType::NONE
        }
    }
}

wrap_window_delegate! {
    struct ManagerWindow { view: BrowserView }
    impl ViewDelegate {}
    impl PanelDelegate {}
    impl WindowDelegate {
        fn window_runtime_style(&self) -> RuntimeStyle { RuntimeStyle::CHROME }

        fn on_window_created(&self, window: Option<&mut Window>) {
            if let Some(window) = window {
                window.set_to_fill_layout();
                window.add_child_view(Some(&mut View::from(&self.view)));
                window.center_window(Some(&Size { width: 980, height: 680 }));
                window.set_title(Some(&CefString::from("Sid Extensions")));
            }
        }

        fn can_close(&self, _window: Option<&mut Window>) -> i32 {
            self.view.browser().and_then(|browser| browser.host()).map_or(1, |host| host.try_close_browser())
        }
    }
}
