//! The run's browser as the harness's question loop drives it (`sid_harness::conduct::RunBrowser`,
//! docs/agent-core.md H2.4.4). The step itself is `actions/port.rs`; these are what the loop does
//! around a step, on the methods the browser had for it.

use std::time::Duration;

use sid_harness::{conduct::RunBrowser, mission::Told, ports::Error};

use super::{Event, TabBrowser};

impl RunBrowser for TabBrowser {
    fn tell(&self, told: Told) {
        self.event(Event::Told(told));
    }

    fn check(&self) -> Result<(), String> {
        TabBrowser::check(self)
    }

    fn wait(&self, duration: Duration) -> Result<(), String> {
        TabBrowser::wait(self, duration)
    }

    fn open(&mut self, url: &str) -> Result<(), Error> {
        TabBrowser::open(self, url)
    }

    fn shows(&self, url: &str) -> bool {
        TabBrowser::shows(self, url)
    }

    fn hide_cursor(&self) {
        TabBrowser::hide_cursor(self);
    }

    fn release_pickers(&mut self) {
        TabBrowser::release_pickers(self);
    }

    fn keep_secret(&self, key: &str, value: &str) {
        TabBrowser::keep_secret(self, key, value);
    }

    fn focus_survey(&mut self, focus: Vec<f64>) {
        self.look.focus_survey(focus);
    }
}
