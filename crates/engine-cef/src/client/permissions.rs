use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use browser_core::{EngineEvent, PermissionPrompt, SitePermission, TabId, site_origin};
use cef::*;

use super::Events;

#[derive(Clone, Default)]
pub(crate) struct Permissions(Rc<State>);

#[derive(Default)]
struct State {
    next: Cell<u64>,
    pending: RefCell<Option<Pending>>,
}

struct Pending {
    id: u64,
    tab: TabId,
    callback: Callback,
}

/// What a request asks for: the words that say it, each with the permission of a site it is kept
/// as, if it has one.
type Asked = Vec<(Option<SitePermission>, &'static str)>;

enum Callback {
    Media(MediaAccessCallback, u32),
    Prompt(u64, PermissionPromptCallback),
}

impl Callback {
    fn respond(self, allow: bool) {
        match self {
            Self::Media(callback, types) => {
                if allow {
                    callback.cont(types);
                } else {
                    callback.cancel();
                }
            }
            Self::Prompt(_, callback) => callback.cont(if allow {
                PermissionRequestResult::ACCEPT
            } else {
                PermissionRequestResult::DISMISS
            }),
        }
    }
}

impl Permissions {
    pub(crate) fn answer(&self, id: u64, allow: bool) {
        let pending = self.take_if(|pending| pending.id == id);
        if let Some(pending) = pending {
            pending.callback.respond(allow);
        }
    }

    pub(crate) fn cancel(&self, tab: TabId) {
        if let Some(pending) = self.take_if(|pending| pending.tab == tab) {
            pending.callback.respond(false);
        }
    }

    fn take_if(&self, yes: impl FnOnce(&Pending) -> bool) -> Option<Pending> {
        let mut pending = self.0.pending.borrow_mut();
        if pending.as_ref().is_some_and(yes) {
            pending.take()
        } else {
            None
        }
    }

    fn ask(&self, events: &Events, origin: String, asked: Asked, callback: Callback) {
        if self.0.pending.borrow().is_some() {
            callback.respond(false);
            return;
        }
        let id = self.0.next.get();
        self.0.next.set(id + 1);
        self.0.pending.replace(Some(Pending {
            id,
            tab: events.id(),
            callback,
        }));
        let (permissions, descriptions): (Vec<_>, Vec<_>) = asked.into_iter().unzip();
        events.send(EngineEvent::Permission(
            events.id(),
            PermissionPrompt {
                id,
                origin,
                descriptions,
                permissions: permissions.into_iter().flatten().collect(),
            },
        ));
    }
}

pub(super) fn handler(events: Events, foreground: Arc<AtomicBool>) -> PermissionHandler {
    Handler::new(events, foreground)
}

wrap_permission_handler! {
    struct Handler {
        events: Events,
        foreground: Arc<AtomicBool>,
    }

    impl PermissionHandler {
        fn on_request_media_access_permission(
            &self, browser: Option<&mut Browser>, frame: Option<&mut Frame>,
            requesting_origin: Option<&CefString>, requested: u32, callback: Option<&mut MediaAccessCallback>,
        ) -> i32 {
            use MediaAccessPermissionTypes as Media;
            let Some(callback) = callback else { return 0; };
            let callback = Callback::Media(callback.clone(), requested);
            let kinds = [
                (Media::DEVICE_AUDIO_CAPTURE.get_raw(), Some(SitePermission::Microphone), "use your microphone"),
                (Media::DEVICE_VIDEO_CAPTURE.get_raw(), Some(SitePermission::Camera), "use your camera"),
            ];
            let context = browser.as_ref().and_then(|browser| browser.host()).and_then(|host| host.request_context());
            let origin = visible_origin(browser, requesting_origin, &self.foreground);
            let requested_kinds = description(requested, &kinds);
            let main_frame = frame.is_some_and(|frame| frame.is_main() != 0);
            if main_frame
                && let (Some(origin), Some(label)) = (origin.clone(), requested_kinds.clone())
            {
                match media_setting(context.as_ref(), &origin, requested) {
                    ContentSettingValues::BLOCK => {
                        crate::diagnostic("permission", "media: refused by the site's setting");
                        callback.respond(false);
                    }
                    ContentSettingValues::ALLOW => {
                        crate::diagnostic("permission", "media: allowed by the site's setting");
                        callback.respond(true);
                    }
                    _ => {
                        crate::diagnostic("permission", "media: asked in the window");
                        self.events.permissions().ask(&self.events, origin, label, callback);
                    }
                }
            } else {
                let why = if !main_frame {
                    "not the page's own frame"
                } else if origin.is_none() {
                    "not the page that is shown"
                } else {
                    "kinds not known"
                };
                crate::diagnostic("permission", &format!("media: refused ({why}), kinds {requested:#x}"));
                callback.respond(false);
            }
            1
        }

        fn on_show_permission_prompt(
            &self, browser: Option<&mut Browser>, prompt_id: u64, requesting_origin: Option<&CefString>,
            requested: u32, callback: Option<&mut PermissionPromptCallback>,
        ) -> i32 {
            use PermissionRequestTypes as Kind;
            let choices = [
                (Kind::CAMERA_STREAM.get_raw(), Some(SitePermission::Camera), "use your camera"),
                // Asked together with the camera by a call that wants a camera it can steer; the
                // site's permission for the camera is the one that is kept.
                (Kind::CAMERA_PAN_TILT_ZOOM.get_raw(), None, "move and zoom your camera"),
                (Kind::MIC_STREAM.get_raw(), Some(SitePermission::Microphone), "use your microphone"),
                (Kind::GEOLOCATION.get_raw(), Some(SitePermission::Location), "know your location"),
                (Kind::NOTIFICATIONS.get_raw(), Some(SitePermission::Notifications), "show notifications"),
                (Kind::CLIPBOARD.get_raw(), Some(SitePermission::Clipboard), "read your clipboard"),
                (Kind::MULTIPLE_DOWNLOADS.get_raw(), Some(SitePermission::AutomaticDownloads), "download multiple files"),
                (Kind::LOCAL_FONTS.get_raw(), Some(SitePermission::LocalFonts), "see your local fonts"),
                (Kind::MIDI_SYSEX.get_raw(), Some(SitePermission::Midi), "use your MIDI devices"),
                (Kind::WINDOW_MANAGEMENT.get_raw(), Some(SitePermission::WindowManagement), "manage its windows"),
                (Kind::FILE_SYSTEM_ACCESS.get_raw(), Some(SitePermission::FileEditing), "edit a file or folder you selected"),
                (Kind::IDLE_DETECTION.get_raw(), Some(SitePermission::IdleDetection), "detect when your device is idle"),
                (Kind::STORAGE_ACCESS.get_raw(), Some(SitePermission::ThirdPartyStorage), "access cookies and site data across sites"),
            ];
            let origin = visible_origin(browser, requesting_origin, &self.foreground);
            let labels = description(requested, &choices);
            let (Some(origin), Some(description), Some(callback)) = (origin.clone(), labels.clone(), callback) else {
                // Left to Chromium, whose own prompt may not show in a page without a toolbar.
                crate::diagnostic("permission", &format!(
                    "prompt of kinds {requested:#x} not asked here: page shown={}, kinds known={}",
                    origin.is_some(), labels.is_some(),
                ));
                return 0;
            };
            crate::diagnostic("permission", &format!("prompt of kinds {requested:#x} asked in the window"));
            self.events.permissions().ask(&self.events, origin, description, Callback::Prompt(prompt_id, callback.clone()));
            1
        }

        fn on_dismiss_permission_prompt(&self, _browser: Option<&mut Browser>, prompt: u64, _result: PermissionRequestResult) {
            self.events.permissions().take_if(|pending| matches!(&pending.callback, Callback::Prompt(id, _) if *id == prompt));
        }
    }
}

/// The labels of the permissions in `requested`, with the permission of a site each is kept as, or
/// `None` when it asks for one that is not listed. The raw value of a CEF enum is `u32` on the Mac
/// and Linux and `i32` on Windows, so the choices may be of either.
fn description<T: Copy>(
    requested: u32,
    choices: &[(T, Option<SitePermission>, &'static str)],
) -> Option<Asked>
where
    u32: TryFrom<T>,
{
    let bits = |raw: &T| u32::try_from(*raw).unwrap_or(0);
    let supported = choices.iter().fold(0, |mask, (raw, ..)| mask | bits(raw));
    if requested == 0 || requested & !supported != 0 {
        return None;
    }
    let labels: Vec<_> = choices
        .iter()
        .filter(|(raw, ..)| requested & bits(raw) != 0)
        .map(|(_, permission, label)| (*permission, *label))
        .collect();
    Some(labels)
}

fn visible_origin(
    browser: Option<&mut Browser>,
    requesting: Option<&CefString>,
    foreground: &AtomicBool,
) -> Option<String> {
    if !foreground.load(Ordering::Acquire) {
        return None;
    }
    let requesting = site_origin(&requesting?.to_string())?;
    let address = CefString::from(&browser?.main_frame()?.url()).to_string();
    let origin = address
        .contains("://")
        .then(|| site_origin(&address))
        .flatten()?;
    (requesting == origin).then_some(origin)
}

fn media_setting(
    context: Option<&RequestContext>,
    origin: &str,
    requested: u32,
) -> ContentSettingValues {
    use ContentSettingTypes as Kind;
    use ContentSettingValues as Value;
    use MediaAccessPermissionTypes as Media;
    let Some(context) = context else {
        return Value::BLOCK;
    };
    let origin = CefString::from(origin);
    let mut decision = Value::ALLOW;
    for (flag, kind) in [
        (Media::DEVICE_AUDIO_CAPTURE, Kind::MEDIASTREAM_MIC),
        (Media::DEVICE_VIDEO_CAPTURE, Kind::MEDIASTREAM_CAMERA),
    ] {
        if requested & u32::try_from(flag.get_raw()).unwrap_or(0) != 0 {
            let value = context.content_setting(Some(&origin), Some(&origin), kind);
            if value == Value::BLOCK {
                return Value::BLOCK;
            }
            if value != Value::ALLOW {
                decision = Value::ASK;
            }
        }
    }
    decision
}
