use browser_core::{LassoHotkey, LassoMode, LassoPreferences, LassoShortcut};

use super::{Field, toggle};
use crate::pages::PageSnapshot;

impl PageSnapshot {
    pub(super) fn change_lasso(&mut self, action: &str, field: Field<'_>) -> bool {
        let lasso = &mut self.preferences.lasso;
        let value = field("value");
        match action {
            "lasso-selection" | "lasso-area" => {
                let Some(enabled) = toggle(value) else {
                    return false;
                };
                if action == "lasso-selection" {
                    lasso.selection = enabled;
                } else {
                    lasso.area = enabled;
                }
            }
            "lasso-hotkey" => {
                let Some(key) = LassoHotkey::from_key(value) else {
                    return false;
                };
                lasso.hotkey = key;
            }
            "lasso-text-prompt" | "lasso-area-prompt" => {
                let prompt = value.trim();
                if prompt.is_empty() || prompt.len() > 350 {
                    return false;
                }
                if action == "lasso-text-prompt" {
                    lasso.selection_prompt = prompt.into();
                } else {
                    lasso.area_prompt = prompt.into();
                }
            }
            "lasso-save-shortcut" => return save(lasso, field),
            "lasso-remove-shortcut" => {
                let Ok(id) = value.parse::<u32>() else {
                    return false;
                };
                let count = lasso.shortcuts.len();
                lasso.shortcuts.retain(|shortcut| shortcut.id != id);
                return count != lasso.shortcuts.len();
            }
            "lasso-reset" if value == "confirm" => {
                let defaults = LassoPreferences::default();
                lasso.shortcuts = defaults.shortcuts;
                lasso.next_shortcut = defaults.next_shortcut;
            }
            _ => return false,
        }
        true
    }
}

fn save(lasso: &mut LassoPreferences, field: Field<'_>) -> bool {
    let Some(mode) = LassoMode::from_key(field("mode")) else {
        return false;
    };
    let id = field("id");
    let existing = id.parse::<u32>().ok().and_then(|id| {
        lasso
            .shortcuts
            .iter()
            .position(|item| item.id == id && item.mode == mode)
    });
    let id = if let Some(index) = existing {
        lasso.shortcuts[index].id
    } else {
        if !id.is_empty()
            || lasso
                .shortcuts
                .iter()
                .filter(|item| item.mode == mode)
                .count()
                >= 8
        {
            return false;
        }
        let Some(id) = lasso
            .shortcuts
            .iter()
            .map(|item| item.id)
            .max()
            .unwrap_or_default()
            .checked_add(1)
        else {
            return false;
        };
        id.max(lasso.next_shortcut)
    };
    let Some(mut shortcut) = LassoShortcut::new(
        id,
        mode,
        field("name"),
        field("value"),
        field("copy") == "on",
    ) else {
        return false;
    };
    if let Some(index) = existing {
        shortcut.prefer_page_code = lasso.shortcuts[index].prefer_page_code;
        lasso.shortcuts[index] = shortcut;
    } else if let Some(next) = id.checked_add(1) {
        lasso.shortcuts.push(shortcut);
        lasso.next_shortcut = next;
    } else {
        return false;
    }
    true
}
