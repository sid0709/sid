//! What the `sid` command and `sid mcp` share: a connection to the running Sid, the tab they
//! work in, and the last map of that tab's controls, so that an element can be named by its
//! number in the map, by its name, or by a CSS selector (`--css`), as in sid-browser.

use std::{
    fs,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::client::Client;

/// Why a command failed, as its exit code says (sid-browser's codes).
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Failure {
    pub code: u8,
    pub kind: &'static str,
    pub message: String,
    pub hint: Option<&'static str>,
}

impl Failure {
    pub(crate) fn new(code: u8, kind: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            kind,
            message: message.into(),
            hint: None,
        }
    }

    fn hint(mut self, hint: &'static str) -> Self {
        self.hint = Some(hint);
        self
    }
}

pub(crate) const FAILED: u8 = 1;
pub(crate) const USAGE: u8 = 2;
pub(crate) const TARGET: u8 = 4;
pub(crate) const TIMEOUT: u8 = 5;
pub(crate) const NOT_REACHABLE: u8 = 6;

/// An element of a map: its number, role and name, and the selector that finds it again.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
pub(crate) struct Element {
    pub n: usize,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub name: String,
    pub selector: String,
}

/// The tab the session works in and the last map of it.
#[derive(Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
pub(crate) struct State {
    pub tab: Option<String>,
    pub map: Vec<Element>,
}

/// How a command names an element.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Target {
    Number(usize),
    Name(String),
    Css(String),
}

impl Target {
    pub(crate) fn parse(word: &str, css: bool) -> Self {
        if css {
            return Self::Css(word.to_owned());
        }
        match word.parse::<usize>() {
            Ok(number) if number > 0 => Self::Number(number),
            _ => Self::Name(word.to_owned()),
        }
    }
}

pub(crate) struct Session {
    socket: PathBuf,
    /// Where the state is kept between commands; none for `sid mcp`, which keeps it in memory.
    file: Option<PathBuf>,
    kind: &'static str,
    client: Option<Client>,
    pub(crate) state: State,
}

impl Session {
    pub(crate) fn new(socket: PathBuf, file: Option<PathBuf>, kind: &'static str) -> Self {
        let state = file
            .as_deref()
            .and_then(|file| fs::read(file).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self {
            socket,
            file,
            kind,
            client: None,
            state,
        }
    }

    fn save(&self) {
        let Some(file) = &self.file else {
            return;
        };
        if let Some(folder) = file.parent() {
            let _ = fs::create_dir_all(folder);
        }
        if let Ok(bytes) = serde_json::to_vec(&self.state) {
            let _ = fs::write(file, bytes);
        }
    }

    /// Sends a request, connecting first; a connection that broke is made again once.
    pub(crate) fn call(&mut self, method: &str, params: Value) -> Result<Value, Failure> {
        for attempt in 0..2 {
            if self.client.is_none() {
                let client = Client::connect(&self.socket, self.kind)
                    .map_err(|error| Failure::new(NOT_REACHABLE, "sid", error))?;
                self.client = Some(client);
            }
            let Some(client) = self.client.as_mut() else {
                break;
            };
            match client.call(method, params.clone()) {
                Ok(value) => return Ok(value),
                Err(error) if attempt == 0 && error.starts_with("Could not talk to Sid") => {
                    self.client = None;
                }
                Err(error)
                    if error.starts_with("Sid closed") || error.starts_with("Could not talk") =>
                {
                    self.client = None;
                    return Err(Failure::new(NOT_REACHABLE, "sid", error));
                }
                Err(error) => return Err(classify(error)),
            }
        }
        Err(Failure::new(
            NOT_REACHABLE,
            "sid",
            super::client::NOT_LISTENING,
        ))
    }

    /// The tab a page request goes to: the one given, else the session's.
    fn tab(&self, given: Option<&str>) -> Result<String, Failure> {
        given
            .map(str::to_owned)
            .or_else(|| self.state.tab.clone())
            .ok_or_else(|| {
                Failure::new(USAGE, "usage", "No tab yet.")
                    .hint("Open one with sid open <address>, or pick one with sid tab use <n>.")
            })
    }

    /// Calls a page request on the session's tab (or `tab`).
    pub(crate) fn page(
        &mut self,
        method: &str,
        mut params: Value,
        tab: Option<&str>,
    ) -> Result<Value, Failure> {
        let tab = self.tab(tab)?;
        params["tab"] = json!(tab);
        self.call(method, params)
    }

    /// Opens `url`: in the session's tab, or a new one the first time or when asked.
    pub(crate) fn open(&mut self, url: &str, new_tab: bool) -> Result<Value, Failure> {
        let reuse = self.state.tab.clone().filter(|_| !new_tab);
        let answer = self.call(
            "open",
            json!({ "url": url, "tab": reuse, "new_tab": reuse.is_none() }),
        );
        let answer = match answer {
            // The tab the session had is gone: a new one.
            Err(failure) if reuse.is_some() && failure.message.starts_with("No tab") => {
                self.call("open", json!({ "url": url, "new_tab": true }))?
            }
            other => other?,
        };
        if let Some(tab) = answer["tab"].as_str() {
            self.state.tab = Some(tab.to_owned());
        }
        self.state.map.clear();
        self.save();
        Ok(json!({ "url": url, "tab": self.state.tab }))
    }

    pub(crate) fn tabs(&mut self) -> Result<Value, Failure> {
        let mut tabs = self.call("tabs", json!({}))?;
        if let Some(list) = tabs.as_array_mut() {
            for (index, tab) in list.iter_mut().enumerate() {
                tab["n"] = json!(index + 1);
                tab["session"] = json!(tab["tab"].as_str() == self.state.tab.as_deref());
            }
        }
        Ok(tabs)
    }

    /// Makes a tab, by its number in `tab list` or its name, the session's, and shows it.
    pub(crate) fn use_tab(&mut self, which: &str) -> Result<Value, Failure> {
        let tab = self.resolve_tab(which)?;
        self.call("use", json!({ "tab": tab }))?;
        self.state.tab = Some(tab.clone());
        self.state.map.clear();
        self.save();
        Ok(json!({ "tab": tab }))
    }

    pub(crate) fn close_tab(&mut self, which: Option<&str>) -> Result<Value, Failure> {
        let tab = match which {
            Some(which) => self.resolve_tab(which)?,
            None => self.tab(None)?,
        };
        self.call("close", json!({ "tab": tab }))?;
        if self.state.tab.as_deref() == Some(tab.as_str()) {
            self.state = State::default();
            self.save();
        }
        Ok(json!({ "closed": tab }))
    }

    fn resolve_tab(&mut self, which: &str) -> Result<String, Failure> {
        if which.contains('-') {
            return Ok(which.to_owned());
        }
        let number: usize = which.parse().map_err(|_| {
            Failure::new(USAGE, "usage", "Name a tab by its number in sid tab list.")
        })?;
        let tabs = self.call("tabs", json!({}))?;
        tabs.as_array()
            .and_then(|list| list.get(number.checked_sub(1)?))
            .and_then(|tab| tab["tab"].as_str())
            .map(str::to_owned)
            .ok_or_else(|| Failure::new(TARGET, "target", format!("No tab {number}.")))
    }

    /// Maps the tab's controls (those on screen, or `all`) and keeps the map.
    pub(crate) fn map(&mut self, all: bool, tab: Option<&str>) -> Result<Vec<Element>, Failure> {
        let found = self.page("map", json!({ "all": all }), tab)?;
        let map: Vec<Element> = serde_json::from_value(found).unwrap_or_default();
        self.keep_map(&map);
        Ok(map)
    }

    pub(crate) fn find(&mut self, text: &str, tab: Option<&str>) -> Result<Vec<Element>, Failure> {
        let found = self.page("find", json!({ "text": text }), tab)?;
        let map: Vec<Element> = serde_json::from_value(found).unwrap_or_default();
        self.keep_map(&map);
        Ok(map)
    }

    fn keep_map(&mut self, map: &[Element]) {
        self.state.map = map.to_vec();
        self.save();
    }

    /// The selector of an element named by number, name or CSS.
    pub(crate) fn selector(
        &mut self,
        target: &Target,
        tab: Option<&str>,
    ) -> Result<String, Failure> {
        match target {
            Target::Css(selector) => Ok(selector.clone()),
            Target::Number(number) => self
                .state
                .map
                .iter()
                .find(|element| element.n == *number)
                .map(|element| element.selector.clone())
                .ok_or_else(|| {
                    Failure::new(
                        TARGET,
                        "target",
                        format!("No element {number} in the last map."),
                    )
                    .hint("Run sid map first, or name the element.")
                }),
            Target::Name(name) => {
                if let Some(element) = by_name(&self.state.map, name) {
                    return Ok(element.selector.clone());
                }
                let found = self.find(name, tab)?;
                match found.as_slice() {
                    [only] => Ok(only.selector.clone()),
                    [] => Err(Failure::new(
                        TARGET,
                        "target",
                        format!("Nothing called “{name}” on the page."),
                    )),
                    many => by_name(many, name)
                        .map(|element| element.selector.clone())
                        .ok_or_else(|| {
                            Failure::new(
                                TARGET,
                                "target",
                                format!(
                                    "{} elements match “{name}”: pick one by its number.",
                                    many.len()
                                ),
                            )
                        }),
                }
            }
        }
    }

    /// Waits until the page shows `text`, or its address holds `url`, or `ms` passed.
    pub(crate) fn wait(
        &mut self,
        text: Option<&str>,
        url: Option<&str>,
        limit: Duration,
        tab: Option<&str>,
    ) -> Result<Value, Failure> {
        let started = Instant::now();
        loop {
            let page = self.page("read", json!({}), tab)?;
            let shown = text.is_none_or(|text| {
                page["text"]
                    .as_str()
                    .is_some_and(|words| words.to_lowercase().contains(&text.to_lowercase()))
            });
            let at = url.is_none_or(|url| {
                page["url"]
                    .as_str()
                    .is_some_and(|address| address.contains(url))
            });
            if shown && at {
                return Ok(
                    json!({ "url": page["url"], "seconds": started.elapsed().as_secs_f32() }),
                );
            }
            if started.elapsed() >= limit {
                return Err(Failure::new(
                    TIMEOUT,
                    "timeout",
                    "The page did not get there in time.",
                ));
            }
            thread::sleep(Duration::from_millis(400));
        }
    }
}

/// The element whose name is `name`, or else the only one whose name holds it.
fn by_name<'a>(map: &'a [Element], name: &str) -> Option<&'a Element> {
    let wanted = name.trim().to_lowercase();
    if let Some(exact) = map
        .iter()
        .find(|element| element.name.to_lowercase() == wanted)
    {
        return Some(exact);
    }
    let mut holding = map
        .iter()
        .filter(|element| element.name.to_lowercase().contains(&wanted));
    match (holding.next(), holding.next()) {
        (Some(only), None) => Some(only),
        _ => None,
    }
}

/// A request's failure, told apart: an element that is not there is exit code 4.
fn classify(error: String) -> Failure {
    let target = [
        "The element",
        "No such",
        "Nothing called",
        "No tab",
        "Name an element",
        "The field",
    ]
    .iter()
    .any(|start| error.starts_with(start));
    if target {
        Failure::new(TARGET, "target", error)
    } else {
        Failure::new(FAILED, "failed", error)
    }
}

/// Where the `sid` command keeps its session between commands.
pub(crate) fn session_file(data: &Path) -> PathBuf {
    data.join("cli").join("session.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map() -> Vec<Element> {
        ["Sign in", "Sign up", "Search"]
            .iter()
            .enumerate()
            .map(|(index, name)| Element {
                n: index + 1,
                role: "button".into(),
                name: (*name).into(),
                selector: format!("#b{index}"),
            })
            .collect()
    }

    #[test]
    fn elements_are_named_by_number_name_or_css() {
        assert_eq!(Target::parse("2", false), Target::Number(2));
        assert_eq!(Target::parse("0", false), Target::Name("0".into()));
        assert_eq!(
            Target::parse("Sign in", false),
            Target::Name("Sign in".into())
        );
        assert_eq!(Target::parse("#login", true), Target::Css("#login".into()));
        let map = map();
        assert_eq!(by_name(&map, "sign in").unwrap().selector, "#b0");
        assert_eq!(by_name(&map, "sear").unwrap().selector, "#b2");
        // "Sign" is in two names: it names none.
        assert!(by_name(&map, "Sign").is_none());
    }

    #[test]
    fn a_session_keeps_its_tab_and_map_between_commands() {
        let folder = tempfile::tempdir().unwrap();
        let file = session_file(folder.path());
        let mut session = Session::new(folder.path().join("none.sock"), Some(file.clone()), "cli");
        session.state.tab = Some("3-12".into());
        session.keep_map(&map());
        let mut again = Session::new(folder.path().join("none.sock"), Some(file), "cli");
        assert_eq!(again.state, session.state);
        assert_eq!(again.selector(&Target::Number(3), None).unwrap(), "#b2");
        let missing = again.selector(&Target::Number(9), None).unwrap_err();
        assert_eq!(missing.code, TARGET);
        // No Sid listens here.
        assert_eq!(
            again.call("tabs", json!({})).unwrap_err().code,
            NOT_REACHABLE
        );
    }

    #[test]
    fn missing_elements_are_exit_code_4() {
        assert_eq!(
            classify("The element is not on the page.".into()).code,
            TARGET
        );
        assert_eq!(classify("Chromium drew no picture.".into()).code, FAILED);
    }
}
