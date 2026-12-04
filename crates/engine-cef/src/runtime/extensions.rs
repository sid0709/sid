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
    fn address(&self) -> io::Result<String> {
        Ok(match self {
            Self::Manager => "chrome://extensions/".into(),
            Self::Shortcuts => "chrome://extensions/shortcuts".into(),
            Self::Store => "https://chromewebstore.google.com/".into(),
            Self::Details(id)
                if id.len() == 32 && id.bytes().all(|byte| (b'a'..=b'p').contains(&byte)) =>
            {
                format!("chrome://extensions/?id={id}")
            }
            Self::Details(_) => return Err(io::Error::other("Invalid extension ID")),
        })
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
