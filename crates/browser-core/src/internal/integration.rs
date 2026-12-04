use super::{BuiltinGroup, BuiltinPage};

pub(super) const PAGES: &[BuiltinPage] = &[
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
