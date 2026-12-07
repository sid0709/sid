use super::{BuiltinGroup, BuiltinPage};

pub(super) const PAGES: &[BuiltinPage] = &[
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
    page!(
        Diagnostics,
        "tasks",
        "Task manager",
        "What each tab and part of Sid is using, updated every second."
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
];
