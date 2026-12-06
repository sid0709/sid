use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    io,
    path::{Path, PathBuf},
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use browser_core::{SitePreferences, WebPreferences};
use cef::*;

use super::{
    network::{self, ProfileNetwork, ProxyRoute},
    preferences,
};
use crate::{downloads::Downloads, scheme::SchemeRoutes};

pub(super) struct ContextGroup {
    settings: Option<RequestContextSettings>,
    context: RefCell<Option<RequestContext>>,
    pub(super) open_windows: Cell<usize>,
    pub(super) routes: Arc<SchemeRoutes>,
    pub(super) downloads: Downloads,
    pub(super) network: ProfileNetwork,
    /// Kept in memory, over the Default profile's settings.
    pub(super) private: bool,
    /// Chromium has set the context up.
    initialized: Arc<AtomicBool>,
    /// The profile's settings are in place: pages may load.
    configured: Cell<bool>,
    /// The profile's own choice of page preloading, which a proxy overrides.
    prediction: Cell<Option<i32>>,
    /// Where this profile's containers keep their data, one folder each. None when the
    /// containers are kept in memory, or when this group is a container itself.
    containers_path: Option<PathBuf>,
    /// The containers of this profile, by name. Each has its own context, which goes out
    /// over this profile's network and so follows its proxy.
    containers: RefCell<HashMap<String, Rc<ContextGroup>>>,
}

impl ContextGroup {
    fn new(
        settings: Option<RequestContextSettings>,
        network: ProfileNetwork,
        private: bool,
        initialized: Arc<AtomicBool>,
        containers_path: Option<PathBuf>,
    ) -> Self {
        Self {
            settings,
            context: RefCell::new(None),
            open_windows: Cell::new(0),
            routes: Arc::new(SchemeRoutes::default()),
            downloads: Downloads::default(),
            network,
            private,
            initialized,
            configured: Cell::new(false),
            prediction: Cell::new(None),
            containers_path,
            containers: RefCell::default(),
        }
    }

    /// Chromium's own context, the Default profile's, set up once `ready` says Chromium is.
    /// Its containers are kept under `containers`.
    pub(super) fn global(
        network: ProfileNetwork,
        ready: Arc<AtomicBool>,
        containers: PathBuf,
    ) -> Self {
        Self::new(None, network, false, ready, Some(containers))
    }

    /// A context kept in memory, for private windows.
    pub(super) fn private(network: ProfileNetwork) -> Self {
        Self::new(
            Some(RequestContextSettings::default()),
            network,
            true,
            Arc::default(),
            None,
        )
    }

    /// A profile's context, kept at `path`, with its containers under `containers` when given.
    pub(super) fn persistent(
        path: &Path,
        network: ProfileNetwork,
        containers: Option<PathBuf>,
    ) -> io::Result<Self> {
        std::fs::create_dir_all(path)?;
        let path = path
            .to_str()
            .ok_or_else(|| io::Error::other("CEF needs a Unicode profile path"))?;
        Ok(Self::new(
            Some(RequestContextSettings {
                cache_path: CefString::from(path),
                persist_session_cookies: 1,
                ..Default::default()
            }),
            network,
            false,
            Arc::default(),
            containers,
        ))
    }

    pub(super) fn acquire(&self) -> io::Result<RequestContext> {
        let mut stored = self.context.borrow_mut();
        if let Some(context) = &*stored {
            return Ok(context.clone());
        }
        let context = match &self.settings {
            Some(settings) => {
                let mut handler = ContextEvents::new(
                    self.network.clone(),
                    self.private,
                    self.initialized.clone(),
                );
                request_context_create_context(Some(settings), Some(&mut handler))
            }
            None => request_context_get_global_context(),
        }
        .ok_or_else(|| io::Error::other("CEF could not create the profile context"))?;
        self.routes.register(&context)?;
        *stored = Some(context.clone());
        Ok(context)
    }

    /// The container of this profile with this name, made on first use. In a private
    /// profile it is kept in memory; otherwise it is kept in its own folder.
    pub(super) fn container(&self, name: &str) -> io::Result<Rc<ContextGroup>> {
        if let Some(group) = self.containers.borrow().get(name) {
            return Ok(group.clone());
        }
        let group = Rc::new(match &self.containers_path {
            Some(base) if !self.private => {
                ContextGroup::persistent(&base.join(name), self.network.clone(), None)?
            }
            _ => ContextGroup::private(self.network.clone()),
        });
        self.containers
            .borrow_mut()
            .insert(name.to_owned(), group.clone());
        Ok(group)
    }

    /// The container with this name, if one has been made.
    pub(super) fn existing_container(&self, name: &str) -> Option<Rc<ContextGroup>> {
        self.containers.borrow().get(name).cloned()
    }

    /// Every container of this profile whose settings are in place, with its context.
    pub(super) fn configured_containers(&self) -> Vec<(Rc<ContextGroup>, RequestContext)> {
        self.containers
            .borrow()
            .values()
            .filter(|group| group.configured())
            .filter_map(|group| {
                let context = group.context.borrow().clone()?;
                Some((group.clone(), context))
            })
            .collect()
    }

    /// The profile and every container that has storage, including ones unopened this session.
    pub(super) fn cache_contexts(&self) -> io::Result<Vec<RequestContext>> {
        let mut contexts = vec![self.acquire()?];
        for name in browser_core::CONTAINERS {
            let group = if let Some(group) = self.existing_container(name) {
                group
            } else if let Some(base) = &self.containers_path
                && base.join(name).try_exists()?
            {
                self.container(name)?
            } else {
                continue;
            };
            contexts.push(group.acquire()?);
        }
        Ok(contexts)
    }

    pub(super) fn initialized(&self) -> bool {
        self.initialized.load(Ordering::Acquire)
    }

    pub(super) fn configured(&self) -> bool {
        self.configured.get()
    }

    pub(super) fn prediction(&self) -> Option<i32> {
        self.prediction.get()
    }

    /// Puts the profile's route and settings in place before its first page.
    pub(super) fn configure(
        &self,
        context: &RequestContext,
        site: &SitePreferences,
        web: &WebPreferences,
        guest: bool,
    ) -> io::Result<()> {
        if !network::apply(context, self.network.route(), self.private) {
            return Err(io::Error::other(
                "Chromium would not use this profile's proxy, so its pages do not load.",
            ));
        }
        preferences::apply_site_preferences(context, &SitePreferences::default(), site, guest);
        self.apply_web_preferences(context, None, web);
        self.configured.set(true);
        Ok(())
    }

    pub(super) fn apply_web_preferences(
        &self,
        context: &RequestContext,
        previous: Option<&WebPreferences>,
        next: &WebPreferences,
    ) -> Vec<&'static str> {
        self.prediction.set(Some(preferences::prediction(next)));
        let proxied = self.network.route().for_private(self.private) != ProxyRoute::Direct;
        preferences::apply_web_preferences(context, previous, next, proxied, self.private)
    }

    /// Puts a changed route to work, when the context is set up by now; one that is not
    /// yet takes the route as it is when it is. Containers follow their profile's route.
    pub(super) fn reroute(&self, before: ProxyRoute, route: ProxyRoute) {
        if self.initialized()
            && let Some(context) = &*self.context.borrow()
            && !network::change(context, before, route, self.private, self.prediction.get())
        {
            // No further page until the proxy takes: `configure` says why.
            self.configured.set(false);
        }
        for container in self.containers.borrow().values() {
            container.reroute(before, route);
        }
    }
}

impl Drop for ContextGroup {
    fn drop(&mut self) {
        if let Some(context) = self.context.get_mut().take() {
            SchemeRoutes::unregister(&context);
        }
    }
}

wrap_request_context_handler! {
    struct ContextEvents {
        network: ProfileNetwork,
        private: bool,
        initialized: Arc<AtomicBool>,
    }

    impl RequestContextHandler {
        fn on_request_context_initialized(&self, request_context: Option<&mut RequestContext>) {
            // At once, so that nothing the profile starts by itself goes out first.
            if let Some(context) = request_context {
                network::apply(context, self.network.route(), self.private);
            }
            self.initialized.store(true, Ordering::Release);
        }

        fn resource_request_handler(
            &self, browser: Option<&mut Browser>, _frame: Option<&mut Frame>,
            _request: Option<&mut Request>, is_navigation: std::os::raw::c_int,
            is_download: std::os::raw::c_int, _initiator: Option<&CefString>,
            _disable_default: Option<&mut std::os::raw::c_int>,
        ) -> Option<ResourceRequestHandler> {
            // A page's requests go through its own handler: these are the ones no page made.
            (browser.is_none()
                && is_navigation == 0
                && is_download == 0
                && self.network.blocks_ads.load(Ordering::Relaxed))
            .then(crate::scheme::worker_handler)
        }
    }
}
