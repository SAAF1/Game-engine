//! Data model for parsed benchmark reports, statistical summaries, diagnostics, and diffs.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Exact 60 fps frame budget in milliseconds (`1000 / 60`).
pub const BUDGET_60_MS: f64 = 1000.0 / 60.0;

/// Exact 30 fps frame budget in milliseconds (`1000 / 30`).
pub const BUDGET_30_MS: f64 = 1000.0 / 30.0;

/// Known `eng-bevy` GPU pass names in draw order (`crates/eng-bevy/src/gputime.rs`).
pub const KNOWN_GPU_PARTS: [&str; 5] = [
    "choosing what to draw, shadows",
    "depth and normals",
    "sky light, reflections, corner shading",
    "ships, things, sea and sky",
    "glow, tones, smooth edges",
];

/// Standard camera names in `scenarios/benchmark.scenario.ron`.
pub const BENCHMARK_SCENARIO_CAMERAS: [&str; 4] = ["water", "deck", "both", "sea"];

/// Complete parsed output of a text file (which may contain one or more benchmark runs).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ParsedDocument {
    pub runs: Vec<BenchmarkRun>,
    /// Optional processor physics benchmark sections (`physics, on 1 of N processor cores...`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub physics: Vec<PhysicsSection>,
    pub unfinished_markers: usize,
    pub missing: Vec<MissingItem>,
    pub warnings: Vec<String>,
    pub ignored_lines: usize,
}

/// Parsed `physics, on 1 of N processor cores...` section emitted by `bench_physics.rs`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PhysicsSection {
    pub cores_used: Option<u32>,
    pub cores_total: Option<u32>,
    pub step_budget_ms: Option<f64>,
    pub steps_per_second: Option<f64>,
    pub rows: Vec<PhysicsRow>,
}

/// One measured (or unmeasured) scenario row inside a physics benchmark section.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PhysicsRow {
    pub name: String,
    pub median_ms: Option<f64>,
    pub p95_ms: Option<f64>,
    pub worst_ms: Option<f64>,
    pub steps: Option<u64>,
    pub status: Option<String>,
    pub unmeasured_reason: Option<String>,
    pub truncated: bool,
}

/// A single `Benchmark` / `Benchmark 2` / `Benchmark 3` block (or implicit block if header was cut off).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BenchmarkRun {
    /// 1-based index of this run in the parsed document.
    pub run_index: usize,
    /// Optional explicit repeat number from a divider or header (`repeat: 2`).
    pub repeat_hint: Option<usize>,
    /// Benchmark format version (`None` for v1 `Benchmark` or missing header, `Some(2)`, `Some(3)`, ...).
    pub format_version: Option<u32>,
    /// True if a `Benchmark` header line was found; false if lines were parsed without a header.
    pub has_header: bool,
    /// Subsystems explicitly switched off for this run (ablation runs, e.g. `["shadows"]`).
    pub off_parts: Vec<String>,
    pub meta: RunMeta,
    pub cameras: Vec<CameraSample>,
    /// Optional one-change-at-a-time Medium section emitted by `crates/eng-bevy/src/bench/extra.rs`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extra: Option<ExtraSection>,
}

/// One-change-at-a-time section emitted by `bench/extra.rs` (`camera <name> again, in Medium...`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ExtraSection {
    pub camera: String,
    pub quality: String,
    pub entries: Vec<ExtraEntry>,
}

/// Category of a line inside `bench/extra.rs`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExtraEntryKind {
    /// First baseline entry (typically `1920 x 1080`).
    #[default]
    Baseline,
    /// Resolution scaling test (e.g. `2560 x 1600`).
    Resolution,
    /// End-of-run repeat of the baseline (`like the first again`) to detect drift.
    RepeatBaseline,
    /// Single-feature switch-off ablation (`without ...`, `sea without discard`, `surfaces without their noise`).
    Ablation,
}

/// One parsed line from `bench/extra.rs`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ExtraEntry {
    pub name: String,
    pub kind: ExtraEntryKind,
    /// Canonical subsystem name when `kind == ExtraEntryKind::Ablation`.
    pub subsystem: Option<String>,
    /// Requested physical resolution if this line specifies one (e.g. `1920 x 1080` or `2560 x 1600`).
    pub requested_size: Option<(u32, u32)>,
    /// Actual physical resolution if `. Really W x H, the window didn't fit` appeared.
    pub actual_size: Option<(u32, u32)>,
    /// Median whole-frame time in milliseconds.
    pub frame_ms: Option<f64>,
    /// Signed delta vs first line reported by `extra.rs` (`frame - first`).
    pub frame_delta_ms: Option<f64>,
    /// Median GPU total time in milliseconds, when timed.
    pub gpu_ms: Option<f64>,
    /// Signed GPU delta vs first line reported by `extra.rs` (`gpu - first_gpu`).
    pub gpu_delta_ms: Option<f64>,
    /// Per-stage GPU times (`its parts p0 p1 p2 p3 p4`) mapped to `KNOWN_GPU_PARTS`.
    pub gpu_parts_ms: BTreeMap<String, f64>,
    pub gpu_not_measured: bool,
    pub never_got_steady: bool,
    pub held_back_hz: Option<f64>,
    pub skipped_reason: Option<String>,
    pub unmeasured_reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_valid_reason: Option<String>,
}

/// Machine, display, and scene metadata parsed from a run's header.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RunMeta {
    pub scene: Option<String>,
    pub missing_models: Option<String>,
    pub commit: Option<String>,
    pub system: Option<String>,
    pub chip: Option<String>,
    pub core_count: Option<u32>,
    pub memory: Option<String>,
    pub graphics: Option<String>,
    pub graphics_backend: Option<String>,
    pub graphics_device_type: Option<String>,
    pub power: Option<String>,
    pub screens: Vec<ScreenInfo>,
    pub picture: Option<PictureInfo>,
    pub upscaler: Option<String>,
    pub small_textures: Option<String>,
    pub speed_gate_note: Option<String>,
    pub not_a_speed_measurement: Option<String>,
    pub screen_rate_unknown: bool,
    pub gpu_timer_supported: Option<bool>,
}

impl RunMeta {
    /// Primary monitor refresh rate in Hz, if reported.
    pub fn primary_refresh_hz(&self) -> Option<f64> {
        self.screens.first().and_then(|screen| screen.refresh_hz)
    }

    /// True if the report reports running on battery or with low-power mode enabled.
    pub fn has_power_caveat(&self) -> bool {
        self.power.as_deref().is_some_and(|p| {
            let upper = p.to_ascii_uppercase();
            upper.contains("BATTERY") || upper.contains("LOW POWER")
        })
    }

    /// True if missing models were replaced by collision-shape stand-ins.
    pub fn has_stand_in_models(&self) -> bool {
        self.missing_models.as_deref().is_some_and(|m| !m.trim().is_empty() && !m.trim().eq_ignore_ascii_case("none"))
    }
}

/// Display monitor geometry and refresh rate parsed from `screen:`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ScreenInfo {
    pub width: u32,
    pub height: u32,
    pub refresh_hz: Option<f64>,
    pub scale: Option<f64>,
}

/// Render target size, quality, and lighting preset parsed from `picture:`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PictureInfo {
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub quality: Option<String>,
    pub light: Option<String>,
    pub vsync_note: Option<String>,
}

impl PictureInfo {
    /// Canonical resolution string such as `1920x1080` or `unknown size`.
    pub fn size_label(&self) -> String {
        match (self.width, self.height) {
            (Some(w), Some(h)) => format!("{w}x{h}"),
            (Some(w), None) => format!("{w}x?"),
            (None, Some(h)) => format!("?x{h}"),
            (None, None) => "unknown size".to_owned(),
        }
    }
}

/// Measurements for a single camera inside a benchmark run.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CameraSample {
    pub name: String,
    /// Subsystems switched off specifically for this camera line (if annotated on the camera header).
    pub off_parts: Vec<String>,
    pub avg_fps: Option<f64>,
    pub frame_count: Option<u64>,
    pub unmeasured_reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_valid_reason: Option<String>,
    pub frame: Option<FrameStats>,
    /// True if `bench.rs` itself printed `MAYBE HELD BACK`.
    pub bench_held_back: bool,
    pub bench_held_back_hz: Option<f64>,
    pub gpu: Option<GpuBreakdown>,
    pub gpu_unmeasured_reason: Option<String>,
    pub unusable_pictures: Option<u64>,
    pub notes: Vec<String>,
    pub scene_stats: Option<SceneStats>,
    pub passes_count: Option<u32>,
    pub pixels_shaded_millions: Option<f64>,
    pub pixels_not_counted: bool,
    pub budget: Option<BudgetVerdict>,
}

/// Whole-frame percentile summary in milliseconds.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FrameStats {
    pub median_ms: Option<f64>,
    pub p95_ms: Option<f64>,
    pub p99_ms: Option<f64>,
    pub worst_ms: Option<f64>,
    /// True if the line ended prematurely before all expected fields were read.
    pub truncated: bool,
}

/// Per-stage GPU timing breakdown in milliseconds (`gputime.rs`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GpuBreakdown {
    pub total_ms: Option<f64>,
    pub pictures: Option<u64>,
    /// Ordered map from stage name to median GPU time in milliseconds.
    pub parts_ms: BTreeMap<String, f64>,
    /// Isolated sea cost in milliseconds (`whole - without_sea`). May be slightly negative from noise.
    pub sea_isolated_ms: Option<f64>,
    pub sea_unmeasured_reason: Option<String>,
}

/// Geometry, draw call, and texture memory counters for a camera.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SceneStats {
    pub view_triangles: Option<u64>,
    pub shadow_triangles: Option<u64>,
    pub view_draws: Option<u64>,
    pub shadow_draws: Option<u64>,
    pub texture_mb: Option<f64>,
}

/// Budget check outcome emitted by `bench.rs`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum BudgetVerdict {
    Within,
    Over(String),
}

/// Explicit record of a missing, unmeasured, or truncated section/field.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct MissingItem {
    pub scope: String,
    pub detail: String,
}

/// Canonical grouping key for a render configuration (scene + resolution + quality + light).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ConfigKey {
    pub scene: String,
    pub pixels: u64,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub quality: String,
    pub light: String,
}

impl ConfigKey {
    /// Builds a configuration key from optional `scene:` string and `picture:` metadata.
    pub fn from_scene_and_picture(scene: Option<&str>, pic: Option<&PictureInfo>) -> Self {
        let scene = scene
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
            .unwrap_or_else(|| "unknown".to_owned());
        match pic {
            Some(p) => Self {
                scene,
                pixels: match (p.width, p.height) {
                    (Some(w), Some(h)) => u64::from(w) * u64::from(h),
                    _ => 0,
                },
                width: p.width,
                height: p.height,
                quality: p.quality.clone().unwrap_or_else(|| "unknown".to_owned()),
                light: p.light.clone().unwrap_or_else(|| "unknown".to_owned()),
            },
            None => Self {
                scene,
                pixels: 0,
                width: None,
                height: None,
                quality: "unknown".to_owned(),
                light: "unknown".to_owned(),
            },
        }
    }

    pub fn from_picture(pic: Option<&PictureInfo>) -> Self {
        Self::from_scene_and_picture(None, pic)
    }

    /// Compact scene identifier (strips `, real simulation` suffix when present).
    pub fn short_scene(&self) -> &str {
        self.scene.strip_suffix(", real simulation").unwrap_or(&self.scene)
    }

    pub fn size_label(&self) -> String {
        match (self.width, self.height) {
            (Some(w), Some(h)) => format!("{w}x{h}"),
            (Some(w), None) => format!("{w}x?"),
            (None, Some(h)) => format!("?x{h}"),
            (None, None) => "unknown size".to_owned(),
        }
    }

    pub fn size_quality_label(&self) -> String {
        let size = self.size_label();
        if self.quality == "unknown" { size } else { format!("{size} {}", self.quality) }
    }

    /// Scene + size + quality label for headings (e.g. `benchmark.scenario.ron, 1920x1080 Medium`).
    pub fn scene_size_quality_label(&self) -> String {
        let sq = self.size_quality_label();
        if self.scene == "unknown" { sq } else { format!("{}, {sq}", self.short_scene()) }
    }

    pub fn label(&self) -> String {
        let size = self.size_label();
        match (self.quality.as_str(), self.light.as_str()) {
            ("unknown", "unknown") => size,
            (q, "unknown") => format!("{size} {q}"),
            ("unknown", l) => format!("{size} {l}"),
            (q, l) => format!("{size} {q} {l}"),
        }
    }

    /// Full label including scene when known (e.g. `benchmark.scenario.ron | 1920x1080 Medium Noon`).
    pub fn full_label(&self) -> String {
        let base = self.label();
        if self.scene == "unknown" { base } else { format!("{} | {base}", self.short_scene()) }
    }
}

/// Severity of a diagnostic finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Severity {
    Critical,
    Warning,
    Info,
}

/// Kind of diagnostic finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum DiagnosticKind {
    VsyncCapped,
    ThermalThrottling,
    NotASpeedMeasurement,
    PowerMode,
    WindowDisturbed,
    OverBudget,
    StandInModels,
    Unfinished,
    EnvironmentMismatch,
    NoRepeats,
}

/// Structured diagnostic message with machine-readable kind and human-readable evidence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diagnostic {
    pub severity: Severity,
    pub kind: DiagnosticKind,
    pub title: String,
    pub detail: String,
}

/// Origin of a part/subsystem cost entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CostSource {
    /// Whole-frame delta between baseline and a run with that subsystem switched off (`baseline - off`).
    Ablation,
    /// `bench.rs` built-in sea-off GPU pass delta (`whole - without_sea`).
    SeaOff,
    /// `bench.rs` GPU timestamp pass stage (`gputime.rs`).
    GpuPass,
    /// Fallback when neither GPU pass timings nor ablation runs exist: whole-frame camera median.
    CameraFallback,
}

/// Clock source used to measure a [`SubsystemCost`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CostMetric {
    /// Graphics card hardware timestamp timer (`graphics card ...`).
    GpuCard,
    /// Whole-frame wall-clock time (`whole frame:` / `frame ...`).
    #[default]
    WholeFrame,
}

/// Ranked or isolated cost of a subsystem / GPU pass / fallback camera.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SubsystemCost {
    pub name: String,
    pub config: ConfigKey,
    pub config_label: String,
    pub source: CostSource,
    /// Clock used for `cost_ms` (`GpuCard` whenever card timing is present; `WholeFrame` fallback otherwise).
    pub metric: CostMetric,
    pub cost_ms: f64,
    pub share_60_pct: f64,
    pub share_30_pct: f64,
    /// Share of the matched baseline GPU or whole-frame `p50`, when known.
    pub share_frame_pct: Option<f64>,
    /// Peak camera name and cost in ms across the cameras contributing to this entry.
    pub peak_camera: Option<String>,
    pub peak_ms: Option<f64>,
    /// Number of cameras contributing to this summary.
    pub camera_count: usize,
    /// Repeat spread in ms when derived from repeated runs.
    pub spread_ms: Option<f64>,
    /// Measurement uncertainty magnitude `|drift|` from `"like the first again"`, when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uncertainty_ms: Option<f64>,
    /// Signed drift (`again - first`) from `"like the first again"`, when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signed_drift_ms: Option<f64>,
    /// True when `cost_ms <= uncertainty_ms` ("too close to tell").
    #[serde(default)]
    pub too_close_to_tell: bool,
    /// Optional explanatory note (e.g., `"incl. 4.20 ms sea"`).
    pub note: Option<String>,
}

/// End-of-run repeat drift (`"like the first again"` minus first line) from `bench/extra.rs`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExtraDrift {
    pub config: ConfigKey,
    pub camera: String,
    pub frame_drift_ms: Option<f64>,
    pub gpu_drift_ms: Option<f64>,
}

/// Summary row for a single camera at a single `(scene, resolution, quality, light)` configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CameraSummary {
    pub camera: String,
    pub repeats: usize,
    pub p50_ms: Option<f64>,
    pub p95_ms: Option<f64>,
    pub p99_ms: Option<f64>,
    pub worst_ms: Option<f64>,
    pub share_60_pct: Option<f64>,
    pub share_30_pct: Option<f64>,
    /// Peak-to-peak spread (`max - min`) of `p50` across repeats (`None` if `repeats < 2`).
    pub p50_spread_ms: Option<f64>,
    /// Peak-to-peak spread (`max - min`) of `p99` across repeats (`None` if `repeats < 2`).
    pub p99_spread_ms: Option<f64>,
    /// Ordered sequence of `p50` values across repeats (used for thermal drift analysis).
    pub repeat_p50s: Vec<f64>,
    /// Median GPU total time across repeats, if measured.
    pub gpu_total_ms: Option<f64>,
    /// Peak-to-peak spread of GPU total time across repeats, if >= 2 repeats were GPU-timed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gpu_spread_ms: Option<f64>,
    /// Number of `NOT VALID` samples excluded from medians for this camera.
    #[serde(default)]
    pub excluded_invalid: usize,
    /// Reason from the excluded `NOT VALID` sample(s), when any were dropped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub invalid_reason: Option<String>,
    pub unmeasured_reason: Option<String>,
}

/// Summary of all baseline cameras at one `(scene, resolution, quality, light)` configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResolutionSummary {
    pub config: ConfigKey,
    pub label: String,
    pub baseline_runs: usize,
    pub ablation_runs: usize,
    pub overall_p50_ms: Option<f64>,
    pub overall_p99_ms: Option<f64>,
    pub overall_share_60_pct: Option<f64>,
    pub overall_share_30_pct: Option<f64>,
    pub cameras: Vec<CameraSummary>,
}

/// Aggregated summary of the `physics, on 1 of N processor cores...` section.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PhysicsSummary {
    pub cores_used: Option<u32>,
    pub cores_total: Option<u32>,
    pub step_budget_ms: Option<f64>,
    pub steps_per_second: Option<f64>,
    pub runs: usize,
    pub rows: Vec<PhysicsRowSummary>,
}

/// Aggregated summary for one physics benchmark case.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PhysicsRowSummary {
    pub name: String,
    pub repeats: usize,
    pub median_ms: Option<f64>,
    pub p95_ms: Option<f64>,
    pub worst_ms: Option<f64>,
    pub steps: Option<u64>,
    pub share_budget_pct: Option<f64>,
    pub spread_ms: Option<f64>,
    pub status: Option<String>,
    pub unmeasured_reason: Option<String>,
}

/// Complete single-file analysis result.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SingleReport {
    pub meta: RunMeta,
    /// Distinct scenes present in the report, in first-seen document order.
    pub scenes: Vec<String>,
    pub total_runs: usize,
    pub baseline_runs: usize,
    pub ablation_runs: usize,
    /// Single consistent `(scene, size, quality, light)` configuration used for `top_expensive` and default display.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top_config: Option<ConfigKey>,
    pub top_expensive: Vec<SubsystemCost>,
    pub top_is_camera_fallback: bool,
    pub resolutions: Vec<ResolutionSummary>,
    pub isolated_subsystems: Vec<SubsystemCost>,
    pub gpu_passes: Vec<SubsystemCost>,
    /// Per-config `"like the first again"` repeat drifts from `bench/extra.rs`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extra_drifts: Vec<ExtraDrift>,
    /// Processor physics benchmark summary when present in the report.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub physics: Option<PhysicsSummary>,
    pub diagnostics: Vec<Diagnostic>,
    pub missing: Vec<MissingItem>,
    pub warnings: Vec<String>,
}

/// Verdict of a noise-gated diff comparison.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum DiffVerdict {
    Faster,
    Slower,
    NoDifference,
}

impl DiffVerdict {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Faster => "faster",
            Self::Slower => "slower",
            Self::NoDifference => "no difference",
        }
    }
}

/// One compared metric row in a diff report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiffRow {
    pub group: String,
    pub name: String,
    pub old_ms: f64,
    pub new_ms: f64,
    /// `new_ms - old_ms` (negative = faster, positive = slower).
    pub delta_ms: f64,
    pub delta_pct: Option<f64>,
    /// Repeat spread threshold used (`max(old_spread, new_spread)`), if repeats existed.
    pub repeat_spread_ms: Option<f64>,
    /// Effective noise threshold (at least formatting precision floor).
    pub threshold_ms: f64,
    pub old_repeats: usize,
    pub new_repeats: usize,
    pub verdict: DiffVerdict,
}

/// Complete comparison of `old.txt` vs `new.txt`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiffReport {
    pub old_label: String,
    pub new_label: String,
    pub old_meta: RunMeta,
    pub new_meta: RunMeta,
    pub whole_frame_p50: Vec<DiffRow>,
    pub whole_frame_p99: Vec<DiffRow>,
    pub subsystems: Vec<DiffRow>,
    pub gpu_passes: Vec<DiffRow>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub physics: Vec<DiffRow>,
    pub only_in_old: BTreeSet<String>,
    pub only_in_new: BTreeSet<String>,
    pub diagnostics: Vec<Diagnostic>,
    pub missing_old: Vec<MissingItem>,
    pub missing_new: Vec<MissingItem>,
}
