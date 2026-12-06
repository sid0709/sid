//! An internal browser-to-renderer request for text from a specific main frame.

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    sync::mpsc::{self, Receiver, Sender},
    time::{Duration, Instant},
};

use cef::*;

const READ: &str = "sid-history-read";
const RESULT: &str = "sid-history-text";
const MAX_BYTES: usize = 50 * 1024;
const TTL: Duration = Duration::from_secs(5);

struct Pending {
    id: i32,
    address: String,
    requested: Instant,
    send: Sender<String>,
}

thread_local! {
    static PENDING: RefCell<HashMap<i32, Pending>> = RefCell::default();
    static NEXT: Cell<i32> = const { Cell::new(0) };
}

pub(crate) fn request(browser: &Browser, address: &str, script: &str) -> Option<Receiver<String>> {
    let frame = browser.main_frame()?;
    if !same_page(&frame, address) {
        return None;
    }
    let mut message = process_message_create(Some(&CefString::from(READ)))?;
    let args = message.argument_list()?;
    let id = NEXT.with(|next| {
        let id = next.get().wrapping_add(1);
        next.set(id);
        id
    });
    args.set_int(0, id);
    args.set_string(1, Some(&CefString::from(address)));
    args.set_string(2, Some(&CefString::from(script)));
    let (send, receive) = mpsc::channel();
    let now = Instant::now();
    PENDING.with_borrow_mut(|pending| {
        pending.retain(|_, item| now.duration_since(item.requested) < TTL);
        pending.insert(
            browser.identifier(),
            Pending {
                id,
                address: address.into(),
                requested: now,
                send,
            },
        );
    });
    frame.send_process_message(ProcessId::RENDERER, Some(&mut message));
    Some(receive)
}

pub(crate) fn render(
    frame: Option<&Frame>,
    source: ProcessId,
    message: Option<&ProcessMessage>,
) -> i32 {
    let (Some(frame), ProcessId::BROWSER, Some(message)) = (frame, source, message) else {
        return 0;
    };
    if CefString::from(&message.name()).to_string() != READ {
        return 0;
    }
    if let Some(args) = message.argument_list() {
        let address = CefString::from(&args.string(1)).to_string();
        if same_page(frame, &address) {
            extract(frame, args.int(0), &CefString::from(&args.string(2)));
        }
    }
    1
}

fn extract(frame: &Frame, id: i32, script: &CefString) {
    let Some(context) = frame.v8_context() else {
        return;
    };
    let mut result = None;
    context.eval(Some(script), None, 1, Some(&mut result), Some(&mut None));
    let Some(text) = result.filter(|value| value.is_string() != 0) else {
        return;
    };
    let mut text = CefString::from(&text.string_value()).to_string();
    text.truncate(text.floor_char_boundary(MAX_BYTES));
    if let Some(mut reply) = process_message_create(Some(&CefString::from(RESULT)))
        && let Some(args) = reply.argument_list()
    {
        args.set_int(0, id);
        args.set_string(1, Some(&CefString::from(text.as_str())));
        frame.send_process_message(ProcessId::BROWSER, Some(&mut reply));
    }
}

pub(crate) fn receive(browser: &Browser, frame: &Frame, message: &ProcessMessage) -> bool {
    if CefString::from(&message.name()).to_string() != RESULT {
        return false;
    }
    if let Some(args) = message.argument_list() {
        let browser = browser.identifier();
        PENDING.with_borrow_mut(|pending| {
            let valid = pending.get(&browser).is_some_and(|item| {
                item.id == args.int(0)
                    && item.requested.elapsed() < TTL
                    && same_page(frame, &item.address)
            });
            if valid && let Some(item) = pending.remove(&browser) {
                let text = CefString::from(&args.string(1)).to_string();
                if text.len() <= MAX_BYTES {
                    let _ = item.send.send(text);
                }
            }
        });
    }
    true
}

fn same_page(frame: &Frame, address: &str) -> bool {
    frame.is_main() != 0
        && (address.starts_with("http://") || address.starts_with("https://"))
        && CefString::from(&frame.url()).to_string() == address
}
