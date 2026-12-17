//! Stand-ins for Chromium's checker class, registered with the Objective-C runtime: one whose
//! `+sharedOcclusionChecker` gives the address of the variable holding the checker, as Chromium's
//! does (`^@16@0:8` in CEF 158), one that gives the checker itself, and one that has made none.

use std::sync::atomic::{AtomicPtr, Ordering};

use cocoa::{
    base::{id, nil},
    foundation::NSString,
};
use objc::{
    Encode, Encoding, class,
    declare::{ClassDecl, MethodImplementation},
    msg_send,
    runtime::{Class, Object, Sel},
    sel, sel_impl,
};

use super::stop;

/// The address of an object variable: `WebContentsOcclusionCheckerMac* __strong*`, encoded `^@`.
#[repr(transparent)]
struct Variable(*mut id);

// SAFETY: A pointer, as the encoding says.
unsafe impl Encode for Variable {
    fn encode() -> Encoding {
        // SAFETY: A well-formed type encoding.
        unsafe { Encoding::from_str("^@") }
    }
}

static HELD: AtomicPtr<Object> = AtomicPtr::new(std::ptr::null_mut());
static ITSELF: AtomicPtr<Object> = AtomicPtr::new(std::ptr::null_mut());
static NONE_MADE: AtomicPtr<Object> = AtomicPtr::new(std::ptr::null_mut());

extern "C" fn variable_of_held(_: &Class, _: Sel) -> Variable {
    Variable(HELD.as_ptr())
}

extern "C" fn checker_itself(_: &Class, _: Sel) -> id {
    ITSELF.load(Ordering::Acquire)
}

extern "C" fn variable_of_none_made(_: &Class, _: Sel) -> Variable {
    Variable(NONE_MADE.as_ptr())
}

/// A stand-in named `name`: `shared` is its `+sharedOcclusionChecker`, and it counts its passes
/// and what it hears (`hear:`).
fn stand_in<F>(name: &str, shared: F) -> &'static Class
where
    F: MethodImplementation<Callee = Class>,
{
    let mut class = ClassDecl::new(name, class!(NSObject)).expect("register a stand-in checker");
    class.add_ivar::<usize>("passes");
    class.add_ivar::<usize>("heard");
    // SAFETY: Each function has its selector's signature.
    unsafe {
        class.add_class_method(sel!(sharedOcclusionChecker), shared);
        class.add_method(
            sel!(performOcclusionStateUpdates),
            count_pass as extern "C" fn(&mut Object, Sel),
        );
        class.add_method(
            sel!(hear:),
            count_heard as extern "C" fn(&mut Object, Sel, id),
        );
    }
    class.register()
}

extern "C" fn count_pass(this: &mut Object, _: Sel) {
    // SAFETY: Every stand-in has this ivar.
    unsafe { *this.get_mut_ivar::<usize>("passes") += 1 };
}

extern "C" fn count_heard(this: &mut Object, _: Sel, _: id) {
    // SAFETY: Every stand-in has this ivar.
    unsafe { *this.get_mut_ivar::<usize>("heard") += 1 };
}

fn make(class: &Class) -> id {
    // SAFETY: NSObject's `new`; the stand-in is kept for the test process's life.
    unsafe { msg_send![class, new] }
}

fn count(checker: id, ivar: &str) -> usize {
    // SAFETY: `checker` is a live stand-in, which has this ivar.
    unsafe { *(*checker).get_ivar::<usize>(ivar) }
}

fn listen(checker: id, name: &str) {
    // SAFETY: The default notification centre, with a selector the stand-in has.
    unsafe {
        let center: id = msg_send![class!(NSNotificationCenter), defaultCenter];
        let name = NSString::alloc(nil).init_str(name);
        let _: () =
            msg_send![center, addObserver: checker selector: sel!(hear:) name: name object: nil];
    }
}

fn post(name: &str) {
    // SAFETY: The default notification centre delivers on this thread.
    unsafe {
        let center: id = msg_send![class!(NSNotificationCenter), defaultCenter];
        let name = NSString::alloc(nil).init_str(name);
        let _: () = msg_send![center, postNotificationName: name object: nil];
    }
}

/// Asks for `selector` on this thread's run loop, the way Chromium asks for a pass.
fn ask_later(checker: id, selector: Sel) {
    // SAFETY: NSObject's own method, with a selector the stand-in has.
    unsafe {
        let _: () =
            msg_send![checker, performSelector: selector withObject: nil afterDelay: 0.0f64];
    }
}

/// Runs this thread's run loop long enough for what was asked for later to come.
fn run_loop() {
    // SAFETY: Foundation's own classes, on this thread.
    unsafe {
        let until: id = msg_send![class!(NSDate), dateWithTimeIntervalSinceNow: 0.05f64];
        let run_loop: id = msg_send![class!(NSRunLoop), currentRunLoop];
        let _: () = msg_send![run_loop, runUntilDate: until];
    }
}

fn pass(checker: id) {
    // SAFETY: The stand-in's own method, on this thread.
    let _: () = unsafe { msg_send![checker, performOcclusionStateUpdates] };
}

#[test]
fn a_checker_held_in_its_variable_hears_nothing_more_and_does_nothing() {
    let class = stand_in(
        "SidTestOcclusionCheckerHeld",
        variable_of_held as extern "C" fn(&Class, Sel) -> Variable,
    );
    let checker = make(class);
    HELD.store(checker, Ordering::Release);
    let note = "SidTestOcclusionNoteHeld";
    listen(checker, note);
    // Before it is stopped, it hears notifications and runs the pass asked for.
    post(note);
    ask_later(checker, sel!(performOcclusionStateUpdates));
    run_loop();
    assert_eq!((count(checker, "heard"), count(checker, "passes")), (1, 1));

    ask_later(checker, sel!(hear:));
    stop(class);
    post(note);
    run_loop();
    pass(checker);
    assert_eq!((count(checker, "heard"), count(checker, "passes")), (1, 1));
}

#[test]
fn a_checker_given_as_itself_hears_nothing_more() {
    let class = stand_in(
        "SidTestOcclusionCheckerItself",
        checker_itself as extern "C" fn(&Class, Sel) -> id,
    );
    let checker = make(class);
    ITSELF.store(checker, Ordering::Release);
    let note = "SidTestOcclusionNoteItself";
    listen(checker, note);
    ask_later(checker, sel!(hear:));
    stop(class);
    post(note);
    run_loop();
    pass(checker);
    assert_eq!((count(checker, "heard"), count(checker, "passes")), (0, 0));
}

#[test]
fn with_no_checker_made_the_passes_still_do_nothing() {
    let class = stand_in(
        "SidTestOcclusionCheckerNoneMade",
        variable_of_none_made as extern "C" fn(&Class, Sel) -> Variable,
    );
    stop(class);
    assert!(NONE_MADE.load(Ordering::Acquire).is_null());
    let checker = make(class);
    pass(checker);
    assert_eq!(count(checker, "passes"), 0);
}
