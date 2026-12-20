//! The Dock's menu on AppKit's side: Sid answers `applicationDockMenu:` on GPUI's application
//! delegate with a menu of its own, made from the latest lines each time the Dock asks. GPUI's
//! own Dock menu has neither a check beside a line nor a section's heading, which Chrome's has.
#![allow(deprecated, unexpected_cfgs)]

use std::{cell::RefCell, sync::OnceLock};

use cocoa::{
    appkit::{NSMenu, NSMenuItem},
    base::{BOOL, NO, YES, id, nil},
    foundation::NSString,
};
use objc::{
    class,
    declare::ClassDecl,
    msg_send,
    rc::StrongPtr,
    runtime::{self, Class, Imp, Object, Sel},
    sel, sel_impl,
};

use super::{Command, Line};

/// `NSControlStateValueOn`: the check beside the window worked in last.
const STATE_ON: isize = 1;

#[derive(Default)]
struct Native {
    /// The lines of the next menu, kept up to date by the engine loop.
    lines: Vec<Line>,
    /// The commands of the menu given to the Dock last, by their line's tag less one.
    shown: Vec<Command>,
    /// What the person chose, not yet carried out.
    chosen: Vec<Command>,
    /// The menu given to the Dock last, and the target of its lines: AppKit keeps neither.
    menu: Option<StrongPtr>,
    target: Option<StrongPtr>,
}

thread_local! {
    // AppKit asks for the menu and sends its choices on the main thread, where the engine loop
    // runs too.
    static NATIVE: RefCell<Native> = RefCell::new(Native::default());
}

/// Puts Sid's answer to `applicationDockMenu:` in place of GPUI's.
pub(super) fn install() -> Result<(), String> {
    let delegate = Class::get("GPUIApplicationDelegate")
        .ok_or("GPUI did not register its AppKit application delegate")?;
    // SAFETY: The function matches `- (NSMenu *)applicationDockMenu:(NSApplication *)sender`.
    let answer =
        unsafe { std::mem::transmute::<extern "C" fn(&Object, Sel, id) -> id, Imp>(dock_menu) };
    // SAFETY: The class is GPUI's, registered when its platform started, before Sid's code runs.
    // GPUI declares the method on the class itself, so its implementation is the one replaced.
    unsafe {
        let method = runtime::class_getInstanceMethod(delegate, sel!(applicationDockMenu:));
        if method.is_null() {
            let added = runtime::class_addMethod(
                std::ptr::from_ref(delegate).cast_mut(),
                sel!(applicationDockMenu:),
                answer,
                c"@@:@".as_ptr(),
            );
            if added == NO {
                return Err("AppKit did not take Sid's Dock menu".into());
            }
        } else {
            runtime::method_setImplementation(method.cast_mut(), answer);
        }
    }
    Ok(())
}

/// The lines the menu is made of from now on.
pub(super) fn set_lines(lines: Vec<Line>) {
    NATIVE.with(|native| {
        if let Ok(mut native) = native.try_borrow_mut() {
            native.lines = lines;
        }
    });
}

/// What the person chose since the last look.
pub(super) fn take_chosen() -> Vec<Command> {
    NATIVE.with(|native| {
        native
            .try_borrow_mut()
            .map(|mut native| std::mem::take(&mut native.chosen))
            .unwrap_or_default()
    })
}

extern "C" fn dock_menu(_: &Object, _: Sel, _: id) -> id {
    let Some((lines, target)) = NATIVE.with(|native| {
        let mut native = native.try_borrow_mut().ok()?;
        // SAFETY: A plain NSObject of Sid's class, made on the main thread.
        let target = native
            .target
            .get_or_insert_with(|| unsafe { StrongPtr::new(msg_send![target_class(), new]) })
            .clone();
        Some((native.lines.clone(), target))
    }) else {
        return nil;
    };
    // SAFETY: AppKit asks on the main thread; every object made here is owned until handed over.
    let (menu, shown) = unsafe { make_menu(&lines, *target) };
    let answer = *menu;
    NATIVE.with(|native| {
        if let Ok(mut native) = native.try_borrow_mut() {
            native.shown = shown;
            native.menu = Some(menu);
        }
    });
    answer
}

/// The menu of `lines`, whose lines send `chooseSidDockItem:` to `target`, and the commands of
/// its lines by their tag less one.
unsafe fn make_menu(lines: &[Line], target: id) -> (StrongPtr, Vec<Command>) {
    // SAFETY: See the caller; each object made with alloc is owned by a StrongPtr.
    unsafe {
        let menu = StrongPtr::new(NSMenu::alloc(nil).initWithTitle_(*ns_string("")));
        // Each line says itself whether it can be chosen: a heading cannot.
        let _: () = msg_send![*menu, setAutoenablesItems: NO];
        let mut shown = Vec::new();
        for line in lines {
            match line {
                Line::Separator => (*menu).addItem_(NSMenuItem::separatorItem(nil)),
                Line::Header(title) => (*menu).addItem_(*heading(title)),
                Line::Item {
                    label,
                    command,
                    checked,
                } => {
                    shown.push(*command);
                    let item =
                        StrongPtr::new(NSMenuItem::alloc(nil).initWithTitle_action_keyEquivalent_(
                            *ns_string(label),
                            sel!(chooseSidDockItem:),
                            *ns_string(""),
                        ));
                    let _: () = msg_send![*item, setTarget: target];
                    let _: () = msg_send![*item, setTag: shown.len() as isize];
                    if *checked {
                        let _: () = msg_send![*item, setState: STATE_ON];
                    }
                    (*menu).addItem_(*item);
                }
            }
        }
        (menu, shown)
    }
}

/// A section's heading: the system's own on macOS 14 and later, as Chrome's "Profiles" is, else a
/// line that cannot be chosen.
unsafe fn heading(title: &str) -> StrongPtr {
    // SAFETY: The class method is asked for before it is sent; the item it gives is retained.
    unsafe {
        let title = ns_string(title);
        let system: BOOL = msg_send![
            class!(NSMenuItem),
            respondsToSelector: sel!(sectionHeaderWithTitle:)
        ];
        if system == YES {
            let item: id = msg_send![class!(NSMenuItem), sectionHeaderWithTitle: *title];
            return StrongPtr::retain(item);
        }
        let item = StrongPtr::new(NSMenuItem::alloc(nil).initWithTitle_action_keyEquivalent_(
            *title,
            sel!(chooseSidDockItem:),
            *ns_string(""),
        ));
        let _: () = msg_send![*item, setEnabled: NO];
        item
    }
}

unsafe fn ns_string(text: &str) -> StrongPtr {
    // SAFETY: NSString copies the text and the result is owned.
    unsafe { StrongPtr::new(NSString::alloc(nil).init_str(text)) }
}

fn target_class() -> &'static Class {
    static CLASS: OnceLock<&Class> = OnceLock::new();
    CLASS.get_or_init(|| {
        let mut class = ClassDecl::new("SidDockMenuTarget", class!(NSObject))
            .expect("Sid registers its Dock menu target once");
        // SAFETY: The action selector receives one NSMenuItem pointer.
        unsafe {
            class.add_method(
                sel!(chooseSidDockItem:),
                choose as extern "C" fn(&Object, Sel, id),
            );
        }
        class.register()
    })
}

extern "C" fn choose(_: &Object, _: Sel, item: id) {
    // SAFETY: AppKit sends the chosen item, whose tag was given when the menu was made.
    let tag: isize = unsafe { msg_send![item, tag] };
    NATIVE.with(|native| {
        let Ok(mut native) = native.try_borrow_mut() else {
            return;
        };
        let command = usize::try_from(tag)
            .ok()
            .and_then(|tag| tag.checked_sub(1))
            .and_then(|index| native.shown.get(index).copied());
        if let Some(command) = command {
            native.chosen.push(command);
        }
    });
}
