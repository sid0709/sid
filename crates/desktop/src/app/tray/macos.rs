#![allow(deprecated, unexpected_cfgs)]

use std::sync::OnceLock;

use cocoa::{
    appkit::{NSMenu, NSMenuItem, NSSquareStatusItemLength, NSStatusBar, NSStatusItem},
    base::{YES, id, nil},
    foundation::NSString,
};
use objc::{
    class,
    declare::ClassDecl,
    msg_send,
    rc::StrongPtr,
    runtime::{Class, Object, Sel},
    sel, sel_impl,
};

use super::Line;

const ICON: &[u8] = include_bytes!("../../../../../assets/icon/TrayIcon.svg");

/// Owns the main-thread status item and keeps the weak menu action target alive.
pub(super) struct Tray {
    item: StrongPtr,
    target: StrongPtr,
}

impl Tray {
    pub(super) fn new(lines: &[Line]) -> Result<Self, String> {
        // SAFETY: GPUI creates, polls and removes this item on the AppKit main thread.
        unsafe {
            let data: id =
                msg_send![class!(NSData), dataWithBytes: ICON.as_ptr() length: ICON.len()];
            let allocated: id = msg_send![class!(NSImage), alloc];
            let image = StrongPtr::new(msg_send![allocated, initWithData: data]);
            if (*image).is_null() {
                return Err("The Sid menu bar icon could not be read.".into());
            }
            let _: () = msg_send![*image, setTemplate: YES];

            let bar = NSStatusBar::systemStatusBar(nil);
            let item = StrongPtr::retain(bar.statusItemWithLength_(NSSquareStatusItemLength));
            if (*item).is_null() {
                return Err("AppKit did not create a status item.".into());
            }
            let target = StrongPtr::new(msg_send![target_class(), new]);
            let tray = Self { item, target };
            let button = (*tray.item).button();
            if button.is_null() {
                return Err("AppKit did not create a status item button.".into());
            }
            let title = ns_string("Sid");
            let _: () = msg_send![button, setImage: *image];
            let _: () = msg_send![button, setToolTip: *title];
            let _: () = msg_send![button, setAccessibilityLabel: *title];

            let menu = StrongPtr::new(NSMenu::alloc(nil).initWithTitle_(*title));
            let key = ns_string("");
            for line in lines {
                match line {
                    Line::Separator => (*menu).addItem_(NSMenuItem::separatorItem(nil)),
                    Line::Item { id, label, .. } => {
                        let label = ns_string(label);
                        let entry = (*menu).addItemWithTitle_action_keyEquivalent(
                            *label,
                            sel!(selectSidTrayItem:),
                            *key,
                        );
                        entry.setTarget_(*tray.target);
                        let _: () = msg_send![entry, setTag: *id as isize];
                    }
                }
            }
            (*tray.item).setMenu_(*menu);
            Ok(tray)
        }
    }

    pub(super) fn take_selection(&self) -> Option<u32> {
        // SAFETY: This and the action callback run on the same main thread. The ivar is a u32.
        unsafe {
            let target = &mut **self.target;
            let selection = *target.get_ivar::<u32>("selection");
            target.set_ivar("selection", 0_u32);
            (selection != 0).then_some(selection)
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        // SAFETY: Detach the status item before releasing the action target.
        unsafe {
            (*self.item).setMenu_(nil);
            NSStatusBar::systemStatusBar(nil).removeStatusItem_(*self.item);
        }
    }
}

unsafe fn ns_string(text: &str) -> StrongPtr {
    // SAFETY: NSString copies the text and the result is owned.
    unsafe { StrongPtr::new(NSString::alloc(nil).init_str(text)) }
}

fn target_class() -> &'static Class {
    static CLASS: OnceLock<&Class> = OnceLock::new();
    CLASS.get_or_init(|| {
        let mut class = ClassDecl::new("SidTrayMenuTarget", class!(NSObject))
            .expect("Sid registers its tray target once");
        class.add_ivar::<u32>("selection");
        // SAFETY: The action selector receives one NSMenuItem pointer.
        unsafe {
            class.add_method(
                sel!(selectSidTrayItem:),
                select as extern "C" fn(&mut Object, Sel, id),
            );
        }
        class.register()
    })
}

extern "C" fn select(target: &mut Object, _: Sel, item: id) {
    // SAFETY: AppKit sends the selected item, whose tag was assigned when the menu was built.
    unsafe {
        let tag: isize = msg_send![item, tag];
        target.set_ivar("selection", tag as u32);
    }
}
