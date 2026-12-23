//! Prints a web page of the chat's files as a PDF, in the browser itself: the window opens it out of sight at an address made up
//! for it (`engine_cef::Paper`), where its folder answers and nothing else, and prints it once all that it shows is there.

use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, RecvTimeoutError, Sender},
    },
    time::{Duration, Instant},
};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use engine_cef::{PageReply, PageRequest, Paper};
use serde_json::Value;

use super::super::{Event, site_pages::OPENING};

/// How long the window may take to open the page.
const OPEN_WAIT: Duration = Duration::from_secs(30);
/// How long the page may take to have all that it shows: it comes from this computer.
const REST_WAIT: Duration = Duration::from_secs(20);
/// How long one question about the page may take.
const ASK_WAIT: Duration = Duration::from_secs(10);
/// How long the browser may take to lay the page out on paper and draw it.
const PRINT_WAIT: Duration = Duration::from_secs(90);
/// How often it is asked again.
const LOOK: Duration = Duration::from_millis(40);

const AT_REST: &str = include_str!("at_rest.js");

/// Prints the page kept at `page` to `pdf`. Gives what it names that could not be drawn.
pub(super) fn print(
    page: &Path,
    pdf: &Path,
    events: &Sender<Event>,
    stopped: &Arc<AtomicBool>,
) -> Result<Vec<String>, String> {
    let paper =
        Paper::lay(page).map_err(|error| format!("The page could not be opened: {error}"))?;
    let sheet = Sheet {
        address: paper.address(),
        events,
        stopped,
    };
    let (printed, missing) = sheet.printed()?;
    std::fs::write(pdf, printed).map_err(|error| format!("The PDF could not be kept: {error}"))?;
    Ok(missing)
}

/// The page out of sight. The window closes it when this value goes.
struct Sheet<'a> {
    address: String,
    events: &'a Sender<Event>,
    stopped: &'a AtomicBool,
}

impl Sheet<'_> {
    fn printed(&self) -> Result<(Vec<u8>, Vec<String>), String> {
        let frame = self.opened()?;
        // What the page keeps for paper alone, its letters and pictures among it, is loaded before it is waited for.
        self.ask(PageRequest::AsPrinted, ASK_WAIT)?;
        let world = self.ask(PageRequest::World(frame), ASK_WAIT)?;
        let world = world["executionContextId"]
            .as_i64()
            .ok_or("The page to be printed could not be read.")?;
        let missing = self.at_rest(world)?;
        let printed = self.ask(PageRequest::Print, PRINT_WAIT)?;
        let printed = printed["data"]
            .as_str()
            .and_then(|data| STANDARD.decode(data).ok());
        let printed = printed.filter(|printed| printed.starts_with(b"%PDF"));
        Ok((printed.ok_or("The browser printed nothing.")?, missing))
    }

    /// Waits for the window to have the page open. Gives its frame.
    fn opened(&self) -> Result<String, String> {
        let end = Instant::now() + OPEN_WAIT;
        loop {
            match self.ask(PageRequest::Frame, ASK_WAIT) {
                Ok(tree) => {
                    let frame = &tree["frameTree"]["frame"];
                    if frame["unreachableUrl"].is_string() {
                        return Err("The page to be printed could not be opened.".into());
                    }
                    if frame["url"].as_str() == Some(&self.address)
                        && let Some(id) = frame["id"].as_str()
                    {
                        return Ok(id.to_owned());
                    }
                }
                Err(why) if why == OPENING => {}
                Err(why) => return Err(why),
            }
            self.wait(end, "The page to be printed did not open in time.")?;
        }
    }

    /// Waits until the page has all that it shows, twice in a row: the pictures behind its words come a moment after it is
    /// shown as it prints, and nothing tells of them. Gives what it names and did not get.
    fn at_rest(&self, world: i64) -> Result<Vec<String>, String> {
        let end = Instant::now() + REST_WAIT;
        let mut rested = false;
        loop {
            let asked = PageRequest::Function {
                world,
                source: AT_REST.to_owned(),
                argument: Value::Null,
            };
            let answer = self.ask(asked, ASK_WAIT)?;
            if !answer["exceptionDetails"].is_null() {
                return Err("The page to be printed could not be read.".into());
            }
            let named = answer.pointer("/result/value").and_then(Value::as_array);
            if let Some(names) = named.filter(|_| rested) {
                return Ok(names
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect());
            }
            rested = named.is_some();
            self.wait(
                end,
                "The page to be printed never had all of its pictures and letters.",
            )?;
        }
    }

    fn wait(&self, end: Instant, late: &str) -> Result<(), String> {
        if Instant::now() >= end {
            return Err(late.into());
        }
        std::thread::sleep(LOOK);
        Ok(())
    }

    fn ask(&self, request: PageRequest, wait: Duration) -> PageReply {
        let (reply, answer) = mpsc::channel();
        let site = (self.address.clone(), String::new());
        self.events
            .send(Event::SitePage(site, request, reply))
            .map_err(|_| "The browser window closed.")?;
        let end = Instant::now() + wait;
        loop {
            if self.stopped.load(Ordering::Relaxed) {
                return Err("It was stopped.".into());
            }
            match answer.recv_timeout(LOOK) {
                Ok(answer) => return answer,
                Err(RecvTimeoutError::Timeout) if Instant::now() < end => {}
                Err(_) => {
                    return Err("The browser did not answer about the page to be printed.".into());
                }
            }
        }
    }
}

impl Drop for Sheet<'_> {
    fn drop(&mut self) {
        let _ = self
            .events
            .send(Event::LeavePage(std::mem::take(&mut self.address)));
    }
}

#[cfg(test)]
#[path = "tests/print.rs"]
mod tests;
