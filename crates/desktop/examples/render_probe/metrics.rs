//! Measurements taken from this process. Nothing in here invents a sample.

use serde::Serialize;

#[derive(Clone, Copy, Debug)]
pub struct CpuTimes {
    pub user_seconds: f64,
    pub system_seconds: f64,
}

impl CpuTimes {
    pub fn now() -> Self {
        let mut usage = unsafe { std::mem::zeroed::<libc::rusage>() };
        let rc = unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut usage) };
        if rc != 0 {
            return Self {
                user_seconds: 0.0,
                system_seconds: 0.0,
            };
        }
        Self {
            user_seconds: timeval_seconds(usage.ru_utime),
            system_seconds: timeval_seconds(usage.ru_stime),
        }
    }

    pub fn total(self) -> f64 {
        self.user_seconds + self.system_seconds
    }
}

fn timeval_seconds(value: libc::timeval) -> f64 {
    value.tv_sec as f64 + value.tv_usec as f64 / 1_000_000.0
}

/// Current resident set, in kilobytes, from `ps`. `None` when the command fails.
pub fn resident_kb() -> Option<u64> {
    let output = std::process::Command::new("ps")
        .args(["-o", "rss=", "-p", &std::process::id().to_string()])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8(output.stdout).ok()?.trim().parse().ok()
}

pub fn percentile(sorted: &[f64], fraction: f64) -> Option<f64> {
    if sorted.is_empty() {
        return None;
    }
    let index = ((sorted.len() - 1) as f64 * fraction).round() as usize;
    sorted.get(index).copied()
}

#[derive(Clone, Debug)]
pub struct Sample {
    pub phase: &'static str,
    pub interval_ms: f64,
    pub prep_us: u128,
    pub width: u32,
    pub height: u32,
    pub bytes: usize,
}

#[derive(Serialize)]
pub struct PhaseSummary {
    pub phase: String,
    pub frames: usize,
    pub median_frame_ms: Option<f64>,
    pub p95_frame_ms: Option<f64>,
    pub median_prep_us: Option<u128>,
}

#[derive(Serialize)]
pub struct BenchReport {
    pub gpui_crate: &'static str,
    pub content_path: &'static str,
    pub chromium_linked: bool,
    pub os: &'static str,
    pub arch: &'static str,
    pub wall_seconds: f64,
    pub process_cpu_seconds: f64,
    /// CPU time of this process divided by wall time, as a percent of one core.
    pub process_cpu_percent_of_one_core: f64,
    pub frame_count: usize,
    pub median_frame_ms: Option<f64>,
    pub p95_frame_ms: Option<f64>,
    pub min_frame_ms: Option<f64>,
    pub max_frame_ms: Option<f64>,
    pub max_frame_width: u32,
    pub max_frame_height: u32,
    pub median_prep_us: Option<u128>,
    pub p95_prep_us: Option<u128>,
    pub uploaded_mebibytes: f64,
    pub rss_kb_samples: Vec<u64>,
    pub phases: Vec<PhaseSummary>,
    pub gpu_specs_from_gpui: Option<String>,
    pub display_profiler: Option<String>,
    pub not_measured: Vec<&'static str>,
}

pub fn summarize(
    samples: &[Sample],
    wall_seconds: f64,
    cpu_seconds: f64,
    rss_kb_samples: Vec<u64>,
    gpu_specs_from_gpui: Option<String>,
    display_profiler: Option<String>,
) -> BenchReport {
    let wall_seconds = wall_seconds.max(0.000_001);
    let cpu_seconds = cpu_seconds.max(0.0);
    let mut intervals: Vec<f64> = samples.iter().map(|sample| sample.interval_ms).collect();
    intervals.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mut preps: Vec<u128> = samples.iter().map(|sample| sample.prep_us).collect();
    preps.sort_unstable();
    let bytes: usize = samples.iter().map(|sample| sample.bytes).sum();

    let mut phases = Vec::new();
    for phase in ["steady", "narrow", "wide"] {
        let group: Vec<&Sample> = samples
            .iter()
            .filter(|sample| sample.phase == phase)
            .collect();
        if group.is_empty() {
            continue;
        }
        let mut frame_ms: Vec<f64> = group.iter().map(|sample| sample.interval_ms).collect();
        frame_ms.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let mut prep: Vec<u128> = group.iter().map(|sample| sample.prep_us).collect();
        prep.sort_unstable();
        phases.push(PhaseSummary {
            phase: phase.to_string(),
            frames: group.len(),
            median_frame_ms: percentile(&frame_ms, 0.50),
            p95_frame_ms: percentile(&frame_ms, 0.95),
            median_prep_us: prep.get(prep.len() / 2).copied(),
        });
    }

    BenchReport {
        gpui_crate: "gpui 0.2.2",
        content_path: "BGRA RenderImage uploaded into the sprite atlas every frame",
        chromium_linked: false,
        os: std::env::consts::OS,
        arch: std::env::consts::ARCH,
        wall_seconds,
        process_cpu_seconds: cpu_seconds,
        process_cpu_percent_of_one_core: cpu_seconds / wall_seconds * 100.0,
        frame_count: samples.len(),
        median_frame_ms: percentile(&intervals, 0.50),
        p95_frame_ms: percentile(&intervals, 0.95),
        min_frame_ms: intervals.first().copied(),
        max_frame_ms: intervals.last().copied(),
        max_frame_width: samples.iter().map(|sample| sample.width).max().unwrap_or(0),
        max_frame_height: samples
            .iter()
            .map(|sample| sample.height)
            .max()
            .unwrap_or(0),
        median_prep_us: preps.get(preps.len() / 2).copied(),
        p95_prep_us: preps
            .get(((preps.len().saturating_sub(1)) as f64 * 0.95).round() as usize)
            .copied(),
        uploaded_mebibytes: bytes as f64 / (1024.0 * 1024.0),
        rss_kb_samples,
        phases,
        gpu_specs_from_gpui,
        display_profiler,
        not_measured: vec![
            "GPU utilization. gpui::Window::gpu_specs returns None on macOS in 0.2.2, and this process has no other GPU counter.",
            "VRAM. No public GPUI or CEF counter was available in this process.",
            "Chromium CPU, RAM, and frame time. CEF is not linked, so there is no CEF-only baseline in this run.",
            "Input-to-photon latency. No timestamped hardware probe was attached.",
            "120 Hz display cadence. Achieved frame interval is reported; the panel refresh rate was not queried before the timed section.",
        ],
    }
}

/// Best-effort GPU name from macOS. Failure stays `None`. This is called after
/// the timed section so the profiler cannot inflate frame time.
pub fn display_profiler_text() -> Option<String> {
    let output = std::process::Command::new("system_profiler")
        .args(["SPDisplaysDataType"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8(output.stdout).ok()?;
    let kept: Vec<&str> = text
        .lines()
        .filter(|line| {
            let lower = line.to_ascii_lowercase();
            lower.contains("chipset")
                || lower.contains("vendor")
                || lower.contains("metal")
                || lower.contains("resolution")
                || lower.contains("display type")
        })
        .take(12)
        .collect();
    if kept.is_empty() {
        None
    } else {
        Some(kept.join("\n"))
    }
}
