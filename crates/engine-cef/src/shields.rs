mod lists;

use std::sync::{Arc, RwLock};

use adblock::{Engine, request::Request};

pub use lists::{Status, load_and_refresh, refresh, status};

static FILTERS: RwLock<Option<Arc<Engine>>> = RwLock::new(None);

fn install(engine: Engine) {
    *FILTERS.write().unwrap_or_else(|error| error.into_inner()) = Some(Arc::new(engine));
}

pub(crate) fn blocks(address: &str, page: &str, kind: &str, method: &str) -> bool {
    if !["http://", "https://", "ws://", "wss://"]
        .iter()
        .any(|scheme| address.starts_with(scheme))
        || !(page.starts_with("http://") || page.starts_with("https://"))
    {
        return false;
    }
    let engine = FILTERS
        .read()
        .unwrap_or_else(|error| error.into_inner())
        .clone();
    let Some(engine) = engine else {
        return false;
    };
    Request::new(address, page, kind, method)
        .is_ok_and(|request| engine.check_network_request(&request).should_block())
}
