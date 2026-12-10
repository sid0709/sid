use super::*;

const RULES: &str = "||ads.example^\n||tracker.example^$third-party\n@@||ads.example/allowed^\nexample.org##.banner\n##.generic\n";

fn padded(rules: &str) -> String {
    // A list shorter than a real one is taken for an error page.
    format!(
        "! Title: Test\n{rules}{}",
        "! padding line to make the list long enough\n".repeat(40)
    )
}

fn shields_in(folder: &Path) -> MobileShields {
    MobileShields::new(folder.to_string_lossy().into_owned())
}

#[test]
fn the_lists_are_the_desktops() {
    let lists = filter_lists();
    assert_eq!(lists.len(), 4);
    assert!(lists.iter().all(|list| list.url.starts_with("https://")));
    let mut ids: Vec<_> = lists.iter().map(|list| list.id.as_str()).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), 4);
    assert!(lists.iter().any(|list| list.id == "cookie-notices"));
}

#[test]
fn blocking_is_on_everywhere_but_the_sites_turned_off_and_that_is_kept() {
    let folder = tempfile::tempdir().unwrap();
    let shields = shields_in(folder.path());
    assert!(shields.enabled());
    assert!(shields.blocking_for("https://news.example/a".into()));
    assert!(
        !shields.blocking_for("about:blank".into()),
        "no website, nothing to block"
    );
    shields.set_site_blocking("https://www.news.example/a".into(), false);
    assert!(!shields.blocking_for("https://news.example/b".into()));
    assert!(
        !shields.blocking_for("https://sub.news.example/".into()),
        "a site above it"
    );
    assert!(shields.blocking_for("https://other.example/".into()));
    assert_eq!(shields.allowed_sites(), ["news.example"]);

    let reopened = shields_in(folder.path());
    assert!(!reopened.blocking_for("https://news.example/".into()));
    reopened.set_site_blocking("https://news.example/".into(), true);
    reopened.set_enabled(false);
    let again = shields_in(folder.path());
    assert!(!again.enabled());
    assert!(!again.blocking_for("https://other.example/".into()));
    assert!(again.allowed_sites().is_empty());
}

#[test]
fn lists_are_fetched_when_missing_or_a_day_old_and_kept_only_whole() {
    let folder = tempfile::tempdir().unwrap();
    let shields = shields_in(folder.path());
    assert_eq!(shields.lists_to_fetch().len(), 4);
    assert!(
        shields
            .lists_to_fetch()
            .iter()
            .all(|request| request.etag.is_none())
    );
    assert!(!shields.has_lists());

    assert!(
        !shields.store_list("easylist".into(), "short".into(), None),
        "an error page"
    );
    assert!(
        !shields.store_list("../evil".into(), padded(RULES), None),
        "not a list of ours"
    );
    for list in filter_lists() {
        assert!(shields.store_list(list.id, padded(RULES), Some("\"tag\"".into())));
    }
    shields.lists_checked();
    assert!(shields.has_lists());
    assert!(shields.lists_to_fetch().is_empty(), "all lists, fresh");

    // A day later the lists are asked for again, with their tags.
    {
        let mut saved = shields.saved();
        saved.updated = Some(now() - UPDATE_EVERY - 10);
    }
    let due = shields.lists_to_fetch();
    assert_eq!(due.len(), 4);
    assert!(
        due.iter()
            .all(|request| request.etag.as_deref() == Some("\"tag\""))
    );
    // A list that is gone from the disk is fetched whole and at once.
    fs::remove_file(folder.path().join("easyprivacy.txt")).unwrap();
    shields.lists_checked();
    let due = shields.lists_to_fetch();
    assert_eq!(due.len(), 4);
    assert!(
        due.iter()
            .find(|request| request.id == "easyprivacy")
            .unwrap()
            .etag
            .is_none()
    );
    assert_eq!(
        shields_in(folder.path()).last_checked(),
        shields.last_checked()
    );
}

#[test]
fn the_engine_blocks_requests_and_hides_what_ads_leave() {
    let folder = tempfile::tempdir().unwrap();
    let shields = shields_in(folder.path());
    assert!(
        !shields.rebuild_engine() && !shields.load_engine(),
        "no list yet"
    );
    assert!(shields.store_list("easylist".into(), padded(RULES), None));
    assert!(shields.load_engine());
    let blocks = |address: &str, page: &str, kind: &str| {
        shields.should_block(address.into(), page.into(), kind.into())
    };
    assert!(blocks(
        "https://ads.example/a.js",
        "https://news.example/",
        "script"
    ));
    assert!(
        !blocks(
            "https://ads.example/allowed/a.js",
            "https://news.example/",
            "script"
        ),
        "an exception"
    );
    assert!(!blocks(
        "https://fine.example/a.js",
        "https://news.example/",
        "script"
    ));
    assert!(blocks(
        "https://tracker.example/t.gif",
        "https://news.example/",
        "image"
    ));
    assert!(
        !blocks(
            "https://tracker.example/t.gif",
            "https://tracker.example/",
            "image"
        ),
        "first party"
    );
    assert!(!blocks(
        "data:text/plain,hi",
        "https://news.example/",
        "other"
    ));
    shields.set_site_blocking("https://news.example/".into(), false);
    assert!(
        !blocks(
            "https://ads.example/a.js",
            "https://news.example/",
            "script"
        ),
        "site let through"
    );
    shields.set_site_blocking("https://news.example/".into(), true);
    shields.set_enabled(false);
    assert!(
        !blocks(
            "https://ads.example/a.js",
            "https://news.example/",
            "script"
        ),
        "all off"
    );
    shields.set_enabled(true);

    let script = shields
        .hiding_script("https://example.org/page".into())
        .unwrap();
    assert!(script.contains(".banner{display:none!important}"));
    assert!(!script.contains(".generic"), "generic rules are left out");
    assert!(
        shields
            .hiding_script("https://other.example/".into())
            .is_none()
    );
    assert!(shields.hiding_script("about:blank".into()).is_none());

    // The kept engine starts without the lists.
    fs::remove_file(folder.path().join("easylist.txt")).unwrap();
    let restarted = shields_in(folder.path());
    assert!(restarted.load_engine());
    assert!(restarted.should_block(
        "https://ads.example/a.js".into(),
        "https://news.example/".into(),
        "script".into()
    ));
}

#[test]
fn the_rules_for_safari_are_made_once_and_again_when_a_list_changes() {
    let folder = tempfile::tempdir().unwrap();
    let shields = shields_in(folder.path());
    assert!(shields.build_rule_lists().is_empty(), "no list yet");
    assert!(shields.store_list("easylist".into(), padded(RULES), None));
    let lists = shields.build_rule_lists();
    assert_eq!(
        lists
            .iter()
            .map(|list| list.id.as_str())
            .collect::<Vec<_>>(),
        ["network", "cosmetic"]
    );

    let network: serde_json::Value =
        serde_json::from_slice(&fs::read(&lists[0].path).unwrap()).unwrap();
    let network = network.as_array().unwrap();
    assert_eq!(u32::try_from(network.len()).unwrap(), lists[0].rules);
    let first = &network[0];
    assert_eq!(first["action"]["type"], "block");
    assert!(
        first["trigger"]["url-filter"]
            .as_str()
            .unwrap()
            .contains("ads")
    );
    assert!(
        network
            .iter()
            .any(|rule| rule["action"]["type"] == "ignore-previous-rules"),
        "the exception is there"
    );
    let cosmetic: serde_json::Value =
        serde_json::from_slice(&fs::read(&lists[1].path).unwrap()).unwrap();
    let hides: Vec<_> = cosmetic
        .as_array()
        .unwrap()
        .iter()
        .filter(|rule| rule["action"]["type"] == "css-display-none")
        .map(|rule| rule["action"]["selector"].as_str().unwrap().to_owned())
        .collect();
    assert!(
        hides.contains(&".banner".to_owned()) && hides.contains(&".generic".to_owned()),
        "{hides:?}"
    );

    // Nothing changed: the same files, not made again.
    let modified = fs::metadata(&lists[0].path).unwrap().modified().unwrap();
    assert_eq!(shields.build_rule_lists(), lists);
    assert_eq!(
        fs::metadata(&lists[0].path).unwrap().modified().unwrap(),
        modified
    );
    // A list changed: a new revision.
    assert!(shields.store_list("easylist".into(), padded("||other.example^\n"), None));
    let changed = shields.build_rule_lists();
    assert_ne!(changed[0].revision, lists[0].revision);
}

#[test]
fn too_many_rules_are_cut_but_the_exceptions_stay() {
    let mut text = String::from("! Title: Big\n");
    for number in 0..30 {
        text.push_str(&format!("||ads{number}.example^\n"));
    }
    text.push_str("@@||ads1.example/ok^\n");
    let rules = convert(&[text], RuleTypes::NetworkOnly).unwrap();
    let total = rules.len();
    assert!(total > 10);
    let fitted = fit(rules.clone(), 10);
    assert_eq!(fitted.len(), 10);
    assert!(
        fitted
            .iter()
            .any(|rule| rule.action.typ == CbType::IgnorePreviousRules)
    );
    assert_eq!(fit(rules, total).len(), total);
}

#[test]
fn requests_are_given_the_kind_the_rules_know() {
    let kind =
        |address: &str, accept: &str, main| request_kind(address.into(), accept.into(), main);
    assert_eq!(kind("https://a.example/", "text/html", true), "document");
    assert_eq!(
        kind(
            "https://a.example/frame",
            "text/html,application/xhtml+xml",
            false
        ),
        "sub_frame"
    );
    assert_eq!(kind("https://a.example/a.js", "*/*", false), "script");
    assert_eq!(
        kind("https://a.example/a.css?x=1", "text/css,*/*;q=0.1", false),
        "stylesheet"
    );
    assert_eq!(
        kind("https://a.example/a", "image/avif,image/webp,*/*", false),
        "image"
    );
    assert_eq!(kind("https://a.example/f.woff2", "*/*", false), "font");
    assert_eq!(kind("https://a.example/v.mp4", "*/*", false), "media");
    assert_eq!(
        kind("https://a.example/api", "application/json", false),
        "other"
    );
}

#[test]
fn the_hiding_script_cannot_end_the_script_it_is_in() {
    let script = style_script(["a[title=\"</style><script>\"]".to_owned()]).unwrap();
    assert!(!script.contains("</style>") && !script.contains("<script>"));
    assert!(style_script(Vec::new()).is_none());
}

/// Measures the real lists that desktop Sid downloaded on this computer, when it did: how
/// many rules, how big and how long. Run with `--ignored --nocapture` (in release, it takes
/// seconds; in debug, much longer).
#[test]
#[ignore = "reads the lists of an installed desktop Sid"]
fn the_real_lists_fit_safaris_limits() {
    let Some(home) = std::env::var_os("HOME") else {
        return;
    };
    let source = Path::new(&home).join("Library/Application Support/SID/Shields");
    if !source.join("easylist.txt").exists() {
        return;
    }
    let folder = tempfile::tempdir().unwrap();
    let shields = shields_in(folder.path());
    for list in filter_lists() {
        if let Ok(text) = fs::read_to_string(source.join(format!("{}.txt", list.id))) {
            assert!(shields.store_list(list.id, text, None));
        }
    }
    let started = std::time::Instant::now();
    let lists = shields.build_rule_lists();
    for list in &lists {
        let size = fs::metadata(&list.path).unwrap().len();
        println!("{}: {} rules, {} bytes", list.id, list.rules, size);
        assert!(usize::try_from(list.rules).unwrap() <= MOST_RULES);
    }
    println!("rules built in {:?}", started.elapsed());
    let started = std::time::Instant::now();
    assert!(shields.rebuild_engine());
    println!("engine built in {:?}", started.elapsed());
}
