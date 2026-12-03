use browser_core::{EngineEvent, PageMenu, navigation_address};
use cef::{
    Browser, CefString, ContextMenuHandler, ContextMenuParams, Frame, ImplContextMenuHandler,
    ImplContextMenuParams as _, ImplMenuModel as _, MenuModel, WrapContextMenuHandler, rc::Rc as _,
    wrap_context_menu_handler,
};

use super::Events;

pub(super) fn new(events: Events) -> ContextMenuHandler {
    Menu::new(events)
}

wrap_context_menu_handler! {
    struct Menu { events: Events }
    impl ContextMenuHandler {
        fn on_before_context_menu(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            params: Option<&mut ContextMenuParams>,
            model: Option<&mut MenuModel>,
        ) {
            let (Some(params), Some(model)) = (params, model) else { return };
            let menu = PageMenu {
                x: params.xcoord(),
                y: params.ycoord(),
                link: navigation_address(&CefString::from(&params.link_url()).to_string()),
                has_selection: !CefString::from(&params.selection_text()).to_string().is_empty(),
                editable: params.is_editable() != 0,
            };
            model.clear();
            self.events.send(EngineEvent::PageMenu(self.events.id, menu));
        }
    }
}
