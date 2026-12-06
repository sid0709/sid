//! A window that is a web app's keeps its page on the app's origin.

use super::Engine;

impl Engine {
    /// Makes this window's pages stay on `origin` (`https://example.com`): a link the person
    /// follows to another origin is reported as a link to open (`EngineEvent::OpenLink`) instead
    /// of being followed. Affects pages made after the call, which is all of them in a window
    /// that is told before it shows a page. `None` is a window of the browser, as every other.
    pub fn set_app_scope(&mut self, origin: Option<String>) {
        self.app_scope = origin;
    }
}
