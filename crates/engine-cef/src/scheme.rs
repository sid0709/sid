mod https;
mod shields;

use std::{
    cell::Cell,
    collections::HashMap,
    io,
    os::raw::c_int,
    sync::{Arc, Mutex},
};

use cef::*;

use crate::downloads::{Download, Downloads};

pub(crate) use https::{HttpsPolicy, fallback as https_fallback};
pub(crate) use shields::{PageCounts, PageRules, worker_handler};

pub struct InternalPage {
    pub status: i32,
    pub mime: String,
    pub body: Vec<u8>,
    pub redirect: Option<String>,
}

pub struct InternalRequest {
    pub url: String,
    pub form: Option<String>,
    pub form_token: String,
    pub downloads: Vec<Download>,
    pub extensions: Vec<Extension>,
}

/// An installed extension, as the profile's preferences describe it.
#[derive(Clone, Default)]
pub struct Extension {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub enabled: bool,
    /// Pinned to the toolbar, and where among the pinned ones (the order of the toolbar).
    pub pinned: bool,
    pub pin_position: usize,
    /// Allowed in private windows.
    pub incognito: bool,
    /// Loaded from a folder on this computer rather than installed from the Web Store.
    pub unpacked: bool,
    /// What it may do, in plain words.
    pub permissions: Vec<String>,
    /// It may read and change every site, or only the `sites`.
    pub all_sites: bool,
    pub sites: Vec<String>,
    /// It has a toolbar button, and the page that button opens, if any.
    pub has_action: bool,
    pub popup: Option<String>,
    /// The file of its icon.
    pub icon: Option<std::path::PathBuf>,
    /// Its site access waits for a click, except on `granted_sites` (`*`: every site).
    pub withheld: bool,
    pub granted_sites: Vec<String>,
    /// Its options page, relative to its folder.
    pub options: Option<String>,
}

pub(crate) type PageProvider = Arc<dyn Fn(InternalRequest) -> InternalPage + Send + Sync>;

pub(crate) fn register_schemes(registrar: &mut SchemeRegistrar) {
    let name = CefString::from("sid");
    // Settings pages post their changes with fetch and update themselves in place.
    let options = (SchemeOptions::STANDARD.get_raw()
        | SchemeOptions::SECURE.get_raw()
        | SchemeOptions::DISPLAY_ISOLATED.get_raw()
        | SchemeOptions::FETCH_ENABLED.get_raw()) as c_int;
    if registrar.add_custom_scheme(Some(&name), options) == 0 {
        eprintln!("SID: could not register the sid:// address scheme");
    }
}

pub(crate) struct InternalPages {
    provider: PageProvider,
    downloads: Downloads,
    extensions: Mutex<Vec<Extension>>,
    form_token: String,
}

/// The pages of a storage (a profile's, a private session's, a container's) by browser, and the
/// dangerous sites the person chose to visit in it.
#[derive(Default)]
pub(crate) struct SchemeRoutes(
    Mutex<HashMap<i32, Arc<InternalPages>>>,
    crate::threats::Visited,
);

impl SchemeRoutes {
    pub(crate) fn register(self: &Arc<Self>, context: &RequestContext) -> io::Result<()> {
        let mut factory = SidScheme::new(self.clone());
        let scheme = CefString::from("sid");
        if context.register_scheme_handler_factory(Some(&scheme), None, Some(&mut factory)) == 0 {
            return Err(io::Error::other(
                "CEF could not register the sid:// page handler",
            ));
        }
        Ok(())
    }

    pub(crate) fn unregister(context: &RequestContext) {
        let scheme = CefString::from("sid");
        context.register_scheme_handler_factory(Some(&scheme), None, None);
    }

    pub(crate) fn attach(&self, browser: &Browser, pages: Arc<InternalPages>) {
        self.routes().insert(browser.identifier(), pages);
    }

    pub(crate) fn request_handler(
        self: &Arc<Self>,
        rules: PageRules,
        events: crate::client::Events,
    ) -> RequestHandler {
        let navigation = events.navigation_reporter();
        SidRequests::new(self.clone(), rules, events, navigation)
    }

    pub(crate) fn detach(&self, browser: &Browser) {
        self.routes().remove(&browser.identifier());
    }

    fn routes(&self) -> std::sync::MutexGuard<'_, HashMap<i32, Arc<InternalPages>>> {
        self.0.lock().unwrap_or_else(|error| error.into_inner())
    }

    pub(crate) fn visited(&self) -> &crate::threats::Visited {
        &self.1
    }
}

impl InternalPages {
    pub(crate) fn new(provider: PageProvider, downloads: Downloads) -> io::Result<Arc<Self>> {
        let mut token = [0_u8; 16];
        getrandom::fill(&mut token).map_err(io::Error::other)?;
        Ok(Arc::new(Self {
            provider,
            downloads,
            extensions: Mutex::new(Vec::new()),
            form_token: token.iter().map(|byte| format!("{byte:02x}")).collect(),
        }))
    }

    fn respond(
        &self,
        request: &Request,
        visited: &crate::threats::Visited,
    ) -> Option<ResourceHandler> {
        let mut url = text(request.url());
        url.strip_prefix("sid://")?;
        if internal_address(&url) == "sid://warning" {
            let now = std::time::UNIX_EPOCH
                .elapsed()
                .map_or(0, |time| time.as_secs());
            if !visited.can_render_warning(&url, now) {
                url = "sid://warning".into();
            }
        }
        let method = text(request.method());
        let form = match method.as_str() {
            "GET" => None,
            "POST" => read_form(request, form_limit(&url)).filter(|body| self.valid_form(body)),
            _ => return None,
        };
        // "Visit this site anyway" on the warning page is answered here: the site it names is
        // let through in this storage, and the page it was headed to opens.
        if let Some(page) = crate::threats::proceed(visited, &url, form.as_deref()) {
            return Some(SidResource::new(Arc::new(page), false, Cell::new(0)));
        }
        let downloads = if internal_address(&url) == "sid://settings/downloads/history" {
            self.downloads.snapshot()
        } else {
            Vec::new()
        };
        let extensions = if is_extensions(&url) {
            self.extensions
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .clone()
        } else {
            Vec::new()
        };
        let connects = is_settings(&url);
        let page = (self.provider)(InternalRequest {
            url,
            form,
            form_token: self.form_token.clone(),
            downloads,
            extensions,
        });
        Some(SidResource::new(Arc::new(page), connects, Cell::new(0)))
    }

    fn valid_form(&self, form: &str) -> bool {
        // Tokens contain only hexadecimal digits, so HTML form encoding leaves them intact.
        form.split('&')
            .filter_map(|field| field.strip_prefix("sid_form_token="))
            .eq(std::iter::once(self.form_token.as_str()))
    }
}

fn text(value: CefStringUserfree) -> String {
    CefString::from(&value).to_string()
}

wrap_scheme_handler_factory! {
    struct SidScheme { routes: Arc<SchemeRoutes> }
    impl SchemeHandlerFactory {
        fn create(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            _scheme_name: Option<&CefString>,
            request: Option<&mut Request>,
        ) -> Option<ResourceHandler> {
            let id = browser?.identifier();
            if frame.is_some_and(|frame| frame.is_main() == 0) {
                return None;
            }
            let pages = self.routes.routes().get(&id).cloned()?;
            pages.respond(request?, self.routes.visited())
        }
    }
}

wrap_request_handler! {
    struct SidRequests {
        routes: Arc<SchemeRoutes>, rules: PageRules, events: crate::client::Events,
        navigation: crate::threats::NavigationReporter
    }
    impl RequestHandler {
        fn on_open_urlfrom_tab(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            target_url: Option<&CefString>,
            target_disposition: WindowOpenDisposition,
            user_gesture: c_int,
        ) -> c_int {
            crate::client::open_from_tab(&self.events, target_url, target_disposition, user_gesture)
        }

        fn on_render_process_terminated(
            &self,
            _browser: Option<&mut Browser>,
            status: TerminationStatus,
            _error_code: c_int,
            _error_string: Option<&CefString>,
        ) {
            crate::client::render_terminated(&self.events, status);
        }

        fn resource_request_handler(
            &self, _browser: Option<&mut Browser>, frame: Option<&mut Frame>,
            _request: Option<&mut Request>, is_navigation: c_int, _is_download: c_int,
            initiator: Option<&CefString>, _disable_default: Option<&mut c_int>,
        ) -> Option<ResourceRequestHandler> {
            let navigation = (is_navigation != 0 && self.rules.https.web_risk.is_some()
                && frame.is_some_and(|frame| frame.is_main() != 0))
                .then(|| (self.navigation.clone(), self.routes.clone()));
            Some(shields::handler(self.rules.clone(), initiator.map(ToString::to_string), navigation))
        }

        fn on_before_browse(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            request: Option<&mut Request>,
            gesture: c_int,
            redirect: c_int,
        ) -> c_int {
            let main = frame.is_some_and(|frame| frame.is_main() == 1);
            let address = request.as_ref().map(|request| text(request.url()));
            // A file dropped on the page opens in a tab of its own, not in this one.
            if address.as_deref().is_some_and(|address| self.events.claims_drop(main, address)) {
                return 1;
            }
            // A link that leaves a web app is not followed here (see `leaves_app`).
            let get = request
                .as_ref()
                .is_some_and(|request| text(request.method()) == "GET");
            if address.as_deref().is_some_and(|address| {
                crate::client::leaves_app(
                    &self.events,
                    main,
                    gesture != 0,
                    redirect != 0,
                    get,
                    address,
                )
            }) {
                return 1;
            }
            if main && self.rules.https.web_risk.is_some() {
                self.navigation.navigate(address.as_deref().unwrap_or_default());
            }
            if address
                .as_deref()
                .is_some_and(|address| crate::policy::stops_navigation(&self.events, main, address))
            {
                return 1;
            }
            // Then the lists of dangerous sites, for the page a tab opens and no other request.
            if address.as_deref().is_some_and(|address| {
                crate::threats::stops_navigation(
                    &self.events,
                    &self.rules.https.warns,
                    self.routes.visited(),
                    main,
                    address,
                )
            }) {
                return 1;
            }
            if main
                && address.as_deref().is_some_and(is_extensions)
                && let Some(browser) = browser
                && let Some(context) = browser.host().and_then(|host| host.request_context())
                && let Some(pages) = self.routes.routes().get(&browser.identifier()).cloned()
            {
                let records = extension_records(&context);
                *pages.extensions.lock().unwrap_or_else(|error| error.into_inner()) = records;
            }
            0
        }
    }
}

pub(crate) fn internal_address(url: &str) -> &str {
    url.split(['?', '#'])
        .next()
        .unwrap_or(url)
        .trim_end_matches('/')
}

fn is_settings(url: &str) -> bool {
    let address = internal_address(url);
    address == "sid://settings" || address.starts_with("sid://settings/")
}

fn is_extensions(url: &str) -> bool {
    internal_address(url) == "sid://settings/extensions"
}

pub(crate) fn extension_records(context: &RequestContext) -> Vec<Extension> {
    crate::extensions::installed(context)
}

/// The longest form a page may send. The Memory Vault's carry whole notes, which are at most
/// 100,000 characters, each up to twelve bytes once encoded.
fn form_limit(url: &str) -> usize {
    if internal_address(url) == "sid://settings/apply/vault" {
        1_300_000
    } else {
        16 * 1024
    }
}

fn read_form(request: &Request, limit: usize) -> Option<String> {
    let data = request.post_data()?;
    // CEF copies out only as many elements as the list already has room for.
    let mut elements = vec![None; data.element_count()];
    data.elements(Some(&mut elements));
    let [Some(element)] = elements.as_slice() else {
        return None;
    };
    let length = element.bytes_count();
    if element.get_type() != PostdataelementType::BYTES || length > limit {
        return None;
    }
    let mut body = vec![0; length];
    if element.bytes(length, body.as_mut_ptr()) != length {
        return None;
    }
    String::from_utf8(body).ok()
}

wrap_resource_handler! {
    struct SidResource {
        page: Arc<InternalPage>,
        connects: bool,
        offset: Cell<usize>,
    }
    impl ResourceHandler {
        fn open(
            &self,
            _request: Option<&mut Request>,
            handle_request: Option<&mut c_int>,
            _callback: Option<&mut Callback>,
        ) -> c_int {
            if let Some(flag) = handle_request {
                *flag = 1;
            }
            1
        }

        fn response_headers(
            &self,
            response: Option<&mut Response>,
            response_length: Option<&mut i64>,
            _redirect_url: Option<&mut CefString>,
        ) {
            let Some(response) = response else {
                return;
            };
            if let Some(target) = &self.page.redirect {
                response.set_status(self.page.status);
                let status_text = if self.page.status == 303 { "See Other" } else { "Found" };
                response.set_status_text(Some(&CefString::from(status_text)));
                response.set_header_by_name(
                    Some(&CefString::from("Location")),
                    Some(&CefString::from(target.as_str())),
                    1,
                );
                if let Some(length) = response_length {
                    *length = 0;
                }
                return;
            }
            response.set_status(self.page.status);
            let status_text = match self.page.status {
                204 => "No Content",
                400 => "Bad Request",
                403 => "Forbidden",
                404 => "Not Found",
                503 => "Service Unavailable",
                _ => "OK",
            };
            response.set_status_text(Some(&CefString::from(status_text)));
            response.set_mime_type(Some(&CefString::from(self.page.mime.as_str())));
            response.set_charset(Some(&CefString::from("utf-8")));
            // Only Settings pages talk back to Sid after they load.
            let connect = if self.connects {
                "; connect-src sid://settings"
            } else {
                ""
            };
            let csp = CefString::from(
                format!("default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; img-src data:; base-uri 'none'; frame-ancestors 'none'; form-action sid:{connect}").as_str(),
            );
            response.set_header_by_name(
                Some(&CefString::from("Content-Security-Policy")),
                Some(&csp),
                1,
            );
            response.set_header_by_name(
                Some(&CefString::from("Cache-Control")),
                Some(&CefString::from("no-store")),
                1,
            );
            response.set_header_by_name(
                Some(&CefString::from("Referrer-Policy")),
                Some(&CefString::from("no-referrer")),
                1,
            );
            if let Some(length) = response_length {
                *length = self.page.body.len() as i64;
            }
        }

        fn read(
            &self,
            data_out: *mut u8,
            bytes_to_read: c_int,
            bytes_read: Option<&mut c_int>,
            _callback: Option<&mut ResourceReadCallback>,
        ) -> c_int {
            if data_out.is_null() || bytes_to_read <= 0 {
                return 0;
            }
            let offset = self.offset.get();
            let rest = self.page.body.len().saturating_sub(offset);
            if rest == 0 {
                if let Some(read) = bytes_read {
                    *read = 0;
                }
                return 0;
            }
            let count = rest.min(bytes_to_read as usize);
            // SAFETY: Chromium hands over a writable buffer of `bytes_to_read` bytes.
            // `count` is smaller than that buffer and smaller than the unread body.
            unsafe {
                std::ptr::copy_nonoverlapping(self.page.body.as_ptr().add(offset), data_out, count);
            }
            self.offset.set(offset + count);
            if let Some(read) = bytes_read {
                *read = c_int::try_from(count).unwrap_or(0);
            }
            1
        }
    }
}
