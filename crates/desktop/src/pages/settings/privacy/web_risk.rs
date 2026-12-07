use engine_cef::threats::{WebRiskProblem, WebRiskStatus};

use super::{PageSnapshot, form, row, submit};
use crate::{locale::t, pages::frame::esc};

pub(super) fn card(snap: &PageSnapshot) -> String {
    if snap.guest {
        return String::new();
    }
    let status = snap
        .web_risk
        .as_ref()
        .map_or(WebRiskStatus::Off, |risk| risk.status());
    let action = if snap.web_risk.as_ref().is_some_and(|risk| risk.has_key()) {
        submit(
            "web-risk-disable",
            "off",
            "privacy",
            "Turn off and remove key",
        )
    } else {
        String::new()
    };
    let label = esc(t("Google Web Risk API key"));
    let field = format!(
        r#"<input class="field" name="web-risk-key" type="password" aria-label="{label}" placeholder="{label}" autocomplete="off" spellcheck="false" maxlength="512" required>"#
    );
    let choose = form("web-risk-enable", "privacy", &field, "Save key and enable");
    row(
        "Also use Google Web Risk",
        "Sid sends only a matching hash prefix to Google. Your key is kept in this device’s credential store. Google can miss risky sites or flag safe ones. Requests use your Google Cloud project and may incur charges.",
        &format!(r#"<div class="control">{choose}{action}</div>"#),
    ) + &row("Google Web Risk status", status_text(status), "")
}

fn status_text(status: WebRiskStatus) -> &'static str {
    use WebRiskProblem as Problem;
    match status {
        WebRiskStatus::Off => "Off",
        WebRiskStatus::Loading => "Opening the credential store…",
        WebRiskStatus::Updating => "Downloading Google Web Risk lists…",
        WebRiskStatus::Ready => "Google Web Risk lists are ready.",
        WebRiskStatus::Error(Problem::Keychain) => "Could not access the Google Web Risk key.",
        WebRiskStatus::Error(Problem::Credentials) => {
            "Google refused this key. Check the Web Risk API and key restrictions in Google Cloud."
        }
        WebRiskStatus::Error(Problem::Quota) => {
            "Google Web Risk request limit reached. Sid will try again later."
        }
        WebRiskStatus::Error(Problem::Network) => {
            "Could not reach Google Web Risk. Sid will try again later."
        }
        WebRiskStatus::Error(Problem::Response | Problem::Checksum) => {
            "Could not verify the Google Web Risk lists. Sid will try again later."
        }
        WebRiskStatus::Error(Problem::Storage) => {
            "Could not save the Google Web Risk lists on this device."
        }
    }
}
