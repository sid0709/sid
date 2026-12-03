use url::Url;

/// A built-in `sid://` page, grouped the way Chrome groups `chrome://` pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BuiltinPage {
    pub host: &'static str,
    pub title: &'static str,
    pub summary: &'static str,
    pub group: BuiltinGroup,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuiltinGroup {
    Everyday,
    Diagnostics,
    Internal,
    Removed,
    Command,
}

impl BuiltinGroup {
    pub fn label(self) -> &'static str {
        match self {
            Self::Everyday => "Everyday",
            Self::Diagnostics => "Diagnostics",
            Self::Internal => "Internal debugging",
            Self::Removed => "Removed in current Chrome",
            Self::Command => "Debug commands",
        }
    }
}

/// An old Chrome host that still opens a current Sid page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BuiltinAlias {
    pub from: &'static str,
    pub to: &'static str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InternalUrl {
    pub host: String,
    pub path: String,
    pub query: String,
    pub fragment: String,
}

impl InternalUrl {
    pub fn address(&self) -> String {
        let mut out = format!("sid://{}", self.host);
        if !self.path.is_empty() {
            out.push('/');
            out.push_str(&self.path);
        }
        if !self.query.is_empty() {
            out.push('?');
            out.push_str(&self.query);
        }
        if !self.fragment.is_empty() {
            out.push('#');
            out.push_str(&self.fragment);
        }
        out
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Route {
    Start,
    Redirect(String),
    Page(InternalUrl),
}

pub fn route(input: &str) -> Option<Route> {
    let loose = parse(input)?;
    let url = alias(loose.clone());
    if url.host == "newtab" {
        return Some(Route::Start);
    }
    if loose.host != url.host || loose.path != url.path {
        return Some(Route::Redirect(url.address()));
    }
    Some(Route::Page(url))
}

pub fn builtin_pages() -> &'static [BuiltinPage] {
    PAGES
}

pub const CHROMIUM_EMBEDDED_PAGES: &[&str] = &[
    "ai-overlay-dialog",
    "compose",
    "data-sharing",
    "drive-picker-host",
    "glic",
    "lens",
    "lens-overlay",
    "ntp-microsoft-auth",
    "print",
    "read-anything-side-panel.top-chrome",
];

pub const CHROMIUM_DEBUG_PATHS: &[&str] = &[
    "crash/browser/member-dereference-after-free",
    "crash/browser/heap-overflow",
    "crash/browser/use-after-free",
    "crash/browser/heap-underflow",
    "crash/gpu/member-dereference-after-free",
    "crash/gpu/heap-overflow",
    "crash/gpu/use-after-free",
    "crash/gpu/heap-underflow",
    "crash/renderer/member-dereference-after-free",
    "crash/renderer/heap-overflow",
    "crash/renderer/use-after-free",
    "crash/renderer/heap-underflow",
    "crash/rust",
];

pub fn builtin_aliases() -> &'static [BuiltinAlias] {
    ALIASES
}

fn parse(input: &str) -> Option<InternalUrl> {
    let input = input.trim();
    if input
        .split(['/', '?', '#'])
        .any(|segment| segment == ".." || segment == ".")
    {
        return None;
    }
    let rewritten = as_sid_url(input)?;
    let url = Url::parse(&rewritten).ok()?;
    if url.scheme() != "sid"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
    {
        return None;
    }
    let host = url.host_str()?.to_ascii_lowercase();
    if !valid_host(&host) {
        return None;
    }
    let path = url
        .path()
        .split('/')
        .filter(|segment| !segment.is_empty())
        .collect::<Vec<_>>()
        .join("/");
    if !path.is_empty() && !valid_path(&path) {
        return None;
    }
    let query = url.query().unwrap_or("");
    if query.len() > 200
        || query
            .bytes()
            .any(|byte| byte.is_ascii_whitespace() || byte < 0x20)
    {
        return None;
    }
    Some(InternalUrl {
        host,
        path,
        query: query.to_string(),
        fragment: url.fragment().unwrap_or("").chars().take(200).collect(),
    })
}

fn as_sid_url(input: &str) -> Option<String> {
    let (scheme, rest) = input.split_once(':')?;
    if !scheme
        .bytes()
        .all(|byte| byte.is_ascii_alphabetic() || byte == b'-')
    {
        return None;
    }
    let rest = rest.trim();
    match scheme.to_ascii_lowercase().as_str() {
        "sid" | "chrome" => {
            let rest = rest.trim_start_matches('/');
            let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
            if host.is_empty() || host.contains('@') {
                return None;
            }
            Some(format!("sid://{rest}"))
        }
        "chrome-untrusted" => Some(format!("sid://untrusted/{}", rest.trim_start_matches('/'))),
        "about" => {
            let name = rest.split(['/', '?', '#']).next().unwrap_or(rest);
            if name.is_empty()
                || name.eq_ignore_ascii_case("blank")
                || name.eq_ignore_ascii_case("srcdoc")
            {
                return None;
            }
            Some(format!("sid://{rest}"))
        }
        _ => None,
    }
}

fn alias(url: InternalUrl) -> InternalUrl {
    let (host, path) = match url.host.as_str() {
        "help" => ("settings".to_string(), prefix("help", &url.path)),
        "profile-picker" => ("settings".to_string(), prefix("profiles", &url.path)),
        "plugins" => ("extensions".to_string(), url.path),
        "chrome-urls" | "sid-urls" => ("about".to_string(), url.path),
        "new-tab-page" => ("newtab".to_string(), url.path),
        "traces-internals" => ("traces".to_string(), url.path),
        "omnibox" => ("omnibox-internals".to_string(), url.path),
        "legion-internals" => ("private-ai-internals".to_string(), url.path),
        _ => return url,
    };
    InternalUrl {
        host,
        path,
        query: url.query,
        fragment: url.fragment,
    }
}

fn prefix(head: &str, path: &str) -> String {
    if path.is_empty() {
        head.to_string()
    } else {
        format!("{head}/{path}")
    }
}

fn valid_host(host: &str) -> bool {
    !host.is_empty()
        && host.len() <= 80
        && host.split('.').all(|label| {
            !label.is_empty()
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        })
}

fn valid_path(path: &str) -> bool {
    path.len() <= 300
        && path.split('/').all(|segment| {
            !segment.is_empty()
                && segment != "."
                && segment != ".."
                && segment
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
        })
}

const ALIASES: &[BuiltinAlias] = &[
    BuiltinAlias {
        from: "profile-picker",
        to: "sid://settings/profiles",
    },
    BuiltinAlias {
        from: "help",
        to: "sid://settings/help",
    },
    BuiltinAlias {
        from: "plugins",
        to: "sid://extensions",
    },
    BuiltinAlias {
        from: "chrome-urls",
        to: "sid://about",
    },
    BuiltinAlias {
        from: "sid-urls",
        to: "sid://about",
    },
    BuiltinAlias {
        from: "new-tab-page",
        to: "sid://newtab",
    },
    BuiltinAlias {
        from: "traces-internals",
        to: "sid://traces",
    },
    BuiltinAlias {
        from: "omnibox",
        to: "sid://omnibox-internals",
    },
    BuiltinAlias {
        from: "legion-internals",
        to: "sid://private-ai-internals",
    },
];

macro_rules! page {
    ($group:ident, $host:literal, $title:literal, $summary:literal) => {
        BuiltinPage {
            host: $host,
            title: $title,
            summary: $summary,
            group: BuiltinGroup::$group,
        }
    };
}

const PAGES: &[BuiltinPage] = &[
    page!(
        Everyday,
        "about",
        "All pages",
        "The list of built-in Sid addresses."
    ),
    page!(
        Everyday,
        "settings",
        "Settings",
        "Appearance, startup, privacy, and system choices."
    ),
    page!(
        Everyday,
        "version",
        "Version",
        "Sid, Chromium, and system details."
    ),
    page!(
        Everyday,
        "versions",
        "Versions",
        "The same details as sid://version."
    ),
    page!(Everyday, "newtab", "Start page", "Opens Sid's start page."),
    page!(
        Everyday,
        "history",
        "History",
        "Pages you have opened in this profile."
    ),
    page!(Everyday, "bookmarks", "Bookmarks", "Pages you have saved."),
    page!(
        Everyday,
        "downloads",
        "Downloads",
        "Files Sid has been asked to save."
    ),
    page!(
        Everyday,
        "extensions",
        "Extensions",
        "Extensions installed in this profile."
    ),
    page!(
        Everyday,
        "flags",
        "Experiments",
        "Optional switches. Sid only lists the ones it actually has."
    ),
    page!(
        Everyday,
        "credits",
        "Credits",
        "Open-source notices for Sid and Chromium."
    ),
    page!(
        Everyday,
        "components",
        "Components",
        "The Chromium embed Sid ships."
    ),
    page!(
        Everyday,
        "policy",
        "Policy",
        "Enterprise policies applied to this browser."
    ),
    page!(
        Everyday,
        "management",
        "Management",
        "Whether an organization manages this browser."
    ),
    page!(
        Everyday,
        "system",
        "System",
        "Profile location and sandbox status."
    ),
    page!(
        Everyday,
        "password-manager",
        "Password manager",
        "Saved passwords."
    ),
    page!(
        Everyday,
        "inspect",
        "Inspect",
        "Pages and workers that can be inspected."
    ),
    page!(Everyday, "apps", "Apps", "Installed web apps."),
    page!(Everyday, "dino", "Dino", "The offline dinosaur game."),
    page!(
        Everyday,
        "crashes",
        "Crashes",
        "Crash reports stored on this computer."
    ),
    page!(
        Everyday,
        "gpu",
        "GPU",
        "Graphics status for the embedded Chromium."
    ),
    page!(
        Everyday,
        "whats-new",
        "What's new",
        "What changed in this copy of Sid."
    ),
    page!(
        Everyday,
        "certificate-manager",
        "Certificates",
        "Certificates the browser trusts."
    ),
    page!(
        Diagnostics,
        "accessibility",
        "Accessibility",
        "Accessibility mode and the page tree Chrome would show."
    ),
    page!(
        Diagnostics,
        "app-service-internals",
        "App service",
        "Registered app services."
    ),
    page!(
        Diagnostics,
        "app-settings",
        "App settings",
        "Settings for one installed app."
    ),
    page!(
        Diagnostics,
        "autofill-internals",
        "Autofill",
        "Autofill decisions and form events."
    ),
    page!(
        Diagnostics,
        "blob-internals",
        "Blobs",
        "In-memory files and blob storage."
    ),
    page!(
        Diagnostics,
        "bluetooth-internals",
        "Bluetooth",
        "Bluetooth adapters and devices."
    ),
    page!(
        Diagnostics,
        "connectors-internals",
        "Connectors",
        "Enterprise connector status."
    ),
    page!(
        Diagnostics,
        "device-log",
        "Device log",
        "Hardware and device events."
    ),
    page!(
        Diagnostics,
        "gcm-internals",
        "Messages",
        "Push-message registration state."
    ),
    page!(
        Diagnostics,
        "histograms",
        "Histograms",
        "In-memory usage statistics."
    ),
    page!(
        Diagnostics,
        "indexeddb-internals",
        "IndexedDB",
        "Site databases stored by Chromium."
    ),
    page!(
        Diagnostics,
        "iwa-dev",
        "Isolated web apps",
        "Developer tools for isolated web apps."
    ),
    page!(
        Diagnostics,
        "media-engagement",
        "Media engagement",
        "How often sites play media."
    ),
    page!(
        Diagnostics,
        "media-internals",
        "Media",
        "Audio and video pipeline events."
    ),
    page!(
        Diagnostics,
        "metrics-internals",
        "Metrics",
        "Metrics upload state."
    ),
    page!(
        Diagnostics,
        "net-export",
        "Network log",
        "A capture of Chromium network events."
    ),
    page!(
        Diagnostics,
        "net-internals",
        "Network internals",
        "DNS, sockets, and proxy tools."
    ),
    page!(
        Diagnostics,
        "ntp-tiles-internals",
        "Start page tiles",
        "Where start-page shortcuts came from."
    ),
    page!(
        Diagnostics,
        "on-device-translation-internals",
        "On-device translation",
        "Language packs for translation."
    ),
    page!(
        Diagnostics,
        "password-manager-internals",
        "Password diagnostics",
        "Password-manager events."
    ),
    page!(
        Diagnostics,
        "predictors",
        "Predictors",
        "Prefetch and preconnect guesses."
    ),
    page!(
        Diagnostics,
        "prefs-internals",
        "Preferences",
        "Effective preference values."
    ),
    page!(Diagnostics, "print", "Print", "Print preview state."),
    page!(
        Diagnostics,
        "process-internals",
        "Processes",
        "Site isolation and process model."
    ),
    page!(
        Diagnostics,
        "quota-internals",
        "Storage quota",
        "How much storage sites are using."
    ),
    page!(
        Diagnostics,
        "serviceworker-internals",
        "Service workers",
        "Registered service workers."
    ),
    page!(
        Diagnostics,
        "signin-internals",
        "Sign-in",
        "Account and token diagnostics."
    ),
    page!(
        Diagnostics,
        "site-engagement",
        "Site engagement",
        "How often you visit each site."
    ),
    page!(
        Diagnostics,
        "suggest-internals",
        "Suggestions",
        "Address-bar suggestion requests."
    ),
    page!(
        Diagnostics,
        "support-tool",
        "Support tool",
        "A bundle of diagnostic files."
    ),
    page!(
        Diagnostics,
        "sync-internals",
        "Sync",
        "Sync status. Sid does not sync with a Google account."
    ),
    page!(Diagnostics, "traces", "Traces", "Local performance traces."),
    page!(
        Diagnostics,
        "translate-internals",
        "Translate",
        "Translation decisions."
    ),
    page!(
        Diagnostics,
        "updater",
        "Updater",
        "How this build is updated."
    ),
    page!(
        Diagnostics,
        "usb-internals",
        "USB",
        "USB devices visible to Chromium."
    ),
    page!(
        Diagnostics,
        "view-cert",
        "Certificate viewer",
        "A certificate opened from another page."
    ),
    page!(
        Diagnostics,
        "web-app-internals",
        "Web apps",
        "Installed web-app records."
    ),
    page!(
        Diagnostics,
        "webnn-internals",
        "WebNN",
        "On-device machine-learning contexts."
    ),
    page!(
        Diagnostics,
        "webrtc-internals",
        "WebRTC",
        "Live peer connections and media devices."
    ),
    page!(
        Diagnostics,
        "extensions-internals",
        "Extension internals",
        "Extension service records."
    ),
    page!(
        Internal,
        "actor-internals",
        "Actor",
        "Experimental agent events."
    ),
    page!(
        Internal,
        "autofill-ml-internals",
        "Autofill model",
        "Autofill machine-learning diagnostics."
    ),
    page!(
        Internal,
        "browser-actuator-internals",
        "Browser actuator",
        "Browser-action diagnostics."
    ),
    page!(
        Internal,
        "color-pipeline-internals",
        "Color pipeline",
        "Color management experiments."
    ),
    page!(
        Internal,
        "commerce-internals",
        "Commerce",
        "Shopping service state."
    ),
    page!(
        Internal,
        "conflicts",
        "Conflicts",
        "Module conflicts. Chrome shows this on Windows."
    ),
    page!(
        Internal,
        "content-settings",
        "Content settings",
        "Permission rules and their sources."
    ),
    page!(
        Internal,
        "context-hub",
        "Context hub",
        "Experimental context diagnostics."
    ),
    page!(
        Internal,
        "contextual-cueing-internals",
        "Contextual cues",
        "Generated cue decisions."
    ),
    page!(
        Internal,
        "critical-actions-internals",
        "Critical actions",
        "Recorded critical actions."
    ),
    page!(
        Internal,
        "data-sharing-internals",
        "Data sharing",
        "Shared tab-group state."
    ),
    page!(
        Internal,
        "discards",
        "Discards",
        "Which tabs can be discarded."
    ),
    page!(
        Internal,
        "download-internals",
        "Download service",
        "Download tasks inside Chromium."
    ),
    page!(
        Internal,
        "family-link-user-internals",
        "Family Link",
        "Supervised-user state."
    ),
    page!(
        Internal,
        "history-clusters-internals",
        "Journeys",
        "History grouping diagnostics."
    ),
    page!(
        Internal,
        "indigo-internals",
        "Indigo",
        "Assistant integration diagnostics."
    ),
    page!(Internal, "infobar-internals", "Infobars", "Infobar state."),
    page!(
        Internal,
        "internals",
        "Internals",
        "Use sid://internals/session-service for the session service."
    ),
    page!(
        Internal,
        "interstitials",
        "Interstitials",
        "Previews of warning pages."
    ),
    page!(
        Internal,
        "linux-proxy-config",
        "Linux proxy",
        "Proxy configuration on Linux."
    ),
    page!(
        Internal,
        "local-state",
        "Local state",
        "Browser-wide local state."
    ),
    page!(
        Internal,
        "location-internals",
        "Location",
        "Location service state."
    ),
    page!(
        Internal,
        "media-router-internals",
        "Media router",
        "Cast and media-router state."
    ),
    page!(
        Internal,
        "multistep-filter-internals",
        "Multi-step filter",
        "Filtering diagnostics."
    ),
    page!(
        Internal,
        "network-errors",
        "Network errors",
        "The catalog of network error pages."
    ),
    page!(
        Internal,
        "notebooks-internals",
        "Notebooks",
        "Notebook feature eligibility."
    ),
    page!(
        Internal,
        "omnibox-internals",
        "Address bar",
        "Suggestion providers and scores."
    ),
    page!(
        Internal,
        "on-device-internals",
        "On-device models",
        "Built-in model status."
    ),
    page!(
        Internal,
        "optimization-guide-internals",
        "Optimization guide",
        "Hints and model downloads."
    ),
    page!(
        Internal,
        "page-action-internals",
        "Page actions",
        "Address-bar action icons."
    ),
    page!(
        Internal,
        "private-ai-internals",
        "Private AI",
        "Private on-device assistant diagnostics."
    ),
    page!(
        Internal,
        "profile-internals",
        "Profile internals",
        "Profile attributes."
    ),
    page!(
        Internal,
        "regional-capabilities-internals",
        "Regional capabilities",
        "Features that depend on region."
    ),
    page!(
        Internal,
        "safe-browsing",
        "Safe Browsing",
        "Safe Browsing lists and checks."
    ),
    page!(
        Internal,
        "sandbox",
        "Sandbox",
        "Sandbox status. Chrome's page is not built for macOS."
    ),
    page!(
        Internal,
        "skills",
        "Skills",
        "Assistant skill configuration."
    ),
    page!(
        Internal,
        "subresource-filter-internals",
        "Subresource filter",
        "Blocking rules and activations."
    ),
    page!(
        Internal,
        "tab-strip-internals",
        "Tab strip",
        "Tab-strip implementation details."
    ),
    page!(Internal, "tracing", "Tracing", "Low-level trace recording."),
    page!(
        Internal,
        "ukm",
        "URL-keyed metrics",
        "Metrics tied to sites you visit."
    ),
    page!(
        Internal,
        "unexportable-keys-internals",
        "Hardware keys",
        "Hardware-backed key service."
    ),
    page!(
        Internal,
        "user-actions",
        "User actions",
        "Named user-action events."
    ),
    page!(
        Internal,
        "user-education-internals",
        "User education",
        "Tutorials and feature promos."
    ),
    page!(
        Internal,
        "webui-gallery",
        "WebUI gallery",
        "Chrome's component gallery."
    ),
    page!(Internal, "webrtc-logs", "WebRTC logs", "Stored call logs."),
    page!(
        Internal,
        "webxr-internals",
        "WebXR",
        "Virtual-reality device state."
    ),
    page!(
        Removed,
        "attribution-internals",
        "Attribution",
        "Chrome removed Attribution Reporting internals."
    ),
    page!(
        Removed,
        "content-annotator-internals",
        "Content annotator",
        "Chrome removed this diagnostics page."
    ),
    page!(
        Removed,
        "memory-internals",
        "Memory internals",
        "Chrome removed the old heap profiler. Use sid://traces."
    ),
    page!(
        Removed,
        "personal-context-internals",
        "Personal context",
        "Chrome removed this unused page."
    ),
    page!(
        Removed,
        "privacy-sandbox-internals",
        "Privacy Sandbox",
        "Chrome removed the Privacy Sandbox internals page."
    ),
    page!(
        Removed,
        "private-aggregation-internals",
        "Private aggregation",
        "Chrome removed Private Aggregation internals."
    ),
    page!(
        Removed,
        "topics-internals",
        "Topics",
        "Chrome removed the Topics internals page."
    ),
    page!(
        Command,
        "badcastcrash",
        "Bad cast crash",
        "A Chrome command that crashes the browser process."
    ),
    page!(
        Command,
        "blink-oom",
        "Blink out of memory",
        "A Chrome command that exhausts Blink memory."
    ),
    page!(
        Command,
        "crash",
        "Crash",
        "A Chrome command that crashes the current page process."
    ),
    page!(
        Command,
        "crashdump",
        "Crash dump",
        "A Chrome command that writes a crash dump."
    ),
    page!(
        Command,
        "gpuclean",
        "GPU clean",
        "A Chrome command that resets the GPU process."
    ),
    page!(
        Command,
        "gpucrash",
        "GPU crash",
        "A Chrome command that crashes the GPU process."
    ),
    page!(
        Command,
        "gpuhang",
        "GPU hang",
        "A Chrome command that hangs the GPU process."
    ),
    page!(
        Command,
        "hang",
        "Hang",
        "A Chrome command that hangs the current page."
    ),
    page!(
        Command,
        "inducebrowsercrashforrealz",
        "Browser crash",
        "A Chrome command that crashes the browser."
    ),
    page!(
        Command,
        "inducebrowserdcheckforrealz",
        "Browser check",
        "A Chrome command that trips a browser check."
    ),
    page!(
        Command,
        "kill",
        "Kill",
        "A Chrome command that kills the current page process."
    ),
    page!(
        Command,
        "memory-exhaust",
        "Exhaust memory",
        "A Chrome command that allocates until memory runs out."
    ),
    page!(
        Command,
        "memory-pressure-critical",
        "Critical memory pressure",
        "A Chrome command that simulates critical memory pressure."
    ),
    page!(
        Command,
        "memory-pressure-moderate",
        "Moderate memory pressure",
        "A Chrome command that simulates moderate memory pressure."
    ),
    page!(
        Command,
        "quit",
        "Quit",
        "A Chrome command that quits the browser."
    ),
    page!(
        Command,
        "restart",
        "Restart",
        "A Chrome command that restarts the browser."
    ),
    page!(
        Command,
        "shorthang",
        "Short hang",
        "A Chrome command that hangs the page briefly."
    ),
    page!(
        Command,
        "uithreadhang",
        "UI hang",
        "A Chrome command that hangs the browser UI."
    ),
    page!(
        Command,
        "v8-oom",
        "V8 out of memory",
        "A Chrome command that exhausts V8 memory."
    ),
    page!(
        Command,
        "webuijserror",
        "WebUI error",
        "A Chrome command that raises a JavaScript error."
    ),
    page!(
        Internal,
        "access-code-cast",
        "Access code cast",
        "A surface registered by desktop Chrome."
    ),
    page!(
        Internal,
        "actor-overlay",
        "Agent overlay",
        "A surface registered by desktop Chrome."
    ),
    page!(
        Internal,
        "batch-upload",
        "Batch upload",
        "A surface registered by desktop Chrome."
    ),
    page!(
        Internal,
        "bookmarks-side-panel.top-chrome",
        "Bookmarks side panel",
        "Part of Chrome’s own interface."
    ),
    page!(
        Internal,
        "browser-switch",
        "Browser switch",
        "A surface registered by desktop Chrome."
    ),
    page!(
        Internal,
        "chrome-finds-internals",
        "Chrome Finds",
        "A surface registered by desktop Chrome."
    ),
    page!(
        Internal,
        "comments-side-panel.top-chrome",
        "Comments side panel",
        "Part of Chrome’s own interface."
    ),
    page!(
        Internal,
        "connection-help",
        "Connection help",
        "A surface registered by desktop Chrome."
    ),
    page!(
        Internal,
        "connection-monitoring-detected",
        "Connection monitoring detected",
        "A surface registered by desktop Chrome."
    ),
    page!(
        Internal,
        "constrained-test",
        "Constrained test",
        "A surface registered by desktop Chrome."
    ),
    page!(
        Internal,
        "contextual-tasks",
        "Contextual tasks",
        "A surface registered by desktop Chrome."
    ),
    page!(
        Internal,
        "cross-device-signin-qr-bubble",
        "Cross-device sign-in",
        "A surface registered by desktop Chrome."
    ),
    page!(
        Internal,
        "customize-chrome-side-panel.top-chrome",
        "Customize chrome side panel",
        "Part of Chrome’s own interface."
    ),
    page!(
        Internal,
        "debug-webuis-disabled",
        "Debug webuis disabled",
        "A surface registered by desktop Chrome."
    ),
    page!(
        Internal,
        "default-browser-modal",
        "Default browser modal",
        "A surface registered by desktop Chrome."
    ),
    page!(
        Internal,
        "drive-picker-host",
        "Drive picker host",
        "A surface registered by desktop Chrome."
    ),
    page!(
        Internal,
        "extensions-zero-state",
        "Extensions zero state",
        "A surface registered by desktop Chrome."
    ),
    page!(
        Internal,
        "feature-showcase",
        "Feature showcase",
        "A surface registered by desktop Chrome."
    ),
    page!(
        Internal,
        "feedback",
        "Feedback",
        "A surface registered by desktop Chrome."
    ),
    page!(
        Internal,
        "glic",
        "Glic",
        "A surface registered by desktop Chrome."
    ),
    page!(
        Internal,
        "glic-experimental-opt-in",
        "Glic experimental opt in",
        "A surface registered by desktop Chrome."
    ),
    page!(
        Internal,
        "history-clusters-side-panel.top-chrome",
        "History clusters side panel",
        "Part of Chrome’s own interface."
    ),
    page!(
        Internal,
        "history-side-panel.top-chrome",
        "History side panel",
        "Part of Chrome’s own interface."
    ),
    page!(
        Internal,
        "history-sync-optin",
        "History sync optin",
        "A surface registered by desktop Chrome."
    ),
    page!(
        Internal,
        "intro",
        "Intro",
        "A surface registered by desktop Chrome."
    ),
    page!(
        Internal,
        "managed-user-profile-notice",
        "Managed user profile notice",
        "A surface registered by desktop Chrome."
    ),
    page!(
        Everyday,
        "new-tab-page-third-party",
        "New tab page third party",
        "An alternate start page."
    ),
    page!(
        Internal,
        "newtab-footer",
        "New tab footer",
        "A surface registered by desktop Chrome."
    ),
    page!(
        Internal,
        "omnibox-everywhere.top-chrome",
        "Omnibox everywhere",
        "Part of Chrome’s own interface."
    ),
    page!(
        Internal,
        "omnibox-popup.top-chrome",
        "Omnibox popup",
        "Part of Chrome’s own interface."
    ),
    page!(
        Internal,
        "personal-context-notice",
        "Personal context notice",
        "A surface registered by desktop Chrome."
    ),
    page!(
        Internal,
        "profile-customization",
        "Profile customization",
        "A surface registered by desktop Chrome."
    ),
    page!(
        Internal,
        "read-later.top-chrome",
        "Read later",
        "Part of Chrome’s own interface."
    ),
    page!(
        Internal,
        "reset-password",
        "Reset password",
        "A surface registered by desktop Chrome."
    ),
    page!(
        Internal,
        "saved-tab-groups-unsupported",
        "Saved tab groups unsupported",
        "A surface registered by desktop Chrome."
    ),
    page!(
        Internal,
        "search-engine-choice",
        "Search engine choice",
        "A surface registered by desktop Chrome."
    ),
    page!(
        Internal,
        "segmentation-internals",
        "Segmentation internals",
        "A surface registered by desktop Chrome."
    ),
    page!(
        Internal,
        "shopping-insights-side-panel.top-chrome",
        "Shopping insights side panel",
        "Part of Chrome’s own interface."
    ),
    page!(
        Internal,
        "signin-dice-web-intercept.top-chrome",
        "Signin dice web intercept",
        "Part of Chrome’s own interface."
    ),
    page!(
        Internal,
        "signin-email-confirmation",
        "Signin email confirmation",
        "A surface registered by desktop Chrome."
    ),
    page!(
        Internal,
        "signin-error",
        "Signin error",
        "A surface registered by desktop Chrome."
    ),
    page!(
        Internal,
        "signin-qrcode-bar",
        "Signin qrcode bar",
        "A surface registered by desktop Chrome."
    ),
    page!(
        Internal,
        "signout-confirmation",
        "Signout confirmation",
        "A surface registered by desktop Chrome."
    ),
    page!(
        Internal,
        "sync-confirmation",
        "Sync confirmation",
        "A surface registered by desktop Chrome."
    ),
    page!(
        Internal,
        "tab-group-home",
        "Tab group home",
        "A surface registered by desktop Chrome."
    ),
    page!(
        Internal,
        "tab-search.top-chrome",
        "Tab search",
        "Part of Chrome’s own interface."
    ),
    page!(
        Internal,
        "tabs-from-other-devices.top-chrome",
        "Tabs from other devices",
        "Part of Chrome’s own interface."
    ),
    page!(Everyday, "terms", "Terms", "Product terms."),
    page!(
        Internal,
        "watermark",
        "Watermark",
        "A surface registered by desktop Chrome."
    ),
    page!(
        Internal,
        "webui-browser",
        "WebUI browser shell",
        "A surface registered by desktop Chrome."
    ),
    page!(
        Internal,
        "webui-toolbar.top-chrome",
        "WebUI toolbar",
        "Part of Chrome’s own interface."
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_addresses_open_themselves() {
        for page in builtin_pages() {
            let raw = format!("sid://{}", page.host);
            match route(&raw) {
                Some(Route::Start) => assert_eq!(page.host, "newtab"),
                Some(Route::Page(url)) => assert_eq!(url.host, page.host, "{raw}"),
                other => panic!("{raw} routed to {other:?}"),
            }
        }
    }

    #[test]
    fn aliases_and_chrome_names_resolve() {
        assert!(
            matches!(route("sid://help"), Some(Route::Redirect(target)) if target == "sid://settings/help")
        );
        assert!(
            matches!(route("chrome://chrome-urls"), Some(Route::Redirect(target)) if target == "sid://about")
        );
        assert!(
            matches!(route("about:plugins"), Some(Route::Redirect(target)) if target == "sid://extensions")
        );
        assert!(matches!(route("sid://new-tab-page"), Some(Route::Start)));
        assert!(
            matches!(route("sid://omnibox"), Some(Route::Redirect(target)) if target == "sid://omnibox-internals")
        );
        match route("chrome://settings/onStartup") {
            Some(Route::Page(url)) => {
                assert_eq!(url.host, "settings");
                assert_eq!(url.path, "onStartup");
            }
            other => panic!("{other:?}"),
        }
        match route("sid://crash/browser/use-after-free") {
            Some(Route::Page(url)) => {
                assert_eq!(url.host, "crash");
                assert_eq!(url.path, "browser/use-after-free");
            }
            other => panic!("{other:?}"),
        }
        assert!(route("about:blank").is_none());
        assert!(route("about:srcdoc").is_none());
        assert!(route("sid://user:pass@settings").is_none());
        assert!(route("https://example.org").is_none());
        assert!(route("sid://settings/../version").is_none());
    }
}
