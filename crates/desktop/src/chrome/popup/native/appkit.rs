#![allow(deprecated, unexpected_cfgs)]

use std::sync::OnceLock;

use cocoa::{
    appkit::{NSEventModifierFlags, NSMenu, NSMenuItem},
    base::{NO, YES, id, nil},
    foundation::{NSPoint, NSRect, NSString},
};
use gpui::{Pixels, Point, Window};
use objc::{
    class,
    declare::ClassDecl,
    msg_send,
    rc::StrongPtr,
    runtime::{BOOL, Class, Object, Sel},
    sel, sel_impl,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use super::{Action, Entry, Item, Shortcut};

pub(super) struct Anchor {
    view: StrongPtr,
    point: Point<Pixels>,
}

impl Anchor {
    pub(super) fn new(window: &Window, point: Point<Pixels>) -> Option<Self> {
        let RawWindowHandle::AppKit(handle) = HasWindowHandle::window_handle(window).ok()?.as_raw()
        else {
            return None;
        };
        // SAFETY: GPUI owns this NSView on the main thread. Retain it until tracking finishes.
        let view = unsafe { StrongPtr::retain(handle.ns_view.as_ptr().cast()) };
        Some(Self { view, point })
    }

    pub(super) fn show(self, entries: Vec<Entry>) -> Option<Action> {
        let mut actions = Vec::new();
        // SAFETY: This runs on GPUI's main-thread executor. The view and action target are
        // retained until AppKit exits tracking, and the menu retains its items and submenus.
        unsafe {
            let view = *self.view;
            let window: id = msg_send![view, window];
            let visible: BOOL = msg_send![window, isVisible];
            if visible == NO {
                return None;
            }
            let target = StrongPtr::new(msg_send![target_class(), new]);
            let menu = menu("", entries, *target, &mut actions);
            let bounds: NSRect = msg_send![view, bounds];
            let flipped: BOOL = msg_send![view, isFlipped];
            let top = self.point.y.to_f64();
            let y = if flipped == YES {
                top
            } else {
                bounds.size.height - top
            };
            let location =
                NSPoint::new(bounds.origin.x + self.point.x.to_f64(), bounds.origin.y + y);
            let _: BOOL =
                msg_send![*menu, popUpMenuPositioningItem: nil atLocation: location inView: view];
            let index = *(*target).as_ref()?.get_ivar::<usize>("selection");
            actions.get_mut(index.checked_sub(1)?)?.take()
        }
    }
}

unsafe fn menu(
    title: &str,
    entries: Vec<Entry>,
    target: id,
    actions: &mut Vec<Option<Action>>,
) -> StrongPtr {
    // SAFETY: All AppKit objects are created on the main thread. The caller retains the target.
    unsafe {
        let title = ns_string(title);
        let menu = StrongPtr::new(NSMenu::alloc(nil).initWithTitle_(*title));
        (*menu).setAutoenablesItems(NO);
        let _: () = msg_send![*menu, setAllowsContextMenuPlugIns: NO];
        for entry in entries {
            match entry {
                Entry::Separator => (*menu).addItem_(NSMenuItem::separatorItem(nil)),
                Entry::Submenu(title, children) => {
                    let title = crate::locale::t(title);
                    let item = add_item(*menu, title, target, &Shortcut::default());
                    let submenu = self::menu(title, children, target, actions);
                    item.setSubmenu_(*submenu);
                }
                Entry::Item(Item {
                    title,
                    action,
                    shortcut,
                    enabled,
                    checked,
                    ..
                }) => {
                    let item = add_item(*menu, &title, target, &shortcut);
                    actions.push(action);
                    // Tag zero means no command was chosen.
                    let _: () = msg_send![item, setTag: actions.len() as isize];
                    let _: () = msg_send![item, setEnabled: if enabled { YES } else { NO }];
                    let _: () = msg_send![item, setState: isize::from(checked)];
                }
            }
        }
        menu
    }
}

unsafe fn add_item(menu: id, title: &str, target: id, shortcut: &Shortcut) -> id {
    // SAFETY: The menu retains the new item, and the target lives through AppKit tracking.
    unsafe {
        let title = ns_string(title);
        let key = ns_string(shortcut.key);
        let item = menu.addItemWithTitle_action_keyEquivalent(*title, sel!(selectMenuItem:), *key);
        item.setTarget_(target);
        let mut mask = NSEventModifierFlags::empty();
        mask.set(NSEventModifierFlags::NSCommandKeyMask, shortcut.command);
        mask.set(NSEventModifierFlags::NSShiftKeyMask, shortcut.shift);
        mask.set(NSEventModifierFlags::NSAlternateKeyMask, shortcut.option);
        item.setKeyEquivalentModifierMask_(mask);
        item
    }
}

unsafe fn ns_string(value: &str) -> StrongPtr {
    // SAFETY: NSString copies the given UTF-8 bytes during initialization.
    unsafe { StrongPtr::new(NSString::alloc(nil).init_str(value)) }
}

fn target_class() -> &'static Class {
    static CLASS: OnceLock<&Class> = OnceLock::new();
    CLASS.get_or_init(|| {
        let mut class = ClassDecl::new("SidContextMenuTarget", class!(NSObject))
            .expect("Sid registers its context menu target class once");
        class.add_ivar::<usize>("selection");
        // SAFETY: This method accepts one NSMenuItem*, as specified by the action selector.
        unsafe {
            class.add_method(
                sel!(selectMenuItem:),
                select as extern "C" fn(&mut Object, Sel, id),
            );
        }
        class.register()
    })
}

extern "C" fn select(target: &mut Object, _: Sel, item: id) {
    // SAFETY: AppKit sends the current menu item to our retained target on the main thread.
    unsafe {
        let tag: isize = msg_send![item, tag];
        target.set_ivar("selection", tag as usize);
    }
}
