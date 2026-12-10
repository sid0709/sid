//! The words, the safety checks and the secrets of a step.

use super::*;

impl Step {
    pub fn line(&self) -> Line<'_> {
        match &self.action {
            Action::Navigate { url } => Line::Go(url),
            Action::Click { target } => Line::Click(target.label()),
            Action::Type {
                target,
                secret: true,
                ..
            } => Line::TypeSecret(target.label()),
            Action::Type { target, text, .. } => Line::Type(target.label(), text),
            Action::Select { target, value } => Line::Choose(target.label(), value),
            Action::Scroll { .. } => Line::Scroll,
            Action::Wait { ms } => Line::Wait(*ms),
            Action::Key { keys } => Line::Key(keys),
        }
    }

    /// Whether replay stops at this step for the person, and why.
    pub fn pause(&self) -> Option<Pause> {
        match &self.action {
            Action::Type { secret: true, .. } => Some(Pause::Secret),
            Action::Type { target, .. } if target.is_secret() => Some(Pause::Secret),
            Action::Click { target } => [&target.name, &target.text]
                .into_iter()
                .find_map(|text| sensitive::of_name(text))
                .or_else(|| {
                    // A button that submits, on a page that is a checkout or a sign-in.
                    let submits = matches!(target.input.as_str(), "submit" | "image")
                        || (target.tag == "button" && target.role != "link");
                    sensitive::of_url(&self.page).filter(|_| submits)
                })
                .map(Pause::Serious),
            Action::Key { keys } if keys.to_lowercase().contains("enter") => {
                sensitive::of_url(&self.page).map(Pause::Serious)
            }
            _ => None,
        }
    }

    /// Makes the step safe to keep: lengths are bounded and a secret field keeps no text.
    pub(super) fn tidy(&mut self) -> bool {
        self.page = clip(self.page.trim(), 600);
        match &mut self.action {
            Action::Navigate { url } => match crate::web_address(url) {
                Some(address) if address != crate::NEW_TAB => *url = clip(&address, 2_000),
                _ => return false,
            },
            Action::Click { target } => target.tidy(),
            Action::Type {
                target,
                text,
                secret,
            } => {
                target.tidy();
                if *secret || target.is_secret() {
                    *secret = true;
                    text.clear();
                } else {
                    *text = clip(text, TEXT_CHARS);
                }
            }
            Action::Select { target, value } => {
                target.tidy();
                *value = clip(value.trim(), FIELD_CHARS);
            }
            Action::Scroll { y } => *y = (*y).clamp(0, 10_000_000),
            Action::Wait { ms } => *ms = (*ms).min(60_000),
            Action::Key { keys } => {
                *keys = clip(keys.trim(), 60);
                if keys.is_empty() {
                    return false;
                }
            }
        }
        true
    }
}
