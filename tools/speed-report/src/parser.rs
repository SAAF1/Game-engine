//! Resilient parser for `eng-view --benchmark` text reports (v1, v2, v3, and multi-run/ablation pastes).
//!
//! Tolerates markdown code fences, nested chat quotes (`> `), ANSI escape codes, CI timestamp prefixes,
//! collapsed or irregular whitespace, CRLF endings, missing headers/sections, and truncated lines —
//! extracting everything readable and explicitly recording every missing or cut-off item.

use crate::model::{
    BENCHMARK_SCENARIO_CAMERAS, BenchmarkRun, BudgetVerdict, CameraSample, ExtraEntry, ExtraEntryKind, ExtraSection,
    FrameStats, GpuBreakdown, KNOWN_GPU_PARTS, MissingItem, ParsedDocument, PhysicsRow, PhysicsSection, PictureInfo,
    RunMeta, SceneStats, ScreenInfo,
};
use std::collections::BTreeSet;

/// Parses one or more benchmark reports from arbitrary pasted text.
pub fn parse_document(input: &str) -> ParsedDocument {
    let mut doc = ParsedDocument::default();
    let mut current_run: Option<BenchmarkRun> = None;
    let mut current_camera: Option<CameraSample> = None;
    let mut current_extra: Option<ExtraSection> = None;
    let mut current_physics: Option<PhysicsSection> = None;
    let mut in_gpu_section = false;
    let mut pending_repeat: Option<usize> = None;
    let mut pending_off: Vec<String> = Vec::new();
    let mut pending_picture_hint: Option<(u32, u32)> = None;

    for (idx, raw_line) in input.lines().enumerate() {
        let line_no = idx + 1;
        let cleaned = clean_line(raw_line);
        let trimmed = cleaned.trim();

        if trimmed.is_empty() || is_markdown_fence(trimmed) || is_benign_noise(trimmed) {
            if !trimmed.is_empty() && !is_markdown_fence(trimmed) {
                doc.ignored_lines += 1;
            }
            continue;
        }

        // Unfinished marker emitted by `bench::begin`.
        if trimmed.starts_with("NOT FINISHED") {
            doc.unfinished_markers += 1;
            doc.missing.push(MissingItem {
                scope: format!("line {line_no}"),
                detail: "benchmark marked NOT FINISHED (run was interrupted before completion)".to_owned(),
            });
            continue;
        }

        // Start of a new `Benchmark` / `Benchmark 2` / `Benchmark 3` block.
        if let Some(version) = parse_benchmark_header(trimmed) {
            flush_run(&mut doc, &mut current_run, &mut current_camera, &mut current_extra);
            flush_physics(&mut doc, &mut current_physics);
            in_gpu_section = false;
            let run_index = doc.runs.len() + 1;
            let mut run = BenchmarkRun {
                run_index,
                repeat_hint: pending_repeat.take(),
                format_version: version,
                has_header: true,
                off_parts: dedup_parts(std::mem::take(&mut pending_off)),
                meta: RunMeta::default(),
                cameras: Vec::new(),
                extra: None,
            };
            if let Some((w, h)) = pending_picture_hint.take() {
                run.meta.picture = Some(PictureInfo { width: Some(w), height: Some(h), ..PictureInfo::default() });
            }
            current_run = Some(run);
            continue;
        }

        // Start of `bench_physics.rs` processor section (`physics, on 1 of N processor cores...`).
        if trimmed.to_ascii_lowercase().starts_with("physics, on ") {
            if let Some(extra) = current_extra.take() {
                ensure_run(
                    &mut current_run,
                    &mut doc,
                    &mut pending_repeat,
                    &mut pending_off,
                    &mut pending_picture_hint,
                );
                current_run.as_mut().unwrap().extra = Some(extra);
            }
            flush_physics(&mut doc, &mut current_physics);
            in_gpu_section = false;
            current_physics = Some(parse_physics_header(trimmed));
            continue;
        }

        // Start of `bench/extra.rs` section (`camera deck again, in Medium. Each line changes one thing...`).
        // Must be checked BEFORE `parse_camera_header` because it starts with `camera ` and ends with `:`.
        if let Some(extra_hdr) = parse_extra_header(trimmed) {
            flush_physics(&mut doc, &mut current_physics);
            ensure_run(&mut current_run, &mut doc, &mut pending_repeat, &mut pending_off, &mut pending_picture_hint);
            if let Some(prev) = current_camera.take() {
                current_run.as_mut().unwrap().cameras.push(prev);
            }
            if let Some(prev_extra) = current_extra.take() {
                current_run.as_mut().unwrap().extra = Some(prev_extra);
            }
            in_gpu_section = false;
            current_extra = Some(extra_hdr);
            continue;
        }

        // Inside `bench/extra.rs`: parse `  <change name>: frame ...` / `SKIPPED, ...` / `NOT MEASURED, ...` lines
        // BEFORE checking `parse_section_divider` (since `without shadows: frame ...` starts with `without `).
        if let Some(extra) = current_extra.as_mut() {
            let ends_extra = is_framed_divider(trimmed)
                || is_run_header_key(trimmed)
                || trimmed.to_ascii_lowercase().starts_with("camera ");
            if !ends_extra {
                if parse_extra_entry(trimmed, extra, line_no, &mut doc.missing) {
                    continue;
                }
            } else if let Some(done_extra) = current_extra.take() {
                current_run.as_mut().unwrap().extra = Some(done_extra);
            }
        }

        // Inside `bench_physics.rs`: parse scenario rows (`<name>: median ...` or `NOT MEASURED, ...`).
        if let Some(phys) = current_physics.as_mut() {
            let ends_physics = is_framed_divider(trimmed)
                || is_run_header_key(trimmed)
                || trimmed.to_ascii_lowercase().starts_with("camera ");
            if ends_physics {
                flush_physics(&mut doc, &mut current_physics);
            } else {
                let lower = trimmed.to_ascii_lowercase();
                if lower.starts_with("each step right after the last") {
                    continue;
                }
                if let Some(row) = parse_physics_row(trimmed, line_no, &mut doc.missing) {
                    phys.rows.push(row);
                    continue;
                }
                if trimmed.contains(':') {
                    doc.missing.push(MissingItem {
                        scope: format!("physics line {line_no}"),
                        detail: format!("unreadable or truncated physics line: \"{}\"", truncate_snippet(trimmed, 60)),
                    });
                } else {
                    doc.ignored_lines += 1;
                }
                continue;
            }
        }

        // Section divider / label lines placed between runs (e.g. `--- repeat 2 ---`, `# without shadows`).
        if let Some(divider) = parse_section_divider(trimmed) {
            if let Some(r) = divider.repeat {
                pending_repeat = Some(r);
            }
            if !divider.off_parts.is_empty() {
                pending_off.extend(divider.off_parts);
            }
            if let Some(res) = divider.resolution {
                pending_picture_hint = Some(res);
            }
            if current_run.is_some()
                && (current_camera.is_some()
                    || current_extra.is_some()
                    || !current_run.as_ref().unwrap().cameras.is_empty())
                && (divider.repeat.is_some() || !pending_off.is_empty() || divider.resolution.is_some())
            {
                flush_run(&mut doc, &mut current_run, &mut current_camera, &mut current_extra);
                in_gpu_section = false;
            }
            continue;
        }

        // Camera block start (`camera <name>: ...`).
        if let Some(cam) = parse_camera_header(trimmed, line_no, &mut doc.missing) {
            ensure_run(&mut current_run, &mut doc, &mut pending_repeat, &mut pending_off, &mut pending_picture_hint);
            if let Some(prev) = current_camera.take() {
                current_run.as_mut().unwrap().cameras.push(prev);
            }
            in_gpu_section = false;
            current_camera = Some(cam);
            continue;
        }

        // Try camera-body lines first when inside a camera block.
        if let Some(cam) = current_camera.as_mut()
            && parse_camera_body_line(trimmed, cam, &mut in_gpu_section, line_no, &mut doc.missing)
        {
            continue;
        }

        // Run-header lines (`scene:`, `graphics:`, `picture:`, ...).
        if is_run_header_key(trimmed) {
            if current_camera.is_some() || current_extra.is_some() {
                flush_run(&mut doc, &mut current_run, &mut current_camera, &mut current_extra);
                in_gpu_section = false;
            }
            ensure_run(&mut current_run, &mut doc, &mut pending_repeat, &mut pending_off, &mut pending_picture_hint);
            let run = current_run.as_mut().unwrap();
            if parse_header_line(trimmed, run, line_no, &mut doc.missing) {
                continue;
            }
        }

        // Orphan `extra.rs` entry pasted without its `camera <name> again, in Medium...` header line!
        if looks_like_extra_entry(trimmed) {
            ensure_run(&mut current_run, &mut doc, &mut pending_repeat, &mut pending_off, &mut pending_picture_hint);
            if let Some(prev) = current_camera.take() {
                current_run.as_mut().unwrap().cameras.push(prev);
            }
            let mut extra =
                ExtraSection { camera: "unknown".to_owned(), quality: "Medium".to_owned(), entries: Vec::new() };
            doc.missing.push(MissingItem {
                scope: "extra".to_owned(),
                detail: format!("extra section header missing before line {line_no}"),
            });
            if parse_extra_entry(trimmed, &mut extra, line_no, &mut doc.missing) {
                current_extra = Some(extra);
                continue;
            }
        }

        // Orphan camera-body line (e.g. `whole frame:` pasted without its `camera <name>:` line!).
        if looks_like_camera_body_line(trimmed) {
            ensure_run(&mut current_run, &mut doc, &mut pending_repeat, &mut pending_off, &mut pending_picture_hint);
            let mut cam = CameraSample { name: format!("unknown_camera_L{line_no}"), ..CameraSample::default() };
            doc.missing.push(MissingItem {
                scope: cam.name.clone(),
                detail: format!("camera header missing before line {line_no}"),
            });
            if parse_camera_body_line(trimmed, &mut cam, &mut in_gpu_section, line_no, &mut doc.missing) {
                current_camera = Some(cam);
                continue;
            }
        }

        // Otherwise, unrecognized line: note it without failing!
        if looks_like_truncated_report_line(trimmed) {
            doc.missing.push(MissingItem {
                scope: format!("line {line_no}"),
                detail: format!("cut-off or unreadable benchmark line: \"{}\"", truncate_snippet(trimmed, 60)),
            });
        } else {
            doc.ignored_lines += 1;
        }
    }

    flush_run(&mut doc, &mut current_run, &mut current_camera, &mut current_extra);
    flush_physics(&mut doc, &mut current_physics);
    audit_missing(&mut doc);
    doc
}

fn ensure_run(
    current_run: &mut Option<BenchmarkRun>,
    doc: &mut ParsedDocument,
    pending_repeat: &mut Option<usize>,
    pending_off: &mut Vec<String>,
    pending_picture_hint: &mut Option<(u32, u32)>,
) {
    if current_run.is_none() {
        let run_index = doc.runs.len() + 1;
        let mut run = BenchmarkRun {
            run_index,
            repeat_hint: pending_repeat.take(),
            format_version: None,
            has_header: false,
            off_parts: dedup_parts(std::mem::take(pending_off)),
            meta: RunMeta::default(),
            cameras: Vec::new(),
            extra: None,
        };
        if let Some((w, h)) = pending_picture_hint.take() {
            run.meta.picture = Some(PictureInfo { width: Some(w), height: Some(h), ..PictureInfo::default() });
        }
        *current_run = Some(run);
    }
}

fn flush_run(
    doc: &mut ParsedDocument,
    current_run: &mut Option<BenchmarkRun>,
    current_camera: &mut Option<CameraSample>,
    current_extra: &mut Option<ExtraSection>,
) {
    if let Some(mut run) = current_run.take() {
        if let Some(cam) = current_camera.take() {
            run.cameras.push(cam);
        }
        if let Some(extra) = current_extra.take() {
            run.extra = Some(extra);
        }
        doc.runs.push(run);
    }
}

fn flush_physics(doc: &mut ParsedDocument, current_physics: &mut Option<PhysicsSection>) {
    if let Some(phys) = current_physics.take() {
        doc.physics.push(phys);
    }
}

/// Cleans chat quotes, ANSI escapes, NBSP/tabs, CRLF, and CI log timestamp prefixes.
fn clean_line(raw: &str) -> String {
    let no_cr = raw.trim_end_matches('\r');
    let no_ansi = strip_ansi(no_cr);
    let normalized: String = no_ansi.chars().map(|c| if c == '\u{00A0}' || c == '\t' { ' ' } else { c }).collect();
    let unquoted = strip_chat_quotes(&normalized);
    strip_ci_prefix(unquoted).to_owned()
}

fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' && chars.peek() == Some(&'[') {
            chars.next();
            for next in chars.by_ref() {
                if ('@'..='~').contains(&next) {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn strip_chat_quotes(mut s: &str) -> &str {
    loop {
        let trimmed = s.trim_start();
        if let Some(rest) = trimmed.strip_prefix('>') {
            s = rest;
        } else if let Some(rest) = trimmed.strip_prefix('│') {
            s = rest;
        } else if let Some(rest) = trimmed.strip_prefix('┃') {
            s = rest;
        } else {
            return s;
        }
    }
}

/// Strips optional GitHub Actions prefixes such as `build (macos-15)  UNKNOWN STEP  2026-12-25T14:37:09.0366110Z `.
fn strip_ci_prefix(s: &str) -> &str {
    let bytes = s.as_bytes();
    // Look for `YYYY-MM-DDTHH:MM:SS` followed by optional fractional seconds and `Z ` near the start.
    for i in 0..bytes.len().min(80) {
        if i + 20 <= bytes.len()
            && bytes[i].is_ascii_digit()
            && bytes[i + 4] == b'-'
            && bytes[i + 7] == b'-'
            && bytes[i + 10] == b'T'
            && bytes[i + 13] == b':'
            && bytes[i + 16] == b':'
        {
            // Find `Z` after seconds.
            let mut j = i + 19;
            if j < bytes.len() && bytes[j] == b'.' {
                j += 1;
                while j < bytes.len() && bytes[j].is_ascii_digit() {
                    j += 1;
                }
            }
            if j < bytes.len() && bytes[j] == b'Z' {
                let after = &s[j + 1..];
                if after.is_empty() || after.starts_with(' ') {
                    return after.strip_prefix(' ').unwrap_or(after);
                }
            }
        }
    }
    s
}

fn is_markdown_fence(trimmed: &str) -> bool {
    trimmed.starts_with("```") || trimmed.starts_with("~~~")
}

fn is_benign_noise(trimmed: &str) -> bool {
    if trimmed.starts_with("saved in ")
        || trimmed.starts_with("Press any key to continue")
        || trimmed.starts_with("Copied. Paste it into the chat")
        || trimmed.starts_with("The window can't be seen.")
        || trimmed.starts_with("INFO ")
        || trimmed.starts_with("WARN ")
        || trimmed.starts_with("ERROR ")
        || trimmed.starts_with("DEBUG ")
    {
        return true;
    }
    // `camera 1 of 4: water` progress line printed by `eng-view` before the final report.
    if let Some(rest) = trimmed.strip_prefix("camera ") {
        let mut parts = rest.split_whitespace();
        if let (Some(n), Some(of), Some(total)) = (parts.next(), parts.next(), parts.next())
            && n.parse::<u32>().is_ok()
            && of == "of"
            && total.trim_end_matches(':').parse::<u32>().is_ok()
        {
            return true;
        }
    }
    false
}

struct DividerHint {
    repeat: Option<usize>,
    off_parts: Vec<String>,
    resolution: Option<(u32, u32)>,
}

/// Parses optional user/harness dividers like `--- repeat 2 ---`, `=== without shadows ===`, `# 2560x1600 off: sea`.
fn parse_section_divider(trimmed: &str) -> Option<DividerHint> {
    let is_framed = (trimmed.starts_with("---") || trimmed.starts_with("===") || trimmed.starts_with('#'))
        || (trimmed.starts_with('[') && trimmed.ends_with(']'));
    let lower = trimmed.to_ascii_lowercase();
    let starts_with_run_word = lower.starts_with("repeat ")
        || lower.starts_with("repeat:")
        || lower.starts_with("run ")
        || lower.starts_with("run:")
        || lower.starts_with("without ")
        || lower.starts_with("without:")
        || lower.starts_with("off:")
        || lower.starts_with("disabled:");

    if !is_framed && !starts_with_run_word {
        return None;
    }
    // Don't treat `run.log:...` grep output as a run divider.
    if lower.starts_with("run.log") || lower.starts_with("benchmark.txt") {
        return None;
    }

    let inner = trimmed.trim_matches(|c: char| {
        c == '-' || c == '=' || c == '#' || c == '[' || c == ']' || c == ':' || c.is_whitespace()
    });
    if inner.is_empty() {
        return None;
    }

    let mut hint = DividerHint { repeat: None, off_parts: Vec::new(), resolution: None };
    let inner_lower = inner.to_ascii_lowercase();

    // Extract repeat/run number if present.
    for kw in ["repeat", "run"] {
        if let Some(pos) = find_word(&inner_lower, kw) {
            let after = inner[pos + kw.len()..].trim_start_matches(|c: char| c == ':' || c == '#' || c.is_whitespace());
            if let Some(n) = parse_leading_usize(after) {
                hint.repeat = Some(n);
            }
        }
    }

    // Extract resolution hint if present (e.g. `2560x1600` or `2560 x 1600`).
    if let Some((w, h, _)) = parse_dimensions_anywhere(inner) {
        hint.resolution = Some((w, h));
    }

    // Extract off/without/disabled parts.
    hint.off_parts = extract_off_parts(inner);

    if hint.repeat.is_some() || !hint.off_parts.is_empty() || hint.resolution.is_some() { Some(hint) } else { None }
}

fn find_word(haystack: &str, word: &str) -> Option<usize> {
    let mut start = 0;
    while let Some(rel) = haystack[start..].find(word) {
        let idx = start + rel;
        let before_ok = idx == 0 || !haystack.as_bytes()[idx - 1].is_ascii_alphanumeric();
        let after_idx = idx + word.len();
        let after_ok = after_idx == haystack.len() || !haystack.as_bytes()[after_idx].is_ascii_alphanumeric();
        if before_ok && after_ok {
            return Some(idx);
        }
        start = idx + 1;
    }
    None
}

fn extract_off_parts(text: &str) -> Vec<String> {
    let lower = text.to_ascii_lowercase();
    let mut parts = Vec::new();
    for marker in ["--off ", "off:", "disabled:", "without:", "without ", "no-"] {
        if let Some(pos) = lower.find(marker) {
            let rest = &text[pos + marker.len()..];
            // Stop before parenthetical/bracket close or another metadata marker.
            let slice = rest
                .split(['(', ')', '[', ']', ';'])
                .next()
                .unwrap_or("")
                .trim_matches(|c: char| c == '-' || c == '=' || c == ':' || c.is_whitespace());
            for item in slice.split([',', '+']) {
                let norm = normalize_part_name(item);
                if !norm.is_empty() && norm != "none" && norm != "off" {
                    parts.push(norm);
                }
            }
            if !parts.is_empty() {
                break;
            }
        }
    }
    dedup_parts(parts)
}

fn normalize_part_name(raw: &str) -> String {
    let mut words: Vec<String> = raw
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '-').to_ascii_lowercase())
        .filter(|w| !w.is_empty())
        .collect();
    if words.first().is_some_and(|w| w == "the" || w == "no" || w == "without") {
        words.remove(0);
    }
    words.join(" ")
}

fn dedup_parts(parts: Vec<String>) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for p in parts {
        if !p.is_empty() && seen.insert(p.clone()) {
            out.push(p);
        }
    }
    out
}

fn parse_benchmark_header(trimmed: &str) -> Option<Option<u32>> {
    if trimmed == "Benchmark" {
        return Some(None);
    }
    if let Some(rest) = trimmed.strip_prefix("Benchmark ") {
        let token = rest.split_whitespace().next()?;
        if let Ok(v) = token.parse::<u32>() {
            return Some(Some(v));
        }
    }
    None
}

fn is_run_header_key(trimmed: &str) -> bool {
    let lower = trimmed.to_ascii_lowercase();
    [
        "scene:",
        "models missing",
        "commit:",
        "system:",
        "chip:",
        "memory:",
        "graphics:",
        "power:",
        "screen:",
        "picture:",
        "upscaler:",
        "small textures:",
        "milestone 2's speed gate",
        "not a speed measurement:",
        "the screen's rate is unknown",
        "graphics card time: this card",
        "off:",
        "disabled:",
        "without:",
        "flags:",
        "repeat:",
        "variant:",
    ]
    .iter()
    .any(|prefix| lower.starts_with(prefix))
}

fn parse_header_line(trimmed: &str, run: &mut BenchmarkRun, line_no: usize, missing: &mut Vec<MissingItem>) -> bool {
    let lower = trimmed.to_ascii_lowercase();

    if let Some(val) = strip_prefix_ci(trimmed, "scene:") {
        let v = val.trim();
        if v.is_empty() {
            missing.push(MissingItem {
                scope: format!("run {}", run.run_index),
                detail: format!("scene value empty/truncated on line {line_no}"),
            });
        } else {
            run.meta.scene = Some(v.to_owned());
        }
        return true;
    }
    if let Some(val) = strip_prefix_ci(trimmed, "models missing, drawn as collision shapes:") {
        run.meta.missing_models = Some(val.trim().to_owned());
        return true;
    }
    if let Some(val) = strip_prefix_ci(trimmed, "commit:") {
        let v = val.trim();
        if !v.is_empty() {
            run.meta.commit = Some(v.to_owned());
        }
        return true;
    }
    if let Some(val) = strip_prefix_ci(trimmed, "system:") {
        let v = val.trim();
        if !v.is_empty() {
            run.meta.system = Some(v.to_owned());
        }
        return true;
    }
    if let Some(val) = strip_prefix_ci(trimmed, "chip:") {
        let v = val.trim();
        if let Some((chip_part, cores_part)) = v.rsplit_once(',') {
            run.meta.chip = Some(chip_part.trim().to_owned());
            if let Some(n) = parse_leading_u32(cores_part.trim()) {
                run.meta.core_count = Some(n);
            }
        } else if !v.is_empty() {
            run.meta.chip = Some(v.to_owned());
        }
        return true;
    }
    if let Some(val) = strip_prefix_ci(trimmed, "memory:") {
        let v = val.trim();
        if !v.is_empty() {
            run.meta.memory = Some(v.to_owned());
        }
        return true;
    }
    if let Some(val) = strip_prefix_ci(trimmed, "graphics:") {
        let v = val.trim();
        if let Some(open) = v.rfind('(') {
            let name = v[..open].trim();
            if !name.is_empty() {
                run.meta.graphics = Some(name.to_owned());
            }
            let inside = v[open + 1..].trim_end_matches(')').trim();
            let mut parts = inside.split(',').map(str::trim);
            if let Some(backend) = parts.next().filter(|s| !s.is_empty()) {
                run.meta.graphics_backend = Some(backend.to_owned());
            }
            if let Some(dev) = parts.next().filter(|s| !s.is_empty()) {
                run.meta.graphics_device_type = Some(dev.to_owned());
            }
            if !v.ends_with(')') {
                missing.push(MissingItem {
                    scope: format!("run {}", run.run_index),
                    detail: format!("graphics line truncated on line {line_no}"),
                });
            }
        } else if !v.is_empty() {
            run.meta.graphics = Some(v.to_owned());
        }
        return true;
    }
    if let Some(val) = strip_prefix_ci(trimmed, "power:") {
        let v = val.trim();
        if !v.is_empty() {
            run.meta.power = Some(v.to_owned());
        }
        return true;
    }
    if let Some(val) = strip_prefix_ci(trimmed, "screen:") {
        let v = val.trim();
        for segment in v.split(';') {
            let seg = segment.trim();
            if seg.is_empty() {
                continue;
            }
            if let Some(screen) = parse_screen_segment(seg) {
                run.meta.screens.push(screen);
            } else {
                missing.push(MissingItem {
                    scope: format!("run {}", run.run_index),
                    detail: format!("screen info truncated/unreadable: \"{}\"", truncate_snippet(seg, 40)),
                });
            }
        }
        return true;
    }
    if let Some(val) = strip_prefix_ci(trimmed, "picture:") {
        let pic = parse_picture_line(val.trim(), run, line_no, missing);
        run.meta.picture = Some(pic);
        return true;
    }
    if let Some(val) = strip_prefix_ci(trimmed, "upscaler:") {
        let v = val.trim();
        if !v.is_empty() {
            run.meta.upscaler = Some(v.to_owned());
        }
        return true;
    }
    if let Some(val) = strip_prefix_ci(trimmed, "small textures:") {
        let v = val.trim();
        if !v.is_empty() {
            run.meta.small_textures = Some(v.to_owned());
        }
        return true;
    }
    if lower.starts_with("milestone 2's speed gate") {
        run.meta.speed_gate_note = Some(trimmed.to_owned());
        return true;
    }
    if let Some(val) = strip_prefix_ci(trimmed, "not a speed measurement:") {
        run.meta.not_a_speed_measurement = Some(val.trim().to_owned());
        return true;
    }
    if lower.starts_with("the screen's rate is unknown") {
        run.meta.screen_rate_unknown = true;
        return true;
    }
    if lower.starts_with("graphics card time: this card") {
        run.meta.gpu_timer_supported = Some(false);
        return true;
    }
    if let Some(val) = strip_prefix_ci(trimmed, "repeat:") {
        if let Some(n) = parse_leading_usize(val.trim()) {
            run.repeat_hint = Some(n);
        }
        return true;
    }
    if lower.starts_with("off:")
        || lower.starts_with("disabled:")
        || lower.starts_with("without:")
        || lower.starts_with("flags:")
        || lower.starts_with("variant:")
    {
        let extracted = extract_off_parts(trimmed);
        run.off_parts.extend(extracted);
        run.off_parts = dedup_parts(std::mem::take(&mut run.off_parts));
        return true;
    }

    false
}

fn parse_screen_segment(seg: &str) -> Option<ScreenInfo> {
    let (w, h, rest) = parse_dimensions_anywhere(seg)?;
    let lower = rest.to_ascii_lowercase();
    let refresh_hz = if lower.contains("unknown rate") {
        None
    } else if let Some(at_pos) = lower.find("at ") {
        let after_at = rest[at_pos + 3..].trim();
        parse_leading_f64(after_at).filter(|&hz| hz > 0.0)
    } else if let Some(hz_pos) = lower.find("hz") {
        let before = rest[..hz_pos].trim();
        before.split_whitespace().last().and_then(|t| t.parse::<f64>().ok()).filter(|&hz| hz > 0.0)
    } else {
        None
    };
    let scale = lower.find("scale").and_then(|pos| {
        let after = rest[pos + 5..].trim_start_matches(|c: char| c == ':' || c.is_whitespace());
        parse_leading_f64(after).filter(|&s| s > 0.0)
    });
    Some(ScreenInfo { width: w, height: h, refresh_hz, scale })
}

fn parse_picture_line(
    val: &str,
    run: &mut BenchmarkRun,
    line_no: usize,
    missing: &mut Vec<MissingItem>,
) -> PictureInfo {
    let mut pic = PictureInfo::default();
    let mut parts = val.split(',').map(str::trim);

    if let Some(first) = parts.next() {
        if let Some((w, h, _)) = parse_dimensions_anywhere(first) {
            pic.width = Some(w);
            pic.height = Some(h);
        } else {
            // Try partial width if truncated like `1920 x`
            if let Some(w) = parse_leading_u32(first) {
                pic.width = Some(w);
            }
            missing.push(MissingItem {
                scope: format!("run {}", run.run_index),
                detail: format!("picture resolution incomplete on line {line_no}: \"{first}\""),
            });
        }
    }

    let rest: Vec<&str> = parts.collect();
    for (idx, item) in rest.iter().enumerate() {
        let lower = item.to_ascii_lowercase();
        if lower.starts_with("waiting for the screen:") {
            pic.vsync_note = Some(item.split_once(':').map_or("", |(_, r)| r).trim().to_owned());
        } else if lower.starts_with("off:") || lower.starts_with("without:") || lower.starts_with("disabled:") {
            run.off_parts.extend(extract_off_parts(item));
            run.off_parts = dedup_parts(std::mem::take(&mut run.off_parts));
        } else if idx == 0 && !item.is_empty() {
            pic.quality = Some((*item).to_owned());
        } else if idx == 1 && !item.is_empty() {
            pic.light = Some((*item).to_owned());
        }
    }
    pic
}

fn parse_camera_header(trimmed: &str, line_no: usize, missing: &mut Vec<MissingItem>) -> Option<CameraSample> {
    let rest = strip_prefix_ci(trimmed, "camera ")?;
    let (raw_name, body) = rest.split_once(':')?;
    let raw_name = raw_name.trim();
    if raw_name.is_empty() {
        return None;
    }

    // Separate optional variant annotation on the camera name, e.g. `deck (without sea)` or `deck [off: shadows]`.
    let (name, off_parts) = split_camera_variant(raw_name);
    let body = body.trim();
    let mut cam = CameraSample { name: name.to_owned(), off_parts, ..CameraSample::default() };

    let body_upper = body.to_ascii_uppercase();
    if body_upper.contains("NOT MEASURED") {
        cam.unmeasured_reason = Some(body.to_owned());
        return Some(cam);
    }
    if body_upper.contains("NOT VALID") {
        cam.not_valid_reason = Some(body.to_owned());
        cam.notes.push(body.to_owned());
        if parse_leading_f64(body).is_none() {
            return Some(cam);
        }
    }

    if let Some(fps) = parse_leading_f64(body).filter(|&v| v >= 0.0) {
        cam.avg_fps = Some(fps);
    } else if !body.is_empty() {
        missing.push(MissingItem {
            scope: format!("camera {}", cam.name),
            detail: format!("camera header truncated on line {line_no}: \"{body}\""),
        });
    }

    if let Some((_, after_comma)) = body.split_once(',') {
        if let Some(n) = parse_leading_u64(after_comma.trim()) {
            cam.frame_count = Some(n);
        } else {
            missing.push(MissingItem {
                scope: format!("camera {}", cam.name),
                detail: format!("frame count cut off on line {line_no}"),
            });
        }
    } else if cam.avg_fps.is_some() {
        missing.push(MissingItem {
            scope: format!("camera {}", cam.name),
            detail: format!("frame count missing/truncated on line {line_no}"),
        });
    }

    Some(cam)
}

fn split_camera_variant(raw: &str) -> (&str, Vec<String>) {
    for (open, close) in [('(', ')'), ('[', ']')] {
        if let Some(start) = raw.find(open) {
            let base = raw[..start].trim();
            let inside = raw[start + 1..].trim_end_matches(close).trim();
            let off = extract_off_parts(inside);
            if !off.is_empty() && !base.is_empty() {
                return (base, off);
            }
        }
    }
    (raw, Vec::new())
}

fn looks_like_camera_body_line(trimmed: &str) -> bool {
    let lower = trimmed.to_ascii_lowercase();
    lower.starts_with("whole frame:")
        || lower.starts_with("frame time:")
        || lower.starts_with("graphics card:")
        || lower.starts_with("graphics card time:")
        || lower.starts_with("maybe held back")
        || lower.starts_with("triangles ")
        || lower.starts_with("within budget")
        || lower.starts_with("over budget")
}

fn parse_camera_body_line(
    trimmed: &str,
    cam: &mut CameraSample,
    in_gpu_section: &mut bool,
    line_no: usize,
    missing: &mut Vec<MissingItem>,
) -> bool {
    let lower = trimmed.to_ascii_lowercase();

    // Whole frame / v1 frame time line.
    if let Some(rest) = strip_prefix_ci(trimmed, "whole frame:").or_else(|| strip_prefix_ci(trimmed, "frame time:")) {
        *in_gpu_section = false;
        cam.frame = Some(parse_frame_stats(rest.trim(), &cam.name, line_no, missing));
        return true;
    }

    // `MAYBE HELD BACK: this fits the screen's 60 Hz. The machine may be faster`
    if lower.starts_with("maybe held back") {
        *in_gpu_section = false;
        cam.bench_held_back = true;
        if let Some(hz_pos) = lower.find("hz") {
            let before = trimmed[..hz_pos].trim();
            if let Some(hz) = before.split_whitespace().last().and_then(|t| t.parse::<f64>().ok())
                && hz.is_finite()
                && hz > 0.0
            {
                cam.bench_held_back_hz = Some(hz);
            }
        }
        return true;
    }

    // `graphics card time: NOT MEASURED, the timer gave no usable times`
    if let Some(rest) = strip_prefix_ci(trimmed, "graphics card time:") {
        *in_gpu_section = false;
        let rest = rest.trim();
        if rest.to_ascii_uppercase().contains("NOT MEASURED") || rest.to_ascii_lowercase().contains("no timer") {
            cam.gpu_unmeasured_reason = Some(rest.to_owned());
            return true;
        }
    }

    // `graphics card: 875.14 ms, median of 1 pictures`
    if let Some(rest) = strip_prefix_ci(trimmed, "graphics card:") {
        let rest = rest.trim();
        let mut gpu = cam.gpu.take().unwrap_or_default();
        if let Some(total) = parse_leading_f64(rest).filter(|&v| v >= 0.0) {
            gpu.total_ms = Some(total);
        } else {
            missing.push(MissingItem {
                scope: format!("camera {}", cam.name),
                detail: format!("graphics card total truncated on line {line_no}"),
            });
        }
        if let Some(pos) = rest.to_ascii_lowercase().find("median of") {
            let after = rest[pos + "median of".len()..].trim();
            if let Some(n) = parse_leading_u64(after) {
                gpu.pictures = Some(n);
            } else {
                missing.push(MissingItem {
                    scope: format!("camera {}", cam.name),
                    detail: format!("graphics card picture count truncated on line {line_no}"),
                });
            }
        }
        cam.gpu = Some(gpu);
        *in_gpu_section = true;
        return true;
    }

    // `the sea alone: NOT MEASURED, it couldn't be hidden`
    if let Some(rest) = strip_prefix_ci(trimmed, "the sea alone:") {
        let gpu = cam.gpu.get_or_insert_with(GpuBreakdown::default);
        gpu.sea_unmeasured_reason = Some(rest.trim().to_owned());
        return true;
    }

    // `note: ...` (including `note: NOT VALID, parts of the picture are missing: their shaders weren't ready`)
    if let Some(rest) = strip_prefix_ci(trimmed, "note:") {
        *in_gpu_section = false;
        let note_text = rest.trim().to_owned();
        if note_text.to_ascii_uppercase().contains("NOT VALID") {
            cam.not_valid_reason = Some(note_text.clone());
        }
        cam.notes.push(note_text);
        return true;
    }

    // Standalone `NOT VALID...` line inside a camera block.
    if lower.starts_with("not valid") {
        *in_gpu_section = false;
        cam.not_valid_reason = Some(trimmed.to_owned());
        cam.notes.push(trimmed.to_owned());
        return true;
    }

    // `<N> pictures had impossible times and weren't counted`
    if lower.contains("pictures had impossible times") {
        *in_gpu_section = false;
        cam.unusable_pictures = parse_leading_u64(trimmed);
        return true;
    }

    // `triangles 160680 + 50384 in shadows, draws 21 + 38, textures 4.6 MB`
    if let Some(rest) = strip_prefix_ci(trimmed, "triangles ") {
        *in_gpu_section = false;
        cam.scene_stats = Some(parse_scene_stats(rest.trim(), &cam.name, line_no, missing));
        return true;
    }

    // v2: `passes 20, pixels shaded outside shadows: ...`
    if let Some(rest) = strip_prefix_ci(trimmed, "passes ") {
        *in_gpu_section = false;
        cam.passes_count = parse_leading_u32(rest.trim());
        if let Some((_, px)) = rest.split_once(':') {
            parse_pixels_value(px.trim(), cam);
        }
        return true;
    }

    // v3: `kinds of passes Bevy names: 20`
    if let Some(rest) = strip_prefix_ci(trimmed, "kinds of passes bevy names:") {
        *in_gpu_section = false;
        cam.passes_count = parse_leading_u32(rest.trim());
        return true;
    }

    // v3: `pixels shaded in those: 1.50 million. Shadows, tones...`
    if let Some(rest) = strip_prefix_ci(trimmed, "pixels shaded in those:") {
        *in_gpu_section = false;
        parse_pixels_value(rest.trim(), cam);
        return true;
    }

    // `within budget` / `OVER BUDGET: ...`
    if lower == "within budget" || lower.starts_with("within budget ") {
        *in_gpu_section = false;
        cam.budget = Some(BudgetVerdict::Within);
        return true;
    }
    if let Some(rest) = strip_prefix_ci(trimmed, "over budget:") {
        *in_gpu_section = false;
        cam.budget = Some(BudgetVerdict::Over(rest.trim().to_owned()));
        return true;
    }

    // GPU part breakdown lines: `<val> <part name>` or `<val> of all that is the sea`.
    // Recognized either while inside a `graphics card:` section OR whenever the label matches a known GPU part / sea line
    // (survives even if the `graphics card:` header line itself was accidentally cut out!).
    if let Some((val, label)) = parse_number_and_label(trimmed) {
        let label_lower = label.to_ascii_lowercase();
        let is_sea_line = label_lower.starts_with("of all that is the sea");
        let is_known_part =
            KNOWN_GPU_PARTS.iter().any(|known| label_lower == *known || known.starts_with(&label_lower));
        if *in_gpu_section || is_sea_line || (is_known_part && label.len() >= 8) {
            let gpu = cam.gpu.get_or_insert_with(GpuBreakdown::default);
            if is_sea_line {
                gpu.sea_isolated_ms = Some(val);
            } else if val >= 0.0 {
                // Canonicalize truncated known part name if unambiguous, otherwise keep exact trimmed label.
                let canonical = KNOWN_GPU_PARTS
                    .iter()
                    .find(|known| **known == label_lower)
                    .map(|s| (*s).to_owned())
                    .unwrap_or_else(|| collapse_spaces(label));
                gpu.parts_ms.insert(canonical, val);
            }
            return true;
        }
    }

    false
}

fn parse_frame_stats(rest: &str, camera: &str, line_no: usize, missing: &mut Vec<MissingItem>) -> FrameStats {
    let mut stats = FrameStats::default();
    let lower = rest.to_ascii_lowercase();

    stats.median_ms = extract_labeled_number(rest, &lower, "median");
    stats.p95_ms = extract_labeled_number(rest, &lower, "95%");
    stats.p99_ms = extract_labeled_number(rest, &lower, "99%");
    stats.worst_ms = extract_labeled_number(rest, &lower, "worst");

    let mut missing_fields = Vec::new();
    if stats.median_ms.is_none() {
        missing_fields.push("median");
    }
    if stats.p95_ms.is_none() {
        missing_fields.push("95%");
    }
    if stats.p99_ms.is_none() {
        missing_fields.push("99%");
    }
    if stats.worst_ms.is_none() {
        missing_fields.push("worst");
    }

    if !missing_fields.is_empty() {
        stats.truncated = true;
        missing.push(MissingItem {
            scope: format!("camera {camera}"),
            detail: format!("whole frame line truncated on line {line_no} (missing: {})", missing_fields.join(", ")),
        });
    }
    stats
}

fn extract_labeled_number(original: &str, lower: &str, label: &str) -> Option<f64> {
    let pos = lower.find(label)?;
    let after = original[pos + label.len()..].trim_start_matches(|c: char| c == ':' || c.is_whitespace());
    parse_leading_f64(after).filter(|&v| v >= 0.0)
}

fn parse_scene_stats(rest: &str, camera: &str, line_no: usize, missing: &mut Vec<MissingItem>) -> SceneStats {
    let mut s = SceneStats::default();
    let lower = rest.to_ascii_lowercase();

    // `160680 + 50384 in shadows`
    if let Some((v, sh)) = parse_pair_plus(rest) {
        s.view_triangles = Some(v);
        s.shadow_triangles = Some(sh);
    } else if let Some(v) = parse_leading_u64(rest) {
        s.view_triangles = Some(v);
    }

    if let Some(pos) = lower.find("draws") {
        let after = rest[pos + "draws".len()..].trim();
        if let Some((v, sh)) = parse_pair_plus(after) {
            s.view_draws = Some(v);
            s.shadow_draws = Some(sh);
        } else if let Some(v) = parse_leading_u64(after) {
            s.view_draws = Some(v);
        }
    }

    if let Some(pos) = lower.find("textures") {
        let after = rest[pos + "textures".len()..].trim();
        s.texture_mb = parse_leading_f64(after).filter(|&v| v >= 0.0);
    }

    if s.view_triangles.is_none() || s.view_draws.is_none() || s.texture_mb.is_none() {
        missing.push(MissingItem {
            scope: format!("camera {camera}"),
            detail: format!("scene stats line partially truncated on line {line_no}"),
        });
    }
    s
}

fn parse_pair_plus(s: &str) -> Option<(u64, u64)> {
    let first = parse_leading_u64(s)?;
    let plus_pos = s.find('+')?;
    let second = parse_leading_u64(s[plus_pos + 1..].trim())?;
    Some((first, second))
}

fn parse_pixels_value(px: &str, cam: &mut CameraSample) {
    let lower = px.to_ascii_lowercase();
    if lower.contains("doesn't count") || lower.contains("does not count") {
        cam.pixels_not_counted = true;
    } else if let Some(val) = parse_leading_f64(px).filter(|&v| v >= 0.0) {
        cam.pixels_shaded_millions = Some(val);
    }
}

fn parse_number_and_label(s: &str) -> Option<(f64, &str)> {
    let mut end = 0;
    let bytes = s.as_bytes();
    if bytes.is_empty() {
        return None;
    }
    if bytes[0] == b'-' || bytes[0] == b'+' {
        end = 1;
    }
    let mut digits = 0;
    let mut seen_dot = false;
    while end < bytes.len() {
        let b = bytes[end];
        if b.is_ascii_digit() {
            digits += 1;
            end += 1;
        } else if b == b'.' && !seen_dot {
            seen_dot = true;
            end += 1;
        } else {
            break;
        }
    }
    if digits == 0 || end >= bytes.len() || !bytes[end].is_ascii_whitespace() {
        return None;
    }
    let val: f64 = s[..end].parse().ok()?;
    if !val.is_finite() {
        return None;
    }
    let label = s[end..].trim();
    if label.is_empty() {
        return None;
    }
    Some((val, label))
}

fn parse_dimensions_anywhere(s: &str) -> Option<(u32, u32, &str)> {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let start_w = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            let w_str = &s[start_w..i];
            let mut j = i;
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            if j < bytes.len() && (bytes[j] == b'x' || bytes[j] == b'X') {
                j += 1;
                while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
                let start_h = j;
                while j < bytes.len() && bytes[j].is_ascii_digit() {
                    j += 1;
                }
                if j > start_h
                    && let (Ok(w), Ok(h)) = (w_str.parse::<u32>(), s[start_h..j].parse::<u32>())
                    && w >= 64
                    && h >= 64
                {
                    return Some((w, h, s[j..].trim()));
                }
            }
        } else {
            i += 1;
        }
    }
    None
}

fn parse_leading_f64(s: &str) -> Option<f64> {
    let s = s.trim_start();
    let bytes = s.as_bytes();
    if bytes.is_empty() {
        return None;
    }
    let mut end = 0;
    if bytes[0] == b'-' || bytes[0] == b'+' {
        end = 1;
    }
    let mut digits = 0;
    let mut seen_dot = false;
    while end < bytes.len() {
        let b = bytes[end];
        if b.is_ascii_digit() {
            digits += 1;
            end += 1;
        } else if b == b'.' && !seen_dot {
            seen_dot = true;
            end += 1;
        } else {
            break;
        }
    }
    if digits == 0 {
        return None;
    }
    let val: f64 = s[..end].parse().ok()?;
    val.is_finite().then_some(val)
}

fn parse_leading_u64(s: &str) -> Option<u64> {
    let s = s.trim_start();
    let end = s.bytes().take_while(|b| b.is_ascii_digit()).count();
    if end == 0 { None } else { s[..end].parse().ok() }
}

fn parse_leading_u32(s: &str) -> Option<u32> {
    parse_leading_u64(s).and_then(|v| u32::try_from(v).ok())
}

fn parse_leading_usize(s: &str) -> Option<usize> {
    parse_leading_u64(s).and_then(|v| usize::try_from(v).ok())
}

fn strip_prefix_ci<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    let prefix_len = prefix.len();
    if s.len() >= prefix_len && s.is_char_boundary(prefix_len) && s[..prefix_len].eq_ignore_ascii_case(prefix) {
        Some(&s[prefix_len..])
    } else {
        None
    }
}

fn collapse_spaces(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn looks_like_truncated_report_line(trimmed: &str) -> bool {
    let lower = trimmed.to_ascii_lowercase();
    [
        "benchmark",
        "camera ",
        "whole frame",
        "frame time",
        "graphics card",
        "triangles",
        "picture",
        "screen",
        "median ",
        "within bud",
        "over bud",
        "kinds of passes",
        "pixels shaded",
        "the sea alone",
    ]
    .iter()
    .any(|p| lower.starts_with(p))
}

fn truncate_snippet(s: &str, max_chars: usize) -> String {
    let mut out: String = s.chars().take(max_chars).collect();
    if s.chars().count() > max_chars {
        out.push_str("...");
    }
    out
}

/// Audits parsed runs to explicitly record every missing header, GPU breakdown, sea isolation, physics, or camera section.
fn audit_missing(doc: &mut ParsedDocument) {
    if doc.runs.is_empty() && doc.physics.is_empty() {
        doc.missing.push(MissingItem {
            scope: "document".to_owned(),
            detail: "no readable benchmark runs or cameras found".to_owned(),
        });
        return;
    }

    let multi = doc.runs.len() > 1;
    for run in &doc.runs {
        let scope = if multi { format!("run {}", run.run_index) } else { "header".to_owned() };

        if !run.has_header {
            doc.missing.push(MissingItem {
                scope: scope.clone(),
                detail: "Benchmark header line missing (may have been cut off at the top)".to_owned(),
            });
        }
        if run.meta.graphics.is_none() {
            doc.missing.push(MissingItem { scope: scope.clone(), detail: "graphics adapter line missing".to_owned() });
        }
        if run.meta.picture.is_none() {
            doc.missing.push(MissingItem {
                scope: scope.clone(),
                detail: "picture resolution/quality line missing".to_owned(),
            });
        }
        if run.meta.screens.is_empty() {
            doc.missing.push(MissingItem {
                scope: scope.clone(),
                detail: "screen resolution/refresh-rate line missing".to_owned(),
            });
        } else if run.meta.screen_rate_unknown || run.meta.primary_refresh_hz().is_none() {
            doc.missing.push(MissingItem {
                scope: scope.clone(),
                detail: "screen refresh rate unknown (VSync check uses standard rates)".to_owned(),
            });
        }

        if run.cameras.is_empty() && run.extra.is_none() {
            doc.missing.push(MissingItem {
                scope: scope.clone(),
                detail: "no camera measurements found in this run".to_owned(),
            });
            continue;
        }

        if !run.cameras.is_empty() {
            // Check if standard benchmark.scenario.ron cameras are missing (e.g. paste cut off at bottom).
            if run.meta.scene.as_deref().is_some_and(|s| s.contains("benchmark.scenario.ron")) {
                let present: BTreeSet<&str> = run.cameras.iter().map(|c| c.name.as_str()).collect();
                let absent: Vec<&str> =
                    BENCHMARK_SCENARIO_CAMERAS.iter().copied().filter(|c| !present.contains(c)).collect();
                if !absent.is_empty() {
                    doc.missing.push(MissingItem {
                        scope: scope.clone(),
                        detail: format!("missing cameras from benchmark.scenario.ron: {}", absent.join(", ")),
                    });
                }
            }

            let mut cameras_with_gpu = 0usize;
            let mut cameras_with_sea = 0usize;
            for cam in &run.cameras {
                let cam_scope = if multi {
                    format!("run {} / camera {}", run.run_index, cam.name)
                } else {
                    format!("camera {}", cam.name)
                };
                if let Some(reason) = &cam.unmeasured_reason {
                    doc.missing.push(MissingItem { scope: cam_scope, detail: reason.clone() });
                    continue;
                }
                if let Some(reason) = &cam.not_valid_reason {
                    doc.missing.push(MissingItem {
                        scope: cam_scope.clone(),
                        detail: format!("excluded from medians: {reason}"),
                    });
                }
                if cam.frame.is_none() {
                    doc.missing.push(MissingItem {
                        scope: cam_scope.clone(),
                        detail: "whole frame timing line missing".to_owned(),
                    });
                }
                if let Some(reason) = &cam.gpu_unmeasured_reason {
                    doc.missing.push(MissingItem {
                        scope: cam_scope.clone(),
                        detail: format!("GPU timing unavailable: {reason}"),
                    });
                }
                if let Some(gpu) = &cam.gpu {
                    cameras_with_gpu += 1;
                    if gpu.sea_isolated_ms.is_some() {
                        cameras_with_sea += 1;
                    } else if let Some(reason) = &gpu.sea_unmeasured_reason {
                        doc.missing.push(MissingItem {
                            scope: cam_scope.clone(),
                            detail: format!("isolated sea cost unavailable: {reason}"),
                        });
                    }
                }
            }

            if run.meta.gpu_timer_supported == Some(false) {
                doc.missing.push(MissingItem {
                    scope: scope.clone(),
                    detail: "GPU pass timings unavailable (card or driver has no timer)".to_owned(),
                });
            } else if run.off_parts.is_empty() && cameras_with_gpu == 0 {
                doc.missing.push(MissingItem {
                    scope: scope.clone(),
                    detail: "GPU pass timings absent (no `graphics card:` section)".to_owned(),
                });
            } else if cameras_with_gpu > 0 && cameras_with_gpu < run.cameras.len() {
                doc.missing.push(MissingItem {
                    scope: scope.clone(),
                    detail: format!(
                        "GPU pass timings present on only {cameras_with_gpu} of {} cameras",
                        run.cameras.len()
                    ),
                });
            }

            if cameras_with_gpu > 0 && cameras_with_sea == 0 {
                let already_noted = doc.missing.iter().any(|m| m.detail.contains("isolated sea cost"));
                if !already_noted {
                    doc.missing.push(MissingItem {
                        scope: scope.clone(),
                        detail: "isolated sea cost (`of all that is the sea`) absent".to_owned(),
                    });
                }
            }
        }

        // Audit `bench/extra.rs` section for skipped, unmeasured, or missing GPU entries.
        if let Some(extra) = &run.extra {
            for entry in &extra.entries {
                let extra_scope = if multi {
                    format!("run {} / {} ({})", run.run_index, extra.quality, entry.name)
                } else {
                    format!("{} ({})", extra.quality, entry.name)
                };
                if let Some(reason) = &entry.skipped_reason {
                    doc.missing.push(MissingItem { scope: extra_scope, detail: reason.clone() });
                } else if let Some(reason) = &entry.unmeasured_reason {
                    doc.missing.push(MissingItem { scope: extra_scope, detail: reason.clone() });
                } else if let Some(reason) = &entry.not_valid_reason {
                    doc.missing
                        .push(MissingItem { scope: extra_scope, detail: format!("excluded from medians: {reason}") });
                } else if entry.gpu_not_measured {
                    doc.missing
                        .push(MissingItem { scope: extra_scope, detail: "graphics card NOT MEASURED".to_owned() });
                }
            }
        }
    }

    // Audit processor physics section (`physics, on 1 of N processor cores...`).
    if doc.physics.is_empty() && !doc.runs.is_empty() {
        doc.missing.push(MissingItem {
            scope: "physics".to_owned(),
            detail: "physics section absent (no `physics, on ...` benchmark lines)".to_owned(),
        });
    } else {
        for phys in &doc.physics {
            if phys.rows.is_empty() {
                doc.missing.push(MissingItem {
                    scope: "physics".to_owned(),
                    detail: "physics header found with no measured scenarios".to_owned(),
                });
            }
            for row in &phys.rows {
                if let Some(reason) = &row.unmeasured_reason {
                    doc.missing.push(MissingItem { scope: format!("physics ({})", row.name), detail: reason.clone() });
                }
            }
        }
    }

    // Deduplicate identical missing entries while preserving order.
    let mut seen = BTreeSet::new();
    doc.missing.retain(|item| seen.insert((item.scope.clone(), item.detail.clone())));
}

fn is_framed_divider(trimmed: &str) -> bool {
    trimmed.starts_with("---")
        || trimmed.starts_with("===")
        || trimmed.starts_with('#')
        || (trimmed.starts_with('[') && trimmed.ends_with(']'))
}

/// Parses `camera <name> again, in <Quality>. Each line changes one thing against the first:`.
fn parse_extra_header(trimmed: &str) -> Option<ExtraSection> {
    let rest = strip_prefix_ci(trimmed, "camera ")?;
    let lower = rest.to_ascii_lowercase();
    let again_pos = lower.find(" again, in ")?;
    let camera = rest[..again_pos].trim();
    if camera.is_empty() {
        return None;
    }
    let after_in = rest[again_pos + " again, in ".len()..].trim();
    let quality = after_in.split(['.', ':', ',']).next().unwrap_or("Medium").trim();
    let quality = if quality.is_empty() { "Medium" } else { quality };
    Some(ExtraSection { camera: camera.to_owned(), quality: quality.to_owned(), entries: Vec::new() })
}

fn looks_like_extra_entry(trimmed: &str) -> bool {
    let Some((_, body)) = trimmed.split_once(':') else { return false };
    let body_lower = body.trim().to_ascii_lowercase();
    body_lower.starts_with("frame ") || body_lower.starts_with("skipped,")
}

/// Parses one line of `bench/extra.rs`:
/// `  <change name>: frame X.X ms (+Y.Y), graphics card A.AA ms (+B.BB), its parts p0 p1 p2 p3 p4. ...`
/// or `  <change name>: SKIPPED, <why>` or `  <change name>: NOT MEASURED, ...`.
fn parse_extra_entry(trimmed: &str, extra: &mut ExtraSection, line_no: usize, missing: &mut Vec<MissingItem>) -> bool {
    let Some((raw_name, raw_body)) = trimmed.split_once(':') else { return false };
    let name = collapse_spaces(raw_name.trim());
    let body = raw_body.trim();
    if name.is_empty() {
        return false;
    }

    let mut entry = classify_extra_name(&name, extra.entries.is_empty());
    let body_lower = body.to_ascii_lowercase();

    if body_lower.starts_with("skipped") {
        entry.skipped_reason = Some(body.to_owned());
        extra.entries.push(entry);
        return true;
    }

    if body_lower.contains("not measured") && !body_lower.starts_with("frame ") {
        entry.unmeasured_reason = Some(body.to_owned());
        extra.entries.push(entry);
        return true;
    }

    if body_lower.contains("not valid") {
        entry.not_valid_reason = Some(body.to_owned());
        if !body_lower.starts_with("frame ") {
            extra.entries.push(entry);
            return true;
        }
    }

    if !body_lower.starts_with("frame ") {
        return false;
    }

    // Parse `frame X.X ms [(+Y.Y)]`
    let after_frame = body["frame ".len()..].trim_start();
    if let Some(frame_ms) = parse_leading_f64(after_frame).filter(|&v| v >= 0.0) {
        entry.frame_ms = Some(frame_ms);
        entry.frame_delta_ms = parse_paren_delta_before(after_frame, &[',', '.']);
    } else {
        missing.push(MissingItem {
            scope: format!("{} ({})", extra.quality, entry.name),
            detail: format!("extra line frame time truncated on line {line_no}"),
        });
    }

    // Parse `, graphics card ...`
    if let Some(pos) = body_lower.find("graphics card") {
        let after_gc = body[pos + "graphics card".len()..].trim_start();
        let after_gc_lower = after_gc.to_ascii_lowercase();
        if after_gc_lower.starts_with("not measured") {
            entry.gpu_not_measured = true;
        } else if let Some(gpu_ms) = parse_leading_f64(after_gc).filter(|&v| v >= 0.0) {
            entry.gpu_ms = Some(gpu_ms);
            entry.gpu_delta_ms = parse_paren_delta_before(after_gc, &[',', '.']);
        } else {
            missing.push(MissingItem {
                scope: format!("{} ({})", extra.quality, entry.name),
                detail: format!("extra line graphics card time truncated on line {line_no}"),
            });
        }
    }

    // Parse `, its parts p0 p1 p2 p3 p4`
    if let Some(pos) = body_lower.find("its parts") {
        let after_parts = body[pos + "its parts".len()..].trim_start();
        // Stop at the first `. ` sentence boundary (NOT at decimal points inside numbers!).
        let parts_slice = split_before_sentence_boundary(after_parts);
        let mut parsed_count = 0usize;
        for (idx, token) in parts_slice.split_whitespace().enumerate() {
            let clean_tok = token.trim_end_matches([',', '.']);
            let Ok(val) = clean_tok.parse::<f64>() else { break };
            if !val.is_finite() || val < 0.0 {
                break;
            }
            if let Some(&part_name) = KNOWN_GPU_PARTS.get(idx) {
                entry.gpu_parts_ms.insert(part_name.to_owned(), val);
                parsed_count += 1;
            }
        }
        if parsed_count < KNOWN_GPU_PARTS.len() {
            missing.push(MissingItem {
                scope: format!("{} ({})", extra.quality, entry.name),
                detail: format!(
                    "extra line GPU parts truncated on line {line_no} ({parsed_count} of {} parts read)",
                    KNOWN_GPU_PARTS.len()
                ),
            });
        }
    }

    // Parse `. Really W x H, the window didn't fit`
    if let Some(pos) = body_lower.find("really ")
        && let Some((w, h, _)) = parse_dimensions_anywhere(&body[pos + "really ".len()..])
    {
        entry.actual_size = Some((w, h));
    }

    // Parse `. Never got steady`
    if body_lower.contains("never got steady") {
        entry.never_got_steady = true;
    }

    // Parse `. Maybe held back by the screen's N Hz`
    if let Some(pos) = body_lower.find("maybe held back") {
        let tail = &body[pos..];
        let tail_lower = tail.to_ascii_lowercase();
        if let Some(hz_pos) = tail_lower.find("hz") {
            let before = tail[..hz_pos].trim();
            if let Some(hz) = before.split_whitespace().last().and_then(|t| t.parse::<f64>().ok())
                && hz.is_finite()
                && hz > 0.0
            {
                entry.held_back_hz = Some(hz);
            }
        }
    }

    extra.entries.push(entry);
    true
}

fn classify_extra_name(name: &str, is_first: bool) -> ExtraEntry {
    let lower = name.to_ascii_lowercase();
    let mut entry = ExtraEntry { name: name.to_owned(), ..ExtraEntry::default() };

    if lower.contains("like the first") {
        entry.kind = ExtraEntryKind::RepeatBaseline;
        return entry;
    }

    if !lower.contains("without")
        && let Some((w, h, _)) = parse_dimensions_anywhere(name)
    {
        entry.requested_size = Some((w, h));
        entry.kind = if is_first { ExtraEntryKind::Baseline } else { ExtraEntryKind::Resolution };
        return entry;
    }

    if let Some(rest) = strip_prefix_ci(name, "without ") {
        entry.kind = ExtraEntryKind::Ablation;
        entry.subsystem = Some(canonicalize_extra_subsystem(rest.trim()));
        return entry;
    }

    if let Some(pos) = lower.find(" without ") {
        let left = name[..pos].trim();
        let right = name[pos + " without ".len()..].trim();
        let right_clean = strip_prefix_ci(right, "their ")
            .or_else(|| strip_prefix_ci(right, "its "))
            .or_else(|| strip_prefix_ci(right, "the "))
            .unwrap_or(right)
            .trim();
        entry.kind = ExtraEntryKind::Ablation;
        entry.subsystem = Some(format!("{left} {right_clean}"));
        return entry;
    }

    if is_first {
        entry.kind = ExtraEntryKind::Baseline;
    } else {
        entry.kind = ExtraEntryKind::Ablation;
        entry.subsystem = Some(name.to_owned());
    }
    entry
}

/// Canonicalizes `bench/extra.rs` `without ...` subsystem labels across benchmark revisions.
///
/// Commit `449d37c` renamed `without corner shading (SSAO)` to
/// `without corner shading (SSAO) and without the depth pass it needs` because disabling SSAO also
/// removes the depth prepass it requires. Mapping both forms to the same label names the depth pass
/// in the reported cost and keeps diffs matched across old and new reports.
fn canonicalize_extra_subsystem(raw: &str) -> String {
    let lower = raw.to_ascii_lowercase();
    if lower == "corner shading (ssao)"
        || lower == "corner shading (ssao) and without the depth pass it needs"
        || (lower.starts_with("corner shading (ssao)") && lower.contains("depth pass"))
    {
        "corner shading (SSAO) + depth pass".to_owned()
    } else {
        raw.to_owned()
    }
}

/// Extracts `(+Y.Y)` or `(-Y.Y)` appearing before the next `,` or `. ` clause boundary.
fn parse_paren_delta_before(slice: &str, _stops: &[char]) -> Option<f64> {
    // Only inspect up to the next `,` or `. ` (sentence boundary).
    let comma_end = slice.find(',').unwrap_or(slice.len());
    let sent_end = split_before_sentence_boundary(slice).len();
    let window = &slice[..comma_end.min(sent_end)];
    let open = window.find('(')?;
    let inside = &window[open + 1..];
    parse_leading_f64(inside)
}

/// Returns the prefix before `. ` followed by an ASCII letter (e.g., `. Really`, `. Never`, `. Maybe`).
fn split_before_sentence_boundary(s: &str) -> &str {
    let bytes = s.as_bytes();
    for i in 0..bytes.len().saturating_sub(2) {
        if bytes[i] == b'.' && bytes[i + 1] == b' ' && bytes[i + 2].is_ascii_alphabetic() {
            return &s[..i];
        }
    }
    s
}

/// Parses `physics, on 1 of 3 processor cores. A step has 16.7 ms at 60 steps per second`.
fn parse_physics_header(trimmed: &str) -> PhysicsSection {
    let lower = trimmed.to_ascii_lowercase();
    let mut phys = PhysicsSection::default();

    if let Some(pos) = lower.find("on ") {
        let after_on = trimmed[pos + 3..].trim_start();
        phys.cores_used = parse_leading_u32(after_on);
        if let Some(of_pos) = after_on.to_ascii_lowercase().find(" of ") {
            let after_of = after_on[of_pos + 4..].trim_start();
            phys.cores_total = parse_leading_u32(after_of);
        }
    }
    if let Some(pos) = lower.find("has ") {
        phys.step_budget_ms = parse_leading_f64(&trimmed[pos + 4..]).filter(|&v| v > 0.0);
    }
    if let Some(pos) = lower.find("at ") {
        phys.steps_per_second = parse_leading_f64(&trimmed[pos + 3..]).filter(|&v| v > 0.0);
    }

    phys
}

/// Parses one scenario row in `bench_physics.rs`:
/// `  ship at sea, 10 crates: median 0.28 ms, 95% 0.57, worst 72.48, 15476 steps, 10 crates still aboard`
/// or `  ship at sea, 100 crates: NOT MEASURED, <reason>`.
fn parse_physics_row(trimmed: &str, line_no: usize, missing: &mut Vec<MissingItem>) -> Option<PhysicsRow> {
    let (raw_name, raw_body) = trimmed.split_once(':')?;
    let name = collapse_spaces(raw_name.trim());
    let body = raw_body.trim();
    if name.is_empty() || body.is_empty() {
        return None;
    }

    let body_lower = body.to_ascii_lowercase();
    if body_lower.contains("not measured") {
        return Some(PhysicsRow { name, unmeasured_reason: Some(body.to_owned()), ..PhysicsRow::default() });
    }

    if !body_lower.contains("median") {
        return None;
    }

    let median_ms = extract_labeled_number(body, &body_lower, "median");
    let p95_ms = extract_labeled_number(body, &body_lower, "95%");
    let worst_ms = extract_labeled_number(body, &body_lower, "worst");

    let (steps, status) = if let Some(steps_pos) = body_lower.find(" steps") {
        let before = body[..steps_pos].trim_end();
        let steps_val = before.rsplit([',', ' ']).next().and_then(|t| t.parse::<u64>().ok());
        let after = body[steps_pos + " steps".len()..].trim_start_matches(|c: char| c == ',' || c.is_whitespace());
        let status_opt = (!after.is_empty()).then(|| collapse_spaces(after));
        (steps_val, status_opt)
    } else {
        (None, None)
    };

    let mut missing_fields = Vec::new();
    if median_ms.is_none() {
        missing_fields.push("median");
    }
    if p95_ms.is_none() {
        missing_fields.push("95%");
    }
    if worst_ms.is_none() {
        missing_fields.push("worst");
    }
    if steps.is_none() {
        missing_fields.push("steps");
    }

    let truncated = !missing_fields.is_empty();
    if truncated {
        missing.push(MissingItem {
            scope: format!("physics ({name})"),
            detail: format!("physics row truncated on line {line_no} (missing: {})", missing_fields.join(", ")),
        });
    }

    Some(PhysicsRow { name, median_ms, p95_ms, worst_ms, steps, status, unmeasured_reason: None, truncated })
}
