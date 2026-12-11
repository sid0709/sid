use browser_core::{EngineEvent, PageMedia, PageMenu, navigation_address};
use cef::{
    Browser, CefString, CefStringList, ContextMenuHandler, ContextMenuParams, Frame,
    ImplContextMenuHandler, ImplContextMenuParams as _, ImplFrame as _, ImplMenuModel as _,
    MenuModel, RunContextMenuCallback, WrapContextMenuHandler, rc::Rc as _,
    wrap_context_menu_handler,
};

use super::Events;

mod items;

pub(crate) use items::is_extension_command;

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
                media: media(params),
                // Chromium's own entries go, as they always did (Sid draws its own menu); the
                // entries extensions added stay in the model and in `extensions`.
                extensions: items::carry_extension_items(model),
            };
            crate::diagnostics::line(
                "menu",
                &format!(
                    "Chromium made a page menu: {} entries of extensions kept, link {}, selection {}",
                    menu.extensions.len(),
                    menu.link.is_some(),
                    menu.has_selection
                ),
            );
            self.events.send(EngineEvent::PageMenu(self.events.id(), menu));
        }

        // Called when the model still holds something: the extensions' entries. Sid shows them in
        // its own menu and Chromium waits for the callback, which `Events` keeps for the entry
        // the person picks (`Engine::run_page_menu_command`) or for the menu's end.
        fn run_context_menu(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _params: Option<&mut ContextMenuParams>,
            model: Option<&mut MenuModel>,
            callback: Option<&mut RunContextMenuCallback>,
        ) -> i32 {
            let (Some(model), Some(callback)) = (model, callback) else { return 0 };
            if model.count() == 0 {
                return 0;
            }
            crate::diagnostics::line("menu", "Chromium waits for an entry of an extension");
            self.events.hold_menu(callback.clone());
            1
        }
    }
}

/// The video or audio the menu was opened on, with what its controls allow.
fn media(params: &ContextMenuParams) -> Option<PageMedia> {
    let video = match params.media_type() {
        cef::ContextMenuMediaType::VIDEO => true,
        cef::ContextMenuMediaType::AUDIO => false,
        _ => return None,
    };
    let flags = *params.media_state_flags().as_ref();
    use cef::sys::cef_context_menu_media_state_flags_t as Media;
    let has = |flag| (flags & flag) != Media::CM_MEDIAFLAG_NONE;
    if has(Media::CM_MEDIAFLAG_IN_ERROR) {
        return None;
    }
    Some(PageMedia {
        video,
        source: navigation_address(&CefString::from(&params.source_url()).to_string())
            .filter(|address| address.starts_with("http")),
        paused: has(Media::CM_MEDIAFLAG_PAUSED),
        muted: has(Media::CM_MEDIAFLAG_MUTED),
        looping: has(Media::CM_MEDIAFLAG_LOOP),
        controls: has(Media::CM_MEDIAFLAG_CONTROLS),
        can_loop: has(Media::CM_MEDIAFLAG_CAN_LOOP),
        can_toggle_controls: has(Media::CM_MEDIAFLAG_CAN_TOGGLE_CONTROLS),
        has_audio: has(Media::CM_MEDIAFLAG_HAS_AUDIO),
        can_picture_in_picture: has(Media::CM_MEDIAFLAG_CAN_PICTURE_IN_PICTURE),
        in_picture_in_picture: has(Media::CM_MEDIAFLAG_PICTURE_IN_PICTURE),
    })
}
