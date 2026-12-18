//! Names for the elements a person acts on, by which the tests find them where they were drawn
//! (`gpui::VisualTestContext::debug_bounds`). The bounds gpui keeps for a name stay after its element is gone, so the
//! tests also ask here which names the last frame has. Outside the tests a name costs nothing: it is never made.

use gpui::InteractiveElement;

#[cfg(test)]
thread_local! {
    static DRAWN: std::cell::RefCell<std::collections::HashSet<String>> = Default::default();
}

/// A frame begins: nothing of it is drawn yet.
#[cfg(test)]
pub(crate) fn begin() {
    DRAWN.with(|drawn| drawn.borrow_mut().clear());
}

/// Whether the last frame has an element of this name.
#[cfg(test)]
pub(crate) fn has(name: &str) -> bool {
    DRAWN.with(|drawn| drawn.borrow().contains(name))
}

pub(crate) trait Named: InteractiveElement + Sized {
    /// Names the element for the tests.
    fn named(self, name: impl FnOnce() -> String) -> Self {
        #[cfg(test)]
        {
            let name = name();
            DRAWN.with(|drawn| drawn.borrow_mut().insert(name.clone()));
            self.debug_selector(move || name)
        }
        #[cfg(not(test))]
        {
            self.debug_selector(name)
        }
    }
}

impl<E: InteractiveElement> Named for E {}
