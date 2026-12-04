use browser_core::{SitePermission, SitePreferences, SiteRule};
use cef::{
    CefString, ContentSettingTypes as Kind, ContentSettingValues as Value, ImplPreferenceManager,
    ImplRequestContext, ImplValue, RequestContext, value_create,
};

use super::set_preference;

pub(in crate::runtime) fn apply_site_preferences(
    context: &RequestContext,
    previous: &SitePreferences,
    next: &SitePreferences,
    guest: bool,
) {
    if !guest {
        for (kind, enabled) in [
            (Kind::JAVASCRIPT, next.javascript),
            (Kind::IMAGES, next.images),
            (Kind::POPUPS, next.popups),
        ] {
            set_default(context, kind, allowed(enabled));
        }
        let internal = CefString::from("sid://settings");
        context.set_content_setting(
            Some(&internal),
            Some(&internal),
            Kind::JAVASCRIPT,
            Value::ALLOW,
        );
    }
    for (permission, _, _) in SitePermission::ALL {
        if guest {
            break;
        }
        let kind = content_type(permission);
        let value = if next.blocked.contains(&permission) {
            Value::BLOCK
        } else {
            match permission {
                SitePermission::Sound => Value::ALLOW,
                _ => Value::ASK,
            }
        };
        set_default(context, kind, value);
    }
    for origin in previous
        .rules
        .keys()
        .filter(|origin| !next.rules.contains_key(*origin))
    {
        apply_rule(
            context,
            origin,
            previous.rules.get(origin),
            &SiteRule::default(),
        );
    }
    for (origin, rule) in &next.rules {
        if previous.rules.get(origin) != Some(rule) {
            apply_rule(context, origin, previous.rules.get(origin), rule);
        }
    }
    for origin in previous
        .cookie_exceptions
        .difference(&next.cookie_exceptions)
    {
        set_cookie_exception(context, origin, Value::DEFAULT);
    }
    for origin in next
        .cookie_exceptions
        .difference(&previous.cookie_exceptions)
    {
        set_cookie_exception(context, origin, Value::ALLOW);
    }
    let pdf = CefString::from("plugins.always_open_pdf_externally");
    if context.can_set_preference(Some(&pdf)) != 0
        && let Some(mut value) = value_create()
    {
        value.set_bool(i32::from(next.download_pdf));
        set_preference(context, &pdf, Some(&mut value));
    }
}

fn set_default(context: &RequestContext, kind: Kind, value: Value) {
    if context.content_setting(None, None, kind) != value {
        context.set_content_setting(None, None, kind, value);
    }
}

fn set_cookie_exception(context: &RequestContext, origin: &str, value: Value) {
    let url = CefString::from(origin);
    context.set_content_setting(None, Some(&url), Kind::COOKIES, value);
}

fn apply_rule(
    context: &RequestContext,
    origin: &str,
    previous: Option<&SiteRule>,
    next: &SiteRule,
) {
    let url = CefString::from(origin);
    for (kind, setting) in [
        (Kind::JAVASCRIPT, next.javascript),
        (Kind::IMAGES, next.images),
        (Kind::POPUPS, next.popups),
    ] {
        context.set_content_setting(
            Some(&url),
            Some(&url),
            kind,
            setting.map_or(Value::DEFAULT, allowed),
        );
    }
    for (permission, _, _) in SitePermission::ALL {
        let value = next.permissions.get(&permission).copied();
        if value != previous.and_then(|rule| rule.permissions.get(&permission).copied()) {
            context.set_content_setting(
                Some(&url),
                Some(&url),
                content_type(permission),
                value.map_or(Value::DEFAULT, allowed),
            );
        }
    }
}

fn allowed(enabled: bool) -> Value {
    if enabled { Value::ALLOW } else { Value::BLOCK }
}

fn content_type(permission: SitePermission) -> Kind {
    match permission {
        SitePermission::Location => Kind::GEOLOCATION,
        SitePermission::Camera => Kind::MEDIASTREAM_CAMERA,
        SitePermission::Microphone => Kind::MEDIASTREAM_MIC,
        SitePermission::Notifications => Kind::NOTIFICATIONS,
        SitePermission::Clipboard => Kind::CLIPBOARD_READ_WRITE,
        SitePermission::AutomaticDownloads => Kind::AUTOMATIC_DOWNLOADS,
        // CEF presents MIDI device access through its SysEx permission prompt.
        SitePermission::Midi => Kind::MIDI_SYSEX,
        SitePermission::FileEditing => Kind::FILE_SYSTEM_WRITE_GUARD,
        SitePermission::LocalFonts => Kind::LOCAL_FONTS,
        SitePermission::WindowManagement => Kind::WINDOW_MANAGEMENT,
        SitePermission::IdleDetection => Kind::IDLE_DETECTION,
        SitePermission::ThirdPartyStorage => Kind::STORAGE_ACCESS,
        SitePermission::Sound => Kind::SOUND,
    }
}
