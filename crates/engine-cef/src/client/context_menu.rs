use browser_core::{EngineEvent, PageMenu, navigation_address};
use cef::{
    Browser, CefString, CefStringList, ContextMenuHandler, ContextMenuParams, Frame,
    ImplContextMenuHandler, ImplContextMenuParams as _, ImplFrame as _, ImplMenuModel as _,
    MenuModel, WrapContextMenuHandler, rc::Rc as _, wrap_context_menu_handler,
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
            frame: Option<&mut Frame>,
            params: Option<&mut ContextMenuParams>,
            model: Option<&mut MenuModel>,
        ) {
            let (Some(params), Some(model)) = (params, model) else { return };
            let selection = CefString::from(&params.selection_text()).to_string();
            let flags = *params.edit_state_flags().as_ref();
            use cef::sys::cef_context_menu_edit_state_flags_t as Edit;
            let has_flag = |flag| (flags & flag) != Edit::CM_EDITFLAG_NONE;
            let misspelled = CefString::from(&params.misspelled_word()).to_string();
            let mut suggestions = CefStringList::new();
            if !misspelled.is_empty() {
                params.dictionary_suggestions(Some(&mut suggestions));
            }
            let menu = PageMenu {
                x: params.xcoord(),
                y: params.ycoord(),
                link: navigation_address(&CefString::from(&params.link_url()).to_string()),
                has_selection: !selection.is_empty(),
                selection,
                image: (params.media_type() == cef::ContextMenuMediaType::IMAGE)
                    .then(|| navigation_address(&CefString::from(&params.source_url()).to_string()))
                    .flatten(),
                frame: frame.map(|frame| CefString::from(&frame.identifier()).to_string()).unwrap_or_default(),
                can_cut: has_flag(Edit::CM_EDITFLAG_CAN_CUT),
                can_copy: has_flag(Edit::CM_EDITFLAG_CAN_COPY),
                can_paste: has_flag(Edit::CM_EDITFLAG_CAN_PASTE),
                can_select_all: has_flag(Edit::CM_EDITFLAG_CAN_SELECT_ALL),
                editable: params.is_editable() != 0,
                misspelled,
                suggestions: suggestions.into_iter().take(5).collect(),
            };
            model.clear();
            self.events.send(EngineEvent::PageMenu(self.events.id(), menu));
        }
    }
}
