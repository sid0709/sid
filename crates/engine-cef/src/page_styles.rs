//! Style rules Sid adds to web pages as they load: a ring around the focused element for
//! those who turn it on, and the elements a person hid on a site. They go in a constructed
//! style sheet, one rule at a time, so a rule that does not parse costs only itself and none
//! can carry another in with it.

use std::{
    collections::BTreeMap,
    sync::{
        RwLock,
        atomic::{AtomicBool, Ordering},
    },
};

const FOCUS_RING: &str = ":focus{outline:3px solid #3d6cf5!important;outline-offset:2px!important}";

#[derive(Default)]
pub(crate) struct PageStyles {
    pub(crate) focus: AtomicBool,
    /// Selectors of hidden elements, by host.
    hidden: RwLock<BTreeMap<String, Vec<String>>>,
}

impl PageStyles {
    pub(crate) fn set_hidden(&self, hidden: &BTreeMap<String, Vec<String>>) {
        if let Ok(mut current) = self.hidden.write() {
            current.clone_from(hidden);
        }
    }

    /// The script that adds the page's rules, when it has any.
    pub(crate) fn script_for(&self, address: &str) -> Option<String> {
        let host = url::Url::parse(address)
            .ok()
            .filter(|url| matches!(url.scheme(), "http" | "https"))?
            .host_str()?
            .to_ascii_lowercase();
        let hidden = self
            .hidden
            .read()
            .ok()
            .and_then(|hidden| hidden.get(&host).cloned())
            .unwrap_or_default();
        style_script(&rules(self.focus.load(Ordering::Relaxed), &hidden))
    }
}

fn rules(focus: bool, hidden: &[String]) -> Vec<String> {
    let mut rules: Vec<String> = hidden
        .iter()
        .filter(|selector| !selector.trim().is_empty())
        .map(|selector| format!("{selector}{{display:none!important}}"))
        .collect();
    if focus {
        rules.push(FOCUS_RING.to_owned());
    }
    rules
}

fn style_script(rules: &[String]) -> Option<String> {
    if rules.is_empty() {
        return None;
    }
    let rules = serde_json::to_string(rules).ok()?;
    Some(format!(
        "(function(rules){{try{{var sheet=new CSSStyleSheet();rules.forEach(function(rule){{\
         try{{sheet.insertRule(rule,sheet.cssRules.length);}}catch(e){{}}}});\
         document.adoptedStyleSheets=document.adoptedStyleSheets.concat([sheet]);}}catch(e){{}}}})({rules});"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_elements_and_the_focus_ring_become_rules() {
        assert_eq!(
            rules(true, &["#promo".into(), " ".into()]),
            ["#promo{display:none!important}", FOCUS_RING]
        );
        assert!(rules(false, &[]).is_empty());
    }

    #[test]
    fn rules_go_to_the_page_as_one_string_each() {
        let script = style_script(&["a\"}</script>{display:none}".into()]).unwrap();
        assert!(script.contains(r#"["a\"}</script>{display:none}"]"#));
        assert!(style_script(&[]).is_none());
    }

    #[test]
    fn only_the_sites_own_rules_apply() {
        let styles = PageStyles::default();
        styles.set_hidden(&BTreeMap::from([(
            "example.com".to_owned(),
            vec!["#promo".to_owned()],
        )]));
        assert!(
            styles
                .script_for("https://example.com/a")
                .unwrap()
                .contains("#promo")
        );
        assert!(styles.script_for("https://other.example/").is_none());
        assert!(styles.script_for("sid://settings").is_none());
        styles.focus.store(true, Ordering::Relaxed);
        assert!(
            styles
                .script_for("https://other.example/")
                .unwrap()
                .contains(":focus")
        );
    }
}
