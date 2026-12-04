use crate::pages::PageSnapshot;

use super::toggle;

impl PageSnapshot {
    pub(super) fn change_lasso(&mut self, action: &str, value: &str) -> bool {
        let lasso = &mut self.preferences.lasso;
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
            "lasso-reset" if value == "confirm" => *lasso = Default::default(),
            _ => return false,
        }
        true
    }
}
