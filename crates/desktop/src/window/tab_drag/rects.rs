use super::*;

/// Where the strips drew things in the last frame, which the drag finds its place by. Clones
/// share what they hold: the strips draw into one, and the window reads it.
#[derive(Clone, Default)]
pub(crate) struct TabRects {
    pub(super) tabs: Rc<RefCell<Vec<Placed>>>,
    pub(super) strip: Rc<Cell<Option<Bounds<Pixels>>>>,
    pub(super) viewport: Rc<Cell<Option<Bounds<Pixels>>>>,
    /// The tabs that are not pinned, in the order the sidebar's list shows them, when it was drawn.
    pub(super) listed: Rc<RefCell<Vec<TabId>>>,
    /// What scrolls the sidebar's list, when that is what `viewport` is the part of.
    pub(super) scroller: Rc<RefCell<Option<ScrollHandle>>>,
    /// The strip drawn is the one across the top of the window.
    pub(super) across: Rc<Cell<bool>>,
    /// The groups' heads: the sidebar's folders, the strip's labels.
    pub(super) groups: Rc<RefCell<Vec<PlacedGroup>>>,
}

impl TabRects {
    /// A frame is about to be drawn: what the last one said is out of date.
    pub(crate) fn begin_frame(&self) {
        self.tabs.borrow_mut().clear();
        self.strip.set(None);
        self.viewport.set(None);
        self.listed.borrow_mut().clear();
        *self.scroller.borrow_mut() = None;
        self.across.set(false);
        self.groups.borrow_mut().clear();
    }

    /// The part of a strip that scrolls is a list, which this scrolls: top to bottom.
    pub(crate) fn note_scroller(&self, scroll: &ScrollHandle) {
        *self.scroller.borrow_mut() = Some(scroll.clone());
    }

    /// The sidebar's list tells in what order it shows the tabs that are not pinned: it keeps
    /// the tabs of a group together, and the tabs not seen since a day ago under the others.
    pub(crate) fn note_listed(&self, ids: Vec<TabId>) {
        *self.listed.borrow_mut() = ids;
    }

    /// A part of a tab, as big as the tab, that tells where the tab was drawn. A tab that is
    /// scrolled out of its list is nowhere to drop on, and is not told.
    pub(crate) fn tab(&self, id: TabId, axis: Axis) -> AnyElement {
        let tabs = self.tabs.clone();
        canvas(
            move |bounds, window, _| {
                let seen = bounds.intersect(&window.content_mask().bounds);
                if seen.size.width > px(0.) && seen.size.height > px(0.) {
                    tabs.borrow_mut().push(Placed { id, bounds, axis });
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full()
        .into_any_element()
    }

    /// A part of a group's head, as big as the head, that tells where it was drawn: tabs dragged onto
    /// it go into the group.
    pub(crate) fn group(&self, name: &str) -> AnyElement {
        let (groups, name) = (self.groups.clone(), name.to_owned());
        canvas(
            move |bounds, window, _| {
                let seen = bounds.intersect(&window.content_mask().bounds);
                if seen.size.width > px(0.) && seen.size.height > px(0.) {
                    groups.borrow_mut().push(PlacedGroup {
                        name: name.clone(),
                        bounds,
                    });
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full()
        .into_any_element()
    }

    /// A part of a strip, to be made as big as the strip: tabs dragged near it are dropped into it.
    pub(crate) fn strip(&self) -> Canvas<()> {
        let strip = self.strip.clone();
        canvas(move |bounds, _, _| strip.set(Some(bounds)), |_, _, _, _| {})
    }

    /// The same for the strip across the top of the window, from which a tab is taken out sooner.
    pub(crate) fn strip_across(&self) -> Canvas<()> {
        let (strip, across) = (self.strip.clone(), self.across.clone());
        canvas(
            move |bounds, _, _| {
                strip.set(Some(bounds));
                across.set(true);
            },
            |_, _, _, _| {},
        )
    }

    /// A part of a strip, to be made as big as the part that scrolls: a tab held at its ends
    /// scrolls it.
    pub(crate) fn viewport(&self) -> Canvas<()> {
        let viewport = self.viewport.clone();
        canvas(
            move |bounds, _, _| viewport.set(Some(bounds)),
            |_, _, _, _| {},
        )
    }

    pub(super) fn placed(&self) -> Vec<Placed> {
        self.tabs.borrow().clone()
    }

    pub(super) fn group_heads(&self) -> Vec<PlacedGroup> {
        self.groups.borrow().clone()
    }
}
