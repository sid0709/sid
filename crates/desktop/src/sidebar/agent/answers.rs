//! What the window answers a run's browser: each ask of the run's (`Event`) is carried out on its tab, or handed on to
//! whoever shows it.

use std::time::Instant;

use browser_core::{EngineEvent, NEW_TAB, NavigationCommand, Tabs};
use engine_cef::{Engine, PageRequest};
use serde_json::json;

use super::{Event, Run, Told, browser, parts, sight};

impl Run {
    pub(crate) fn dispatch(
        &mut self,
        event: Event,
        engine: &mut Engine,
        tabs: &mut Tabs,
        visible: bool,
    ) -> Option<Event> {
        match event {
            Event::OpenResearch(addresses, reply) => {
                self.close_research(engine);
                if self.tab_set.is_none() || addresses.len() > sid_harness::model::MAX_READ_PAGES {
                    let _ = reply.send(Err(
                        "Background reading is unavailable for this request.".into()
                    ));
                    return None;
                }
                let container = tabs
                    .iter()
                    .find(|item| item.id == self.tab)
                    .and_then(|item| item.container.clone());
                let mut pages = Vec::new();
                for address in addresses {
                    let tab = tabs.reserve_id();
                    engine.set_container(tab, container.as_deref());
                    pages.push((tab, address));
                }
                self.research.clone_from(&pages);
                if reply.send(Ok(json!({}))).is_err() {
                    self.close_research(engine);
                    return None;
                }
                return Some(Event::ResearchPreload(pages));
            }
            Event::ResearchPage(index, request, reply) => {
                if let Some((tab, address)) = self.research.get(index) {
                    if !engine.has_page(*tab) {
                        let _ = reply.send(Err("The research page is still opening.".into()));
                        return Some(Event::ResearchPreload(vec![(*tab, address.clone())]));
                    }
                    engine.agent_request(*tab, request, reply);
                } else {
                    let _ = reply.send(Err("This research page has already closed.".into()));
                }
            }
            Event::CloseResearch => self.close_research(engine),
            Event::SitePage(site, request, reply) => {
                return self.site_pages.ask(site, request, reply, self.tab, engine, tabs);
            }
            Event::LeavePage(address) => self.site_pages.leave(&address, engine),
            Event::Tabs(reply) => {
                let current = self.tab;
                let taken = self.tabs_of_parts();
                let list = self
                    .tab_set
                    .as_mut()
                    .map_or_else(Vec::new, |set| set.list(tabs, current, &taken));
                let _ = reply.send(serde_json::to_value(list).map_err(|error| error.to_string()));
            }
            Event::TabState(reply) => {
                let state = tabs.iter().find(|tab| tab.id == self.tab).map(|tab| {
                    json!({
                        "address": tab.address,
                        "title": tab.title,
                        "canGoBack": tab.navigation.can_go_back,
                        "canGoForward": tab.navigation.can_go_forward,
                    })
                });
                let _ = reply.send(state.ok_or_else(|| "The run's tab is closed.".to_owned()));
            }
            Event::TabAction(kind, reply) => return self.tab_action(kind, reply, engine, tabs),
            Event::Beside(part) => {
                let has_room = parts::has_room(self.part_runs().count());
                let id = self.begin_part(part, has_room, tabs)?;
                let tab = tabs.iter().find(|tab| tab.id == id);
                engine.set_container(id, tab.and_then(|tab| tab.container.as_deref()));
                return Some(Event::TabChanged);
            }
            Event::Downloads(address, reply) => {
                // One the run asked for goes to the downloads folder with no question: nobody may be there to answer it.
                let begun = address.is_none_or(|address| engine.download(self.tab, &address, false));
                let _ = reply.send(if begun {
                    Ok(browser::downloads::told(&engine.downloads_of(|tab| self.works_in(tab))))
                } else {
                    Err("The browser could not download from this page.".into())
                });
            }
            Event::SessionFetch(request, reply) => engine.session_fetch(self.tab, request, reply),
            Event::SessionLogin(url, reply) => engine.cookie_names(self.tab, &[url], reply),
            Event::Page(PageRequest::Frame, reply) => {
                if let Some(reason) = self.load_failure.take() {
                    let _ = reply.send(Ok(json!({ "loadFailure": reason })));
                } else if !self.navigating
                    && tabs
                        .iter()
                        .find(|tab| tab.id == self.tab)
                        .is_some_and(|tab| tab.address == NEW_TAB)
                {
                    let _ = reply.send(Ok(json!({ "startPage": true })));
                } else {
                    engine.agent_request(self.tab, PageRequest::Frame, reply);
                }
            }
            Event::Observed => self.navigating = false,
            Event::Page(PageRequest::Screenshot | PageRequest::Part { .. }, reply)
                if !sight::may_picture(visible, self.sees_parked, engine.is_parked(self.tab)) =>
            {
                let _ = reply.send(Err("The page is running in the background.".into()));
            }
            Event::Page(PageRequest::Cursor(_, Some(_)), reply) if !visible => {
                let _ = reply.send(Ok(json!({})));
            }
            Event::Page(request, reply) => {
                if matches!(request, PageRequest::Mouse(_) | PageRequest::Key(_)) {
                    self.last_input = Some(Instant::now());
                }
                if matches!(
                    request,
                    PageRequest::Mouse(_)
                        | PageRequest::Key(_)
                        | PageRequest::Paste(..)
                        | PageRequest::Type(_)
                        | PageRequest::Interact(_)
                ) && let Some(set) = self.tab_set.as_mut()
                {
                    set.mark_written(self.tab);
                }
                if let PageRequest::Mouse(mouse) = &request {
                    match mouse["type"].as_str() {
                        Some("mousePressed") => self.pressed_mouse = Some(mouse.clone()),
                        Some("mouseReleased") => self.pressed_mouse = None,
                        _ => {}
                    }
                }
                engine.agent_request(self.tab, request, reply);
            }
            Event::Navigate(command, reply) => {
                let tab = tabs.iter().find(|tab| tab.id == self.tab);
                let blocked = match &command {
                    NavigationCommand::Back => tab.is_none_or(|tab| !tab.navigation.can_go_back),
                    NavigationCommand::Forward => {
                        tab.is_none_or(|tab| !tab.navigation.can_go_forward)
                    }
                    _ => false,
                };
                if blocked {
                    let why = if matches!(command, NavigationCommand::Forward) {
                        "The tab has no page to go forward to."
                    } else {
                        "The tab has no page to go back to."
                    };
                    let _ = reply.send(Err(why.into()));
                    return None;
                }
                self.load_failure = None;
                self.navigating = matches!(command, NavigationCommand::Load(_));
                if engine.command(self.tab, command.clone()) {
                    let _ = reply.send(Ok(json!({})));
                } else if let NavigationCommand::Load(url) = command {
                    tabs.apply(EngineEvent::Address(self.tab, url));
                    tabs.apply(EngineEvent::Title(self.tab, String::new()));
                    let _ = reply.send(Ok(json!({})));
                    return Some(Event::TabChanged);
                } else {
                    let why = match &command {
                        NavigationCommand::Forward => "The tab has no page to go forward to.",
                        NavigationCommand::Back => "The tab has no page to go back to.",
                        _ => "The tab could not run that browser command.",
                    };
                    let _ = reply.send(Err(why.into()));
                }
            }
            Event::CursorWorld(world) => self.cursor_world = Some(world),
            Event::Told(Told::Paused(_)) | Event::Told(Told::Awaiting(_)) => {
                self.last_input = None;
                return Some(event);
            }
            event => return Some(event),
        }
        None
    }
}
