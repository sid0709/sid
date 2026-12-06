//! What a run that nobody is watching may do. The rule is the whole point of scheduled runs:
//! reading is free, going somewhere is checked against the sites the task names, and anything that
//! could change a page or send something waits for the owner's yes.
//!
//! * Free: waiting, scrolling, hovering, reading, and a click on a link that the model did not
//!   flag as committing and whose name is not a serious one (a payment, a sign-in, a deletion).
//! * Checked against the sites: opening an address, going back, a web search. Outside the list the
//!   action is refused (the model is told so and may go on another way); it is never queued.
//! * Asked about: every other click, typing, keys, choosing an option, dragging and uploading.
//!   The run pauses until the owner decides.
//!
//! The policy is pure. The browser asks it before it acts (`TabBrowser::act`), with what it knows
//! of the action and of the page.

use crate::sensitive::{self, Sensitivity};

/// What an action is, as far as the policy cares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step<'a> {
    Wait,
    Scroll,
    Hover,
    Read,
    /// A click on a control: its role and name on the page's map, and whether the model said the
    /// click commits something (goes on, sends, pays).
    Click {
        role: &'a str,
        name: &'a str,
        commits: bool,
    },
    /// Opening an address.
    Navigate {
        url: &'a str,
    },
    Back,
    /// A web search, with the address of its results page.
    Search {
        url: &'a str,
    },
    Type,
    Key,
    Choose,
    Drag,
    Upload,
}

/// What the policy says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Allow,
    Refuse(Refusal),
    Ask(Ask),
}

/// Why an action was refused outright.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The address is not on one of the task's sites.
    OutsideSites,
    /// The address is not a web page.
    NotWeb,
}

impl Refusal {
    /// What the model is told, in English (it is sent to the model, not shown).
    pub fn message(self) -> &'static str {
        match self {
            Self::OutsideSites => {
                "not run: this scheduled task may only use the sites it names, and that address is on another site"
            }
            Self::NotWeb => "not run: a scheduled task only opens web pages",
        }
    }
}

/// Why an action waits for the owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    Click,
    Type,
    Key,
    Choose,
    Drag,
    Upload,
    /// A click the model said commits something.
    Committing,
    /// A click on a control that is about something serious.
    Serious(Sensitivity),
}

impl Ask {
    /// What the owner is told is waiting, in English words the caller translates.
    pub fn words(self) -> &'static str {
        match self {
            Self::Click => "Click a button",
            Self::Type => "Type into the page",
            Self::Key => "Press keys",
            Self::Choose => "Choose an option",
            Self::Drag => "Drag on the page",
            Self::Upload => "Attach a file",
            Self::Committing => "Click something that goes through",
            Self::Serious(kind) => kind.words(),
        }
    }
}

/// What the policy says of `step` on the page at `page` (an address; empty when not known yet),
/// for a task that may use `sites`.
pub fn judge(step: Step<'_>, page: &str, sites: &[String]) -> Verdict {
    match step {
        Step::Wait | Step::Scroll | Step::Hover | Step::Read | Step::Back => Verdict::Allow,
        Step::Navigate { url } | Step::Search { url } => match web_host(url) {
            None => Verdict::Refuse(Refusal::NotWeb),
            Some(host) if host_allowed(sites, &host) => Verdict::Allow,
            Some(_) => Verdict::Refuse(Refusal::OutsideSites),
        },
        Step::Click {
            role,
            name,
            commits,
        } => {
            if let Some(kind) = sensitive::of_name(name) {
                // Even a plain link named "Log out" or "Delete account" is not a free click.
                return Verdict::Ask(Ask::Serious(kind));
            }
            if commits {
                Verdict::Ask(Ask::Committing)
            } else if !role.eq_ignore_ascii_case("link") {
                Verdict::Ask(Ask::Click)
            } else if let Some(kind) = sensitive::of_url(page) {
                // Even a plain link is not free on a checkout, a sign-in or a deletion page.
                Verdict::Ask(Ask::Serious(kind))
            } else {
                Verdict::Allow
            }
        }
        Step::Type => Verdict::Ask(Ask::Type),
        Step::Key => Verdict::Ask(Ask::Key),
        Step::Choose => Verdict::Ask(Ask::Choose),
        Step::Drag => Verdict::Ask(Ask::Drag),
        Step::Upload => Verdict::Ask(Ask::Upload),
    }
}

/// The host of a web address, lower case with no `www.`; none for anything but http and https.
pub fn web_host(address: &str) -> Option<String> {
    let parsed = url::Url::parse(address).ok()?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return None;
    }
    let host = parsed.host_str()?.trim_end_matches('.').to_lowercase();
    Some(host.strip_prefix("www.").map(str::to_owned).unwrap_or(host))
}

/// Whether the page at `address` is on one of the task's sites.
pub fn address_allowed(sites: &[String], address: &str) -> bool {
    web_host(address).is_some_and(|host| host_allowed(sites, &host))
}

/// Whether `host` is one of the sites or a subdomain of one.
fn host_allowed(sites: &[String], host: &str) -> bool {
    sites.iter().any(|site| {
        host == site
            || host
                .strip_suffix(site.as_str())
                .is_some_and(|rest| rest.ends_with('.'))
    })
}

/// A site as a task keeps it, from what a person typed (`https://www.Weather.example/seoul`,
/// `weather.example`): the host in lower case with no `www.`. None when it is not a host a task
/// may use.
pub fn site_host(input: &str) -> Option<String> {
    let input = input.trim();
    if input.is_empty() || input.len() > 253 || input.contains(char::is_whitespace) {
        return None;
    }
    let address = if input.contains("://") {
        input.to_owned()
    } else {
        format!("https://{input}")
    };
    let host = web_host(&address)?;
    let valid = host.contains('.') || host == "localhost";
    valid.then_some(host)
}

/// The address a run of a task starts at: its first site.
pub fn start_address(sites: &[String]) -> Option<String> {
    sites.first().map(|site| format!("https://{site}/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sites(list: &[&str]) -> Vec<String> {
        list.iter().map(|site| (*site).to_owned()).collect()
    }

    fn click<'a>(role: &'a str, name: &'a str, commits: bool) -> Step<'a> {
        Step::Click {
            role,
            name,
            commits,
        }
    }

    #[test]
    fn reading_is_free() {
        let none = sites(&[]);
        for step in [
            Step::Wait,
            Step::Scroll,
            Step::Hover,
            Step::Read,
            Step::Back,
        ] {
            assert_eq!(judge(step, "", &none), Verdict::Allow, "{step:?}");
        }
    }

    #[test]
    fn a_plain_link_is_free_and_any_other_click_waits() {
        let list = sites(&["weather.example"]);
        assert_eq!(
            judge(click("link", "Seoul", false), "", &list),
            Verdict::Allow
        );
        assert_eq!(
            judge(click("button", "Show more", false), "", &list),
            Verdict::Ask(Ask::Click)
        );
        assert_eq!(
            judge(click("checkbox", "Remember me", false), "", &list),
            Verdict::Ask(Ask::Click)
        );
        // A link the model says commits something waits.
        assert_eq!(
            judge(click("link", "Continue", true), "", &list),
            Verdict::Ask(Ask::Committing)
        );
    }

    #[test]
    fn a_serious_name_waits_even_on_a_link() {
        let list = sites(&["shop.example"]);
        assert_eq!(
            judge(click("link", "Log out", false), "", &list),
            Verdict::Ask(Ask::Serious(Sensitivity::Login))
        );
        assert_eq!(
            judge(click("link", "결제하기", false), "", &list),
            Verdict::Ask(Ask::Serious(Sensitivity::Payment))
        );
        assert_eq!(
            judge(click("button", "Delete account", true), "", &list),
            Verdict::Ask(Ask::Serious(Sensitivity::Delete))
        );
    }

    #[test]
    fn a_plain_link_waits_on_a_checkout_page() {
        let list = sites(&["shop.example"]);
        assert_eq!(
            judge(
                click("link", "Terms", false),
                "https://shop.example/cart/checkout",
                &list
            ),
            Verdict::Ask(Ask::Serious(Sensitivity::Payment))
        );
        assert_eq!(
            judge(
                click("link", "Terms", false),
                "https://shop.example/help",
                &list
            ),
            Verdict::Allow
        );
    }

    #[test]
    fn typing_keys_choices_drags_and_uploads_wait() {
        let list = sites(&["a.example"]);
        assert_eq!(judge(Step::Type, "", &list), Verdict::Ask(Ask::Type));
        assert_eq!(judge(Step::Key, "", &list), Verdict::Ask(Ask::Key));
        assert_eq!(judge(Step::Choose, "", &list), Verdict::Ask(Ask::Choose));
        assert_eq!(judge(Step::Drag, "", &list), Verdict::Ask(Ask::Drag));
        assert_eq!(judge(Step::Upload, "", &list), Verdict::Ask(Ask::Upload));
    }

    #[test]
    fn going_somewhere_is_checked_against_the_sites_and_refused_outside_them() {
        let list = sites(&["weather.example", "news.example.org"]);
        let go = |url| judge(Step::Navigate { url }, "", &list);
        assert_eq!(go("https://weather.example/seoul"), Verdict::Allow);
        assert_eq!(go("https://www.weather.example/seoul"), Verdict::Allow);
        assert_eq!(go("https://forecast.weather.example/"), Verdict::Allow);
        assert_eq!(go("http://news.example.org:8080/a"), Verdict::Allow);
        assert_eq!(
            go("https://evil.example/"),
            Verdict::Refuse(Refusal::OutsideSites)
        );
        // A look-alike that only ends with the same letters is another site.
        assert_eq!(
            go("https://notweather.example/"),
            Verdict::Refuse(Refusal::OutsideSites)
        );
        assert_eq!(
            go("https://weather.example.evil.example/"),
            Verdict::Refuse(Refusal::OutsideSites)
        );
        assert_eq!(
            go("https://user@evil.example/@weather.example"),
            Verdict::Refuse(Refusal::OutsideSites)
        );
        assert_eq!(go("file:///etc/passwd"), Verdict::Refuse(Refusal::NotWeb));
        assert_eq!(go("javascript:alert(1)"), Verdict::Refuse(Refusal::NotWeb));
        assert_eq!(go("not an address"), Verdict::Refuse(Refusal::NotWeb));
    }

    #[test]
    fn a_search_is_a_visit_to_the_search_engine() {
        let with = sites(&["google.com"]);
        let without = sites(&["weather.example"]);
        let search = Step::Search {
            url: "https://www.google.com/search?q=weather",
        };
        assert_eq!(judge(search, "", &with), Verdict::Allow);
        assert_eq!(
            judge(search, "", &without),
            Verdict::Refuse(Refusal::OutsideSites)
        );
    }

    #[test]
    fn a_task_with_no_site_goes_nowhere() {
        let go = Step::Navigate {
            url: "https://weather.example/",
        };
        assert_eq!(
            judge(go, "", &sites(&[])),
            Verdict::Refuse(Refusal::OutsideSites)
        );
    }

    #[test]
    fn sites_are_kept_as_plain_hosts() {
        assert_eq!(
            site_host("https://www.Weather.example/seoul?x=1"),
            Some("weather.example".into())
        );
        assert_eq!(site_host("weather.example"), Some("weather.example".into()));
        assert_eq!(
            site_host("  news.example.org "),
            Some("news.example.org".into())
        );
        assert_eq!(site_host("localhost"), Some("localhost".into()));
        for bad in [
            "",
            "intranet",
            "two words.example",
            "ftp://files.example/",
            "a b",
        ] {
            assert_eq!(site_host(bad), None, "{bad:?}");
        }
        assert!(address_allowed(
            &sites(&["weather.example"]),
            "https://m.weather.example/x"
        ));
        assert!(!address_allowed(
            &sites(&["weather.example"]),
            "about:blank"
        ));
        assert_eq!(
            start_address(&sites(&["weather.example", "b.example"])),
            Some("https://weather.example/".into())
        );
        assert_eq!(start_address(&[]), None);
    }
}
