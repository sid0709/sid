//! An index into the raw stream, built while exporting even if a run is still
//! active. Each phase has its own clock. Nested timings are never added together.
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, BufRead},
    path::Path,
};

#[derive(Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct Phase {
    count: u64,
    failures: u64,
    total_ms: u64,
    max_ms: u64,
    slowest_step: Option<u64>,
}

pub(super) fn write(folder: &Path) -> io::Result<()> {
    let file = fs::File::open(folder.join("diagnostics.jsonl"))?;
    let mut phases = BTreeMap::<String, Phase>::new();
    let mut problems = BTreeMap::<String, u64>::new();
    let (mut first, mut last, mut last_phase, mut view) = (None, None, String::new(), None);
    let (mut invalid, mut truncated, mut max_readers, mut max_tabs) = (0, false, 0, 0);
    let mut evidence = Vec::new();
    let mut deliveries = Vec::new();
    let mut partial_delivery = false;
    for line in io::BufReader::new(file).lines() {
        let Ok(event) = serde_json::from_str::<Value>(&line?) else {
            invalid += 1;
            continue;
        };
        if event["truncated"] == true {
            truncated = true;
            continue;
        }
        let Some(phase) = event["phase"].as_str() else {
            invalid += 1;
            continue;
        };
        let step = event["step"].as_u64();
        if let Some(t) = event["timeMs"].as_u64() {
            first.get_or_insert(t);
            last = Some(t);
        }
        last_phase = phase.to_owned();
        let stats = phases.entry(last_phase.clone()).or_default();
        stats.count += 1;
        if let Some(ms) = event["elapsedMs"].as_u64() {
            stats.total_ms = stats.total_ms.saturating_add(ms);
            if ms > stats.max_ms {
                stats.max_ms = ms;
                stats.slowest_step = step;
            }
        }
        let reason = event["failure"]
            .as_str()
            .filter(|s| *s != "none")
            .or_else(|| {
                event["reason"]
                    .as_str()
                    .filter(|s| !matches!(*s, "created" | "dispatched"))
            });
        if reason.is_some() || event["ok"] == false || event["transportOk"] == false {
            stats.failures += 1;
            *problems
                .entry(format!("{phase}.{}", reason.unwrap_or("failed")))
                .or_default() += 1;
        }
        match phase {
            "browser.start" => view = event["view"].as_str().map(str::to_owned),
            "research.delivered" => partial_delivery = event["partial"] == true,
            "sheets.verified" => {
                deliveries.push(json!({"step":step,"route":event["route"],"rows":event["rows"],
                    "columns":event["columns"],"changed":event["changed"],"research":event["research"],
                    "missingCells":event["missingCells"],
                    "elapsedSinceStartMs":first.zip(last).map(|(a,b)|b.saturating_sub(a))}));
            }
            "research.open" => {
                max_tabs = max_tabs.max(event["requested"].as_u64().unwrap_or_default())
            }
            "research.wave.start" => {
                max_readers = max_readers.max(event["readers"].as_u64().unwrap_or_default())
            }
            "research.validate" => {
                let sources = event["sources"]
                    .as_array()
                    .map(Vec::as_slice)
                    .unwrap_or_default();
                let failed = sources.iter().filter(|s| s["ok"] == false).count();
                let missing = sources
                    .iter()
                    .filter(|s| {
                        s["ok"] == true
                            && s["missingColumns"]
                                .as_array()
                                .is_some_and(|a| !a.is_empty())
                    })
                    .count();
                for source in sources {
                    if let Some(reason) = source["failure"].as_str() {
                        *problems
                            .entry(format!("research.source.{reason}"))
                            .or_default() += 1;
                    }
                }
                evidence.push(json!({"step":step,"sources":sources.len(),"failed":failed,"partial":missing,"complete":sources.len()-failed-missing}));
            }
            "actions" => {
                for result in event["results"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|r| r["ok"] == false)
                {
                    *problems
                        .entry(format!(
                            "action.{}",
                            result["failure"].as_str().unwrap_or("failed")
                        ))
                        .or_default() += 1;
                }
            }
            _ => {}
        }
    }
    let summary = json!({"schema":1,"view":view,"lastPhase":last_phase,
        "observedWallMs":first.zip(last).map(|(a,b)|b.saturating_sub(a)),
        "phaseTotalsIncludeOverlappingWork":true,"phases":phases,"failureCounts":problems,
        "maxTabsRequested":max_tabs,"maxReadersScheduled":max_readers,"researchBatches":evidence,"verifiedWrites":deliveries,"partialDelivery":partial_delivery,
        "invalidLines":invalid,"truncated":truncated});
    fs::write(
        folder.join("diagnostics-summary.json"),
        serde_json::to_vec_pretty(&summary)?,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parallel_time_is_not_wall_time_and_an_incomplete_tail_is_tolerated() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("diagnostics.jsonl"),
            r#"{"phase":"browser.start","view":"full","timeMs":100}
{"phase":"research.page","elapsedMs":30,"timeMs":130}
{"phase":"research.page","elapsedMs":35,"timeMs":135}
{"phase":"sheets.editor","reason":"name_box_missing","timeMs":140,"text":"secret"}
{"phase":"sheets.verified","timeMs":140,"route":"session","rows":31,"columns":6,"research":true,"missingCells":["B26","C30"],"url":"secret"}
{"phase":"research.delivered","partial":true,"timeMs":140}
{"unfinished":"#,
        )
        .unwrap();
        write(dir.path()).unwrap();
        let raw = fs::read_to_string(dir.path().join("diagnostics-summary.json")).unwrap();
        let summary: Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(summary["observedWallMs"], 40);
        assert_eq!(summary["phases"]["research.page"]["totalMs"], 65);
        assert_eq!(
            summary["failureCounts"]["sheets.editor.name_box_missing"],
            1
        );
        assert_eq!(summary["invalidLines"], 1);
        assert_eq!(summary["partialDelivery"], true);
        assert_eq!(summary["verifiedWrites"][0]["elapsedSinceStartMs"], 40);
        assert_eq!(
            summary["verifiedWrites"][0]["missingCells"],
            json!(["B26", "C30"])
        );
        assert!(!raw.contains("secret"));
    }
}
