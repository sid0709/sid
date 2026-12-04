use super::{BuiltinGroup, BuiltinPage};

pub(super) const PAGES: &[BuiltinPage] = &[
    page!(
        Everyday,
        "settings",
        "Settings",
        "Appearance, startup, privacy, and system choices."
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
        Internal,
        "page-source",
        "Page Source",
        "Shows the source of a page."
    ),
    page!(Internal, "page-qr", "QR Code", "Shares a page address."),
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
];
