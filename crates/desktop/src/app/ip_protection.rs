use std::{
    collections::HashMap,
    io,
    sync::{Arc, Mutex, Weak},
    time::Duration,
};

use account::Account;
use browser_core::{IpProtection, IpProtectionMode};
use engine_cef::ProxyRoute;
use gpui::{App, Global, Timer};
use proxy_relay::{
    Upstream,
    sid::{Mode, Protection, Status, TokenProvider},
};
use url::Url;

use crate::{services::scoped_token::ScopedToken, window::BrowserWindow};

use super::{Profiles, directory, proxy::AppRoute, update_profiles};

const OFFLINE_PORT: u16 = 1;
const STATUS_TICK: Duration = Duration::from_secs(4);

pub(crate) enum Action {
    Mode(IpProtectionMode),
    Fallback(bool),
    Relay(String),
}

impl Action {
    pub(crate) fn parse(action: &str, value: &str) -> Option<Self> {
        match (action, value) {
            ("ip-protection-mode", value) => Some(Self::Mode(IpProtectionMode::parse(value)?)),
            ("ip-protection-fallback", "on") => Some(Self::Fallback(true)),
            ("ip-protection-fallback", "off") => Some(Self::Fallback(false)),
            ("ip-protection-relay", value) => Some(Self::Relay(value.to_owned())),
            _ => None,
        }
    }
}

#[derive(Clone, Default, Eq, PartialEq)]
pub(crate) struct View {
    pub(crate) settings: IpProtection,
    pub(crate) endpoint: String,
    pub(crate) signed_in: bool,
    pub(crate) custom_proxy: bool,
    pub(crate) status: Option<Status>,
    pub(crate) bytes: u64,
}

#[derive(Default)]
struct Store(HashMap<u64, Active>);
impl Global for Store {}

struct Active {
    route: AppRoute,
    protection: Option<Arc<Protection>>,
    tokens: Arc<Mutex<Option<Session>>>,
    last_status: Option<Status>,
}

struct Session {
    account: Weak<Account>,
    token: Arc<ScopedToken>,
}

fn config(profile: u64, cx: &App) -> IpProtection {
    directory(cx)
        .get(profile)
        .and_then(|identity| identity.ip_protection.clone())
        .unwrap_or_default()
}

fn has_proxy(profile: u64, cx: &App) -> bool {
    directory(cx)
        .get(profile)
        .is_some_and(|identity| identity.proxy.is_some())
}

pub(super) fn start(cx: &mut App) {
    cx.set_global(Store::default());
    let profiles: Vec<_> = directory(cx)
        .profiles()
        .iter()
        .filter(|profile| {
            profile
                .ip_protection
                .as_ref()
                .is_some_and(|settings| settings.mode != IpProtectionMode::Off)
        })
        .map(|profile| profile.id)
        .collect();
    for profile in profiles {
        prepare(profile, cx);
    }
    cx.spawn(async move |cx| {
        loop {
            Timer::after(STATUS_TICK).await;
            if cx.update(tick).is_err() {
                break;
            }
        }
    })
    .detach();
}

pub(crate) fn view(profile: u64, signed_in: bool, cx: &App) -> View {
    let settings = config(profile, cx);
    let endpoint = endpoint(&settings.relay).map_or_else(String::new, |url| url.to_string());
    let active = cx
        .try_global::<Store>()
        .and_then(|store| store.0.get(&profile));
    let protection = active.and_then(|entry| entry.protection.as_ref());
    let status = if let Some(protection) = protection {
        Some(if signed_in {
            protection.status()
        } else {
            Status::NeedToken
        })
    } else if settings.mode != IpProtectionMode::Off {
        Some(
            if active.is_some_and(|entry| entry.route == AppRoute::Direct) {
                Status::DirectFallback
            } else {
                Status::Unavailable
            },
        )
    } else {
        None
    };
    View {
        settings,
        endpoint,
        signed_in,
        custom_proxy: has_proxy(profile, cx),
        status,
        bytes: protection.map_or(0, |entry| entry.bytes()),
    }
}

pub(crate) fn route(profile: u64, cx: &App) -> Option<AppRoute> {
    cx.try_global::<Store>()?
        .0
        .get(&profile)
        .map(|entry| entry.route)
}

pub(crate) fn change(
    profile: u64,
    account: Option<&Arc<Account>>,
    action: Action,
    cx: &mut App,
) -> Result<(), &'static str> {
    let mut settings = config(profile, cx);
    match action {
        Action::Mode(mode) => {
            if mode != IpProtectionMode::Off {
                if has_proxy(profile, cx) {
                    return Err("Turn off the profile proxy before using IP protection.");
                }
                if account.is_none() {
                    return Err("Sign in to turn on IP protection.");
                }
                if endpoint(&settings.relay).is_none() {
                    return Err("Set up an HTTPS relay before turning on IP protection.");
                }
            }
            settings.mode = mode;
        }
        Action::Fallback(direct) => settings.direct_on_failure = direct,
        Action::Relay(value) => {
            let raw = value.trim();
            settings.relay = if raw.is_empty() {
                String::new()
            } else {
                endpoint(raw)
                    .ok_or("Enter an HTTPS relay address without a path.")?
                    .to_string()
            };
            if settings.mode != IpProtectionMode::Off && endpoint(&settings.relay).is_none() {
                return Err("Set up an HTTPS relay before turning on IP protection.");
            }
        }
    }
    update_profiles(cx, |directory| {
        directory.set_ip_protection(profile, settings)
    })
    .map_err(|_| "Could not save IP protection settings.")?;
    prepare(profile, cx);
    set_account(profile, account, cx);
    Ok(())
}

pub(crate) fn set_account(profile: u64, account: Option<&Arc<Account>>, cx: &App) {
    let Some(entry) = cx
        .try_global::<Store>()
        .and_then(|store| store.0.get(&profile))
    else {
        return;
    };
    let mut session = entry
        .tokens
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    if let Some(account) = account {
        let current = Arc::downgrade(account);
        if session
            .as_ref()
            .is_none_or(|last| !last.account.ptr_eq(&current))
        {
            *session = Some(Session {
                account: current,
                token: Arc::new(ScopedToken::new(account.clone(), "relay")),
            });
        }
    } else {
        *session = None;
    }
}

pub(crate) fn forget(profile: u64, cx: &mut App) {
    if cx.global_mut::<Store>().0.remove(&profile).is_some() {
        proxy_relay::stop(&relay_name(profile));
    }
}

fn prepare(profile: u64, cx: &mut App) {
    let settings = config(profile, cx);
    let mode = match settings.mode {
        IpProtectionMode::Trackers => Mode::Trackers {
            direct_on_failure: settings.direct_on_failure,
        },
        IpProtectionMode::All => Mode::All,
        IpProtectionMode::Off => {
            forget(profile, cx);
            if !has_proxy(profile, cx) {
                cx.global::<Profiles>()
                    .runtime
                    .set_proxy(profile, ProxyRoute::Direct);
            }
            return;
        }
    };
    if has_proxy(profile, cx) {
        forget(profile, cx);
        return;
    }
    let tokens: Arc<Mutex<Option<Session>>> = Arc::default();
    let closure = tokens.clone();
    let provider: Arc<TokenProvider> = Arc::new(move |rejected| {
        let token = closure
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .as_ref()
            .map(|session| session.token.clone())
            .ok_or(io::ErrorKind::PermissionDenied)?;
        token
            .get(rejected)
            .map_err(|_| io::ErrorKind::PermissionDenied.into())
    });
    let protection = endpoint(&settings.relay).and_then(|url| {
        let host = url.host_str()?.trim_matches(['[', ']']).to_owned();
        let port = url.port_or_known_default()?;
        Some(Arc::new(Protection::new(
            host,
            port,
            mode,
            engine_cef::shields::tracker_host,
            provider,
        )))
    });
    let relay = protection.and_then(|protection| {
        proxy_relay::start(&relay_name(profile), Upstream::sid(protection.clone()))
            .ok()
            .map(|port| (protection, port))
    });
    let (cef, app, protection) = match relay {
        Some((protection, port)) => (
            ProxyRoute::Protection(port),
            AppRoute::Relay(port),
            Some(protection),
        ),
        None if matches!(
            mode,
            Mode::Trackers {
                direct_on_failure: true
            }
        ) =>
        {
            (ProxyRoute::Direct, AppRoute::Direct, None)
        }
        None => (ProxyRoute::Protection(OFFLINE_PORT), AppRoute::Closed, None),
    };
    if protection.is_none() {
        proxy_relay::stop(&relay_name(profile));
    }
    cx.global_mut::<Store>().0.insert(
        profile,
        Active {
            route: app,
            protection,
            tokens,
            last_status: None,
        },
    );
    cx.global::<Profiles>().runtime.set_proxy(profile, cef);
}

fn tick(cx: &mut App) {
    let windows: Vec<_> = cx
        .windows()
        .into_iter()
        .filter_map(|window| window.downcast::<BrowserWindow>())
        .collect();
    let signed_in: HashMap<_, _> = windows
        .iter()
        .filter_map(|window| {
            let browser = window.read(cx).ok()?;
            Some((browser.profile_id?, browser.signed_in_account()?))
        })
        .collect();
    let profiles: Vec<_> = cx.global::<Store>().0.keys().copied().collect();
    for profile in profiles {
        set_account(profile, signed_in.get(&profile), cx);
    }
    let store = cx.global_mut::<Store>();
    let changed: Vec<_> = store
        .0
        .iter_mut()
        .filter_map(|(profile, active)| {
            let protection = active.protection.as_ref()?;
            let current = protection.status();
            (active.last_status.replace(current) != Some(current)).then_some(*profile)
        })
        .collect();
    for window in windows {
        let _ = window.update(cx, |browser, _, cx| {
            if browser
                .profile_id
                .is_some_and(|profile| changed.contains(&profile))
            {
                browser.refresh_ip_protection(cx);
            }
        });
    }
}

fn endpoint(value: &str) -> Option<Url> {
    let address = value.trim();
    let address = if address.is_empty() {
        option_env!("SID_RELAY_URL")?
    } else {
        address
    };
    let url = Url::parse(address).ok()?;
    (address.len() <= 400
        && !address.contains('\\')
        && url.scheme() == "https"
        && url.has_host()
        && url.path() == "/"
        && url.username().is_empty()
        && url.password().is_none()
        && url.query().is_none()
        && url.fragment().is_none()
        && url.port_or_known_default() != Some(0))
    .then_some(url)
}

fn relay_name(profile: u64) -> String {
    format!("ip-protection-{profile}")
}

#[cfg(test)]
mod tests {
    use super::endpoint;

    #[test]
    fn the_relay_origin_requires_tls_and_excludes_credentials() {
        assert_eq!(
            endpoint("https://relay.example:8443").unwrap().port(),
            Some(8443)
        );
        for bad in [
            "http://127.0.0.1:8443",
            "https://relay.example/path",
            "https://user@relay.example",
            "https://relay.example?token=abc",
            "https://relay.example:0",
        ] {
            assert!(endpoint(bad).is_none(), "{bad}");
        }
    }
}
