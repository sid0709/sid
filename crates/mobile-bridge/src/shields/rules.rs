//! The Safari content blocker rules made from the lists.

use super::*;

#[uniffi::export]
impl MobileShields {
    /// Makes the Safari content blocker rules from the lists on disk, in two files (rules for
    /// requests, and rules that hide elements, so that each stays within Safari's limit of
    /// rules a list), and returns them. Rules that are up to date are not made again. Takes a
    /// while: never on the main thread. Empty when no list is there yet.
    pub fn build_rule_lists(&self) -> Vec<MobileRuleList> {
        let texts = self.texts();
        if texts.is_empty() {
            return Vec::new();
        }
        let revision = revision_of(&texts);
        if let Some(kept) = self.kept_rule_lists(&revision) {
            return kept;
        }
        let texts: Vec<String> = texts.into_iter().map(|(_, text)| text).collect();
        let dir = self.rules_dir();
        let mut built = Vec::new();
        for (id, types) in [
            ("network", RuleTypes::NetworkOnly),
            ("cosmetic", RuleTypes::CosmeticOnly),
        ] {
            let Some(rules) = convert(&texts, types) else {
                return Vec::new();
            };
            let rules = fit(rules, MOST_RULES);
            let path = dir.join(format!("{id}.json"));
            let written = serde_json::to_vec(&rules)
                .map_err(std::io::Error::other)
                .and_then(|json| files::write_atomic(&path, &json));
            if let Err(error) = written {
                eprintln!("Sid: could not keep the blocker's rules: {error}");
                return Vec::new();
            }
            built.push(MobileRuleList {
                id: id.to_owned(),
                revision: revision.clone(),
                path: path.to_string_lossy().into_owned(),
                rules: u32::try_from(rules.len()).unwrap_or(u32::MAX),
            });
        }
        if let Err(error) = files::save_json(&dir.join("manifest.json"), &built) {
            eprintln!("Sid: could not keep the blocker's rules: {error}");
        }
        built
    }
}

impl MobileShields {
    /// The rule lists made earlier from the same lists, if they are all still there.
    fn kept_rule_lists(&self, revision: &str) -> Option<Vec<MobileRuleList>> {
        let kept: Vec<MobileRuleList> = files::load_json(&self.rules_dir().join("manifest.json"));
        (kept.len() == 2
            && kept
                .iter()
                .all(|list| list.revision == revision && Path::new(&list.path).exists()))
        .then_some(kept)
    }
}

/// Rules for the lists' text of one kind.
pub(super) fn convert(texts: &[String], types: RuleTypes) -> Option<Vec<CbRule>> {
    let mut set = FilterSet::new(true);
    for text in texts {
        set.add_filter_list(
            text.clone(),
            ParseOptions {
                rule_types: types,
                ..ParseOptions::default()
            },
        );
    }
    set.into_content_blocking().ok().map(|(rules, _)| rules)
}

/// At most `most` rules. The rules that cancel earlier ones (exceptions) come last and are all
/// kept; the others are cut from the end, so that no exception is left without its rule's place.
pub(super) fn fit(rules: Vec<CbRule>, most: usize) -> Vec<CbRule> {
    if rules.len() <= most {
        return rules;
    }
    let exceptions = rules
        .iter()
        .filter(|rule| rule.action.typ == CbType::IgnorePreviousRules)
        .count();
    let room = most.saturating_sub(exceptions);
    let mut blocks = 0;
    rules
        .into_iter()
        .filter(|rule| {
            if rule.action.typ == CbType::IgnorePreviousRules {
                return true;
            }
            blocks += 1;
            blocks <= room
        })
        .collect()
}

/// Names the lists' content: the same texts and the same way of making rules give the same name.
fn revision_of(texts: &[(&str, String)]) -> String {
    // FNV-1a over what the lists say; it only has to change when they do.
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut feed = |bytes: &[u8]| {
        for byte in bytes {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    };
    feed(&RULES_VERSION.to_le_bytes());
    for (id, text) in texts {
        feed(id.as_bytes());
        feed(&text.len().to_le_bytes());
        feed(text.as_bytes());
    }
    format!("{hash:016x}")
}
