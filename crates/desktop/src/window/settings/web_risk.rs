use std::{path::Path, path::PathBuf};

use engine_cef::{
    Engine,
    threats::{WebRisk, WebRiskProblem},
};
use gpui::{AppContext as _, Context, Window};
use zeroize::Zeroizing;

use crate::{private_data, window::BrowserWindow};

impl BrowserWindow {
    pub(in crate::window) fn load_web_risk(
        engine: &Engine,
        folder: Option<&Path>,
        cx: &Context<Self>,
    ) {
        let Some((service, folder)) = engine.web_risk().zip(folder.map(Path::to_path_buf)) else {
            return;
        };
        if service.begin_configuration(true) {
            cx.background_spawn(async move {
                let key = private_data::web_risk_key(&folder).map_err(|_| WebRiskProblem::Keychain);
                let _ = service.finish_configuration(folder, key);
            })
            .detach();
        }
    }

    pub(super) fn set_web_risk(
        &mut self,
        key: Option<Zeroizing<String>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((service, folder)) = self.web_risk_config() else {
            return;
        };
        if !service.begin_configuration(false) {
            self.internal_pages.status(
                "Sid is opening the credential store. Try again in a moment.",
                true,
            );
            self.refresh_settings_page();
            return;
        }
        let enable = key.is_some();
        let update = cx.background_spawn(async move {
            let result =
                private_data::set_web_risk_key(&folder, key.as_deref().map(String::as_str))
                    .map(|()| key)
                    .map_err(|_| WebRiskProblem::Keychain);
            service.finish_configuration(folder, result)
        });
        cx.spawn_in(window, async move |view, cx| {
            let outcome = update.await;
            let _ = view.update_in(cx, |view, _, cx| {
                let message = match outcome {
                    Ok(()) if enable => "Google Web Risk is enabled for this profile.",
                    Ok(()) => "Google Web Risk is off for this profile.",
                    Err(_) => "Could not change the Google Web Risk key.",
                };
                view.internal_pages.status(message, outcome.is_err());
                view.publish_internal_pages(cx);
                view.refresh_settings_page();
                cx.notify();
            });
        })
        .detach();
    }

    fn web_risk_config(&self) -> Option<(WebRisk, PathBuf)> {
        if self.kind.is_private() {
            return None;
        }
        let folder = self.session_file.as_deref()?.parent()?.to_path_buf();
        Some((self.engine.web_risk()?, folder))
    }
}
