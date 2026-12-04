//! Containers: a tab's page keeps its cookies and storage apart from the profile's own and
//! from every other container's. A container is a context of its own over the profile's
//! network, so it goes out through the profile's proxy and under its privacy settings.

use std::{io, sync::Arc};

use browser_core::{CONTAINERS, TabId};
use cef::RequestContext;

use super::{Engine, network::ProxyRoute};
use crate::scheme::SchemeRoutes;

impl Engine {
    /// Puts a tab's page in a container, or back in the profile's own storage with None. A
    /// name that is not in `browser_core::CONTAINERS` counts as None. A page already made is
    /// dropped and made again in its new storage when the tab is next shown.
    pub fn set_container(&mut self, id: TabId, container: Option<&str>) {
        let container = container
            .and_then(|name| CONTAINERS.iter().find(|known| **known == name))
            .map(|name| (*name).to_owned());
        if self.containers.get(&id) == container.as_ref() {
            return;
        }
        match container {
            Some(name) => {
                self.containers.insert(id, name);
            }
            None => {
                self.containers.remove(&id);
            }
        }
        if self.pages.contains_key(&id) {
            self.discard_page(id);
        }
    }

    /// The storage a tab's page is made in, with the routes its scheme handler answers from,
    /// once both are ready. None until then.
    pub(super) fn page_context(
        &mut self,
        id: TabId,
    ) -> io::Result<Option<(RequestContext, Arc<SchemeRoutes>)>> {
        if !self.context_ready()? {
            return Ok(None);
        }
        let Some(name) = self.containers.get(&id).cloned() else {
            let Some(context) = self.context.clone() else {
                return Ok(None);
            };
            return Ok(Some((context, self.group.routes.clone())));
        };
        let group = self.group.container(&name)?;
        let context = group.acquire()?;
        if !group.initialized() || self.group.network.route() == ProxyRoute::Pending {
            return Ok(None);
        }
        if !group.configured() {
            group.configure(
                &context,
                &self.site_preferences,
                &self.web_preferences,
                self.guest,
            )?;
        }
        Ok(Some((context, group.routes.clone())))
    }

    /// The routes a tab's page answers from: those of the storage it was made in.
    pub(super) fn routes_for(&self, id: TabId) -> Arc<SchemeRoutes> {
        self.containers
            .get(&id)
            .and_then(|name| self.group.existing_container(name))
            .map_or_else(|| self.group.routes.clone(), |group| group.routes.clone())
    }
}
