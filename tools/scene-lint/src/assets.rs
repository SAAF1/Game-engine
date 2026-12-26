//! Static linter for RON/JSON scenarios, sea states, skies, looks, models,
//! surface materials, and `assets/CREDITS.md` coverage.

use crate::{Finding, LintReport, collect_files, display_rel};
use ron::value::{Map as RonMap, Number as RonNumber, Value as RonValue};
use serde_json::Value as JsonValue;
use std::f64::consts::TAU;
use std::path::Path;

pub const RULE_PARSE_ERROR: &str = "asset/parse-error";
pub const RULE_NON_FINITE: &str = "asset/non-finite-number";
pub const RULE_INVALID_QUATERNION: &str = "asset/invalid-quaternion";
pub const RULE_INVALID_SCALE: &str = "asset/invalid-scale";
pub const RULE_MISSING_FILE: &str = "asset/missing-file";
pub const RULE_LOD_THRESHOLD: &str = "asset/lod-threshold";
pub const RULE_SEA_FOLDING: &str = "asset/sea-folding";
pub const RULE_SKY_INVALID_SUN: &str = "asset/sky-invalid-sun";
pub const RULE_SURFACE_INVALID: &str = "asset/surface-invalid";
pub const RULE_UNCREDITED: &str = "asset/uncredited";

/// Maximum physically reachable screen-height ratio for a unit sphere at 60° vertical FOV:
/// `1 / tan(60° / 2) = 1 / tan(30°) = sqrt(3) ≈ 1.73205`.
pub const MAX_LOD_THRESHOLD_60_FOV: f64 = 1.732_050_807_568_877_2;

/// Binary/media asset extensions that must be covered by `assets/CREDITS.md`.
const CREDITED_ASSET_EXTS: &[&str] =
    &["glb", "gltf", "webp", "png", "jpg", "jpeg", "ktx2", "exr", "hdr", "wav", "ogg", "mp3", "bin"];

/// Runs all asset, scenario, sea, look, sky, surface, and credits checks under `root`.
pub fn lint_assets_in_dir(root: &Path) -> LintReport {
    let mut files = Vec::new();
    for sub in ["scenarios", "assets"] {
        let dir = root.join(sub);
        if dir.is_dir() {
            collect_files(&dir, &mut files);
        }
    }
    let mut report = LintReport::default();
    for path in &files {
        let rel = display_rel(root, path);
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if name.ends_with(".scenario.ron")
            || name.ends_with(".sea.ron")
            || name.ends_with(".model.ron")
            || name.ends_with(".sky.ron")
            || name.ends_with(".look.ron")
        {
            report.files_checked += 1;
            match std::fs::read_to_string(path) {
                Ok(text) => report.findings.extend(lint_ron_file(root, path, &rel, &text)),
                Err(err) => {
                    report.findings.push(Finding::error(RULE_PARSE_ERROR, rel, 1, format!("failed to read: {err}")));
                }
            }
        } else if name.ends_with(".surface.json") || name.ends_with(".cook.json") {
            report.files_checked += 1;
            match std::fs::read_to_string(path) {
                Ok(text) => report.findings.extend(lint_json_file(root, path, &rel, &text)),
                Err(err) => {
                    report.findings.push(Finding::error(RULE_PARSE_ERROR, rel, 1, format!("failed to read: {err}")));
                }
            }
        }
    }

    let credits_path = root.join("assets/CREDITS.md");
    if credits_path.is_file() {
        report.files_checked += 1;
        report.findings.extend(lint_credits_coverage(root, &credits_path));
    }

    report
}

/// Lints a RON file (`.scenario.ron`, `.sea.ron`, `.model.ron`, `.sky.ron`, or `.look.ron`).
pub fn lint_ron_file(root: &Path, full_path: &Path, rel: &Path, text: &str) -> Vec<Finding> {
    let mut findings = Vec::new();
    let value: RonValue = match ron::from_str(text) {
        Ok(v) => v,
        Err(err) => {
            findings.push(Finding::error(
                RULE_PARSE_ERROR,
                rel,
                err.span.start.line.max(1),
                format!("RON parse error: {}", err.code),
            ));
            return findings;
        }
    };

    check_ron_generic(rel, text, &value, "$", &mut findings);

    let name = full_path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    let parent = full_path.parent().unwrap_or(root);
    if name.ends_with(".scenario.ron") {
        check_scenario_ron(parent, rel, text, &value, &mut findings);
    } else if name.ends_with(".sea.ron") {
        check_sea_ron(rel, text, &value, &mut findings);
    } else if name.ends_with(".model.ron") {
        check_model_ron(root, parent, rel, text, &value, &mut findings);
    } else if name.ends_with(".sky.ron") {
        check_sky_ron(parent, rel, text, &value, &mut findings);
    } else if name.ends_with(".look.ron") {
        check_look_ron(parent, rel, text, &value, &mut findings);
    }
    findings
}

/// Lints a JSON file (`.surface.json` or `.cook.json`).
pub fn lint_json_file(root: &Path, full_path: &Path, rel: &Path, text: &str) -> Vec<Finding> {
    let mut findings = Vec::new();
    let value: JsonValue = match serde_json::from_str(text) {
        Ok(v) => v,
        Err(err) => {
            findings.push(Finding::error(RULE_PARSE_ERROR, rel, err.line().max(1), format!("JSON parse error: {err}")));
            return findings;
        }
    };

    let name = full_path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    if name.ends_with(".surface.json") {
        check_surface_json(root, rel, text, &value, &mut findings);
    } else if name.ends_with(".cook.json") {
        check_cook_json(full_path.parent().unwrap_or(root), rel, text, &value, &mut findings);
    }
    findings
}

fn check_ron_generic(rel: &Path, text: &str, value: &RonValue, field_hint: &str, out: &mut Vec<Finding>) {
    match value {
        RonValue::Number(num) => {
            if let Some(f) = ron_number_as_f64(num)
                && !f.is_finite()
            {
                out.push(Finding::error(
                    RULE_NON_FINITE,
                    rel,
                    find_key_line(text, field_hint),
                    format!("non-finite numeric value `{f}` at `{field_hint}`"),
                ));
            }
        }
        RonValue::Seq(seq) => {
            for item in seq {
                check_ron_generic(rel, text, item, field_hint, out);
            }
        }
        RonValue::Option(Some(inner)) => check_ron_generic(rel, text, inner, field_hint, out),
        RonValue::Map(map) => {
            for (k, v) in map.iter() {
                let key_name = ron_key_str(k).unwrap_or(field_hint);
                if key_name == "rotation" {
                    check_quaternion(rel, text, v, out);
                } else if key_name == "scale" {
                    check_scale(rel, text, v, out);
                }
                check_ron_generic(rel, text, v, key_name, out);
            }
        }
        _ => {}
    }
}

fn check_quaternion(rel: &Path, text: &str, value: &RonValue, out: &mut Vec<Finding>) {
    let Some(nums) = ron_f64_tuple(value, 4) else { return };
    if nums.iter().any(|v| !v.is_finite()) {
        return; // Already reported by RULE_NON_FINITE.
    }
    let norm = nums.iter().map(|v| v * v).sum::<f64>().sqrt();
    if (norm - 1.0).abs() > 1e-3 {
        out.push(Finding::error(
            RULE_INVALID_QUATERNION,
            rel,
            find_key_line(text, "rotation"),
            format!(
                "unnormalized rotation quaternion ({:.4}, {:.4}, {:.4}, {:.4}) has length {norm:.6} (expected 1.0 ± 1e-3)",
                nums[0], nums[1], nums[2], nums[3]
            ),
        ));
    }
}

fn check_scale(rel: &Path, text: &str, value: &RonValue, out: &mut Vec<Finding>) {
    let values: Vec<f64> = if let Some(s) = ron_as_f64(value) {
        vec![s]
    } else if let Some(v) = ron_f64_tuple(value, 3) {
        v
    } else {
        return;
    };
    for v in values {
        if v.is_finite() && v <= 0.0 {
            out.push(Finding::error(
                RULE_INVALID_SCALE,
                rel,
                find_key_line(text, "scale"),
                format!("scale component must be finite and positive, found {v}"),
            ));
        }
    }
}

fn check_scenario_ron(parent: &Path, rel: &Path, text: &str, value: &RonValue, out: &mut Vec<Finding>) {
    let Some(map) = ron_as_map(value) else { return };
    if let Some(sea_str) = map_get_str(map, "sea") {
        let target = parent.join(sea_str);
        if !target.is_file() {
            out.push(Finding::error(
                RULE_MISSING_FILE,
                rel,
                find_literal_line(text, sea_str),
                format!("scenario references missing sea file `{sea_str}`"),
            ));
        }
    }
    for list_key in ["objects", "characters"] {
        if let Some(RonValue::Seq(items)) = map_get(map, list_key) {
            for item in items {
                let Some(obj) = ron_as_map(item) else { continue };
                if let Some(model_ref) = map_get_str(obj, "model") {
                    let manifest = if model_ref.ends_with(".model.ron") {
                        parent.join(model_ref)
                    } else {
                        parent.join(format!("{model_ref}.model.ron"))
                    };
                    if !manifest.is_file() {
                        let line = find_literal_line(text, model_ref);
                        if model_ref.contains("/out/") || model_ref.starts_with("out/") {
                            out.push(Finding::warning(
                                RULE_MISSING_FILE,
                                rel,
                                line,
                                format!("scenario references uncooked build-output model `{model_ref}.model.ron`"),
                            ));
                        } else {
                            out.push(Finding::error(
                                RULE_MISSING_FILE,
                                rel,
                                line,
                                format!("scenario references missing model manifest `{model_ref}.model.ron`"),
                            ));
                        }
                    }
                }
            }
        }
    }
}

fn check_sea_ron(rel: &Path, text: &str, value: &RonValue, out: &mut Vec<Finding>) {
    let Some(map) = ron_as_map(value) else { return };
    if let Some(RonValue::Seq(waves)) = map_get(map, "waves") {
        let mut sum_ka = 0.0f64;
        let mut sum_kas = 0.0f64;
        for (idx, w) in waves.iter().enumerate() {
            let Some(wm) = ron_as_map(w) else { continue };
            let amp = map_get_f64(wm, "amplitude").unwrap_or(0.0);
            let wl = map_get_f64(wm, "wavelength").unwrap_or(0.0);
            let steep = map_get_f64(wm, "steepness").unwrap_or(0.0);
            if !amp.is_finite() || !wl.is_finite() || !steep.is_finite() {
                continue;
            }
            if wl <= 0.0 || amp < 0.0 || steep < 0.0 {
                out.push(Finding::error(
                    RULE_SEA_FOLDING,
                    rel,
                    find_key_line(text, "wavelength"),
                    format!("wave {idx} has invalid parameters (amplitude={amp}, wavelength={wl}, steepness={steep})"),
                ));
                continue;
            }
            let k = TAU / wl;
            sum_ka += k * amp;
            sum_kas += k * amp * steep;
        }
        if sum_kas >= 1.0 {
            out.push(Finding::error(
                RULE_SEA_FOLDING,
                rel,
                find_key_line(text, "waves"),
                format!("Gerstner sea folds horizontally: sum(k * A * steepness) = {sum_kas:.4} >= 1.0"),
            ));
        }
        if sum_ka >= 1.0 {
            out.push(Finding::error(
                RULE_SEA_FOLDING,
                rel,
                find_key_line(text, "waves"),
                format!(
                    "sea wave slope exceeds breaking/buoyancy limit: sum(k * A) = {sum_ka:.4} >= 1.0 (causes inverted buoyancy/folding)"
                ),
            ));
        }
    }
    if let Some(wind) = map_get(map, "wind").and_then(unwrap_option).and_then(ron_as_map)
        && let Some(sharp) = map_get_f64(wind, "sharpness")
        && sharp.is_finite()
        && !(0.0..=1.0).contains(&sharp)
    {
        out.push(Finding::error(
            RULE_SEA_FOLDING,
            rel,
            find_key_line(text, "sharpness"),
            format!("wind sharpness must be in 0.0..=1.0, found {sharp}"),
        ));
    }
}

fn check_model_ron(root: &Path, parent: &Path, rel: &Path, text: &str, value: &RonValue, out: &mut Vec<Finding>) {
    let Some(map) = ron_as_map(value) else { return };
    let is_standin_dir = rel.starts_with("scenarios");
    let has_colliders = map_get(map, "colliders").and_then(unwrap_option).is_some();

    for key in ["gltf_path", "gltf_path_astc"] {
        if let Some(path_str) = map_get_str(map, key) {
            let target = parent.join(path_str);
            if !target.is_file() {
                let line = find_literal_line(text, path_str);
                if is_standin_dir && has_colliders && key == "gltf_path" {
                    // Collider-only scenario test hulls intentionally omit their .glb.
                    continue;
                }
                out.push(Finding::error(
                    RULE_MISSING_FILE,
                    rel,
                    line,
                    format!("model manifest field `{key}` points to missing file `{path_str}`"),
                ));
            }
        }
    }
    if let Some(ground) = map_get(map, "ground").and_then(unwrap_option).and_then(ron_as_map)
        && let Some(file_str) = map_get_str(ground, "file")
    {
        let target = parent.join(file_str);
        if !target.is_file() && !root.join(file_str).is_file() {
            out.push(Finding::error(
                RULE_MISSING_FILE,
                rel,
                find_literal_line(text, file_str),
                format!("model ground heightmap `{file_str}` does not exist"),
            ));
        }
    }
    if let Some(RonValue::Seq(lods)) = map_get(map, "lods")
        && !lods.is_empty()
    {
        let mut heights = Vec::with_capacity(lods.len());
        for (i, lod) in lods.iter().enumerate() {
            let Some(lm) = ron_as_map(lod) else { continue };
            if let Some(RonValue::Seq(nodes)) = map_get(lm, "nodes")
                && nodes.is_empty()
            {
                out.push(Finding::error(
                    RULE_LOD_THRESHOLD,
                    rel,
                    find_key_line(text, "lods"),
                    format!("LOD {i} has an empty `nodes` list"),
                ));
            }
            if let Some(h) = map_get_f64(lm, "min_screen_height") {
                heights.push(h);
            }
        }
        check_lod_thresholds(rel, find_key_line(text, "min_screen_height"), &heights, out);
    }
}

fn check_sky_ron(parent: &Path, rel: &Path, text: &str, value: &RonValue, out: &mut Vec<Finding>) {
    let Some(map) = ron_as_map(value) else { return };
    if let Some(nits) = map_get_f64(map, "nits")
        && nits.is_finite()
        && nits <= 0.0
    {
        out.push(Finding::error(
            RULE_SKY_INVALID_SUN,
            rel,
            find_key_line(text, "nits"),
            format!("sky `nits` must be > 0, found {nits}"),
        ));
    }
    for key in ["background", "reflections", "diffuse"] {
        if let Some(file_str) = map_get_str(map, key)
            && !parent.join(file_str).is_file()
        {
            out.push(Finding::error(
                RULE_MISSING_FILE,
                rel,
                find_literal_line(text, file_str),
                format!("sky map `{key}` points to missing file `{file_str}`"),
            ));
        }
    }
    if let Some(sun) = map_get(map, "sun").and_then(unwrap_option).and_then(ron_as_map) {
        if let Some(lux) = map_get_f64(sun, "lux")
            && lux.is_finite()
            && lux <= 0.0
        {
            out.push(Finding::error(
                RULE_SKY_INVALID_SUN,
                rel,
                find_key_line(text, "lux"),
                format!("sky `sun.lux` must be > 0, found {lux}"),
            ));
        }
        if let Some(elev) = map_get_f64(sun, "elevation")
            && elev.is_finite()
            && !(-90.0..=90.0).contains(&elev)
        {
            out.push(Finding::error(
                RULE_SKY_INVALID_SUN,
                rel,
                find_key_line(text, "elevation"),
                format!("sky `sun.elevation` must be in -90..=90 degrees, found {elev}"),
            ));
        }
        if let Some(color_val) = map_get(sun, "color")
            && let Some(rgb) = ron_f64_tuple(color_val, 3)
            && rgb.iter().all(|c| c.is_finite())
        {
            let min_c = rgb.iter().copied().fold(f64::INFINITY, f64::min);
            let max_c = rgb.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            if min_c < 0.0 || max_c <= 0.0 {
                out.push(Finding::error(
                    RULE_SKY_INVALID_SUN,
                    rel,
                    find_key_line(text, "color"),
                    format!(
                        "sky `sun.color` ({}, {}, {}) must be non-negative with max > 0 (avoids 0/0 NaN directional light)",
                        rgb[0], rgb[1], rgb[2]
                    ),
                ));
            }
        }
    }
}

fn check_look_ron(parent: &Path, rel: &Path, text: &str, value: &RonValue, out: &mut Vec<Finding>) {
    let Some(map) = ron_as_map(value) else { return };
    if let Some(RonValue::Seq(skies)) = map_get(map, "skies") {
        for entry in skies {
            let Some(sm) = ron_as_map(entry) else { continue };
            if let Some(sky_path) = map_get_str(sm, "sky")
                && !parent.join(sky_path).is_file()
            {
                out.push(Finding::error(
                    RULE_MISSING_FILE,
                    rel,
                    find_literal_line(text, sky_path),
                    format!("look references missing sky file `{sky_path}`"),
                ));
            }
        }
    }
}

fn check_surface_json(root: &Path, rel: &Path, text: &str, value: &JsonValue, out: &mut Vec<Finding>) {
    let Some(obj) = value.as_object() else { return };
    if let Some(scan) = obj.get("scan").and_then(JsonValue::as_str) {
        let scans_dir = root.join("assets/surfaces/scans");
        for suffix in ["diff", "nor", "arm"] {
            let expected = scans_dir.join(format!("{scan}_{suffix}.webp"));
            if !expected.is_file() {
                out.push(Finding::error(
                    RULE_MISSING_FILE,
                    rel,
                    find_literal_line(text, scan),
                    format!("surface scan `{scan}` is missing texture `assets/surfaces/scans/{scan}_{suffix}.webp`"),
                ));
            }
        }
    }
    if let Some(size) = obj.get("size").and_then(JsonValue::as_f64)
        && size <= 0.0
    {
        out.push(Finding::error(
            RULE_SURFACE_INVALID,
            rel,
            find_key_line(text, "size"),
            format!("surface `size` must be > 0, found {size}"),
        ));
    }
    if let Some(tex) = obj.get("textureSize").and_then(JsonValue::as_u64)
        && (tex == 0 || !tex.is_power_of_two())
    {
        out.push(Finding::error(
            RULE_SURFACE_INVALID,
            rel,
            find_key_line(text, "textureSize"),
            format!("surface `textureSize` must be a non-zero power of two, found {tex}"),
        ));
    }
    if let Some(rough) = obj.get("roughness").and_then(JsonValue::as_array)
        && rough.len() == 2
        && let (Some(lo), Some(hi)) = (rough[0].as_f64(), rough[1].as_f64())
        && (lo < 0.0 || hi > 1.0 || lo > hi)
    {
        out.push(Finding::error(
            RULE_SURFACE_INVALID,
            rel,
            find_key_line(text, "roughness"),
            format!("surface `roughness` [{lo}, {hi}] must satisfy 0.0 <= lo <= hi <= 1.0"),
        ));
    }
    if let Some(metal) = obj.get("metal").and_then(JsonValue::as_f64)
        && !(0.0..=1.0).contains(&metal)
    {
        out.push(Finding::error(
            RULE_SURFACE_INVALID,
            rel,
            find_key_line(text, "metal"),
            format!("surface `metal` must be in 0.0..=1.0, found {metal}"),
        ));
    }
}

fn check_cook_json(parent: &Path, rel: &Path, text: &str, value: &JsonValue, out: &mut Vec<Finding>) {
    let Some(obj) = value.as_object() else { return };
    if let Some(source) = obj.get("source").and_then(JsonValue::as_str)
        && !parent.join(source).is_file()
    {
        out.push(Finding::error(
            RULE_MISSING_FILE,
            rel,
            find_literal_line(text, source),
            format!("cook recipe references missing source `{source}`"),
        ));
    }
    if let Some(arr) = obj.get("lodScreenHeights").and_then(JsonValue::as_array) {
        let heights: Vec<f64> = arr.iter().filter_map(JsonValue::as_f64).collect();
        check_lod_thresholds(rel, find_key_line(text, "lodScreenHeights"), &heights, out);
    }
}

/// Validates LOD `min_screen_height` / `lodScreenHeights` arrays.
pub fn check_lod_thresholds(rel: &Path, line: usize, heights: &[f64], out: &mut Vec<Finding>) {
    if heights.is_empty() {
        return;
    }
    for (i, &h) in heights.iter().enumerate() {
        if !h.is_finite() || h < 0.0 {
            out.push(Finding::error(
                RULE_LOD_THRESHOLD,
                rel,
                line,
                format!("LOD {i} threshold `{h}` must be finite and >= 0.0"),
            ));
            continue;
        }
        if h > MAX_LOD_THRESHOLD_60_FOV {
            out.push(Finding::warning(
                RULE_LOD_THRESHOLD,
                rel,
                line,
                format!(
                    "LOD {i} screen-height threshold {h} exceeds 1 / tan(60° / 2) ≈ {MAX_LOD_THRESHOLD_60_FOV:.3} (unreachable outside bounding sphere at 60° FOV)"
                ),
            ));
        }
    }
    for pair in heights.windows(2) {
        if pair[0].is_finite() && pair[1].is_finite() && pair[0] <= pair[1] {
            out.push(Finding::error(
                RULE_LOD_THRESHOLD,
                rel,
                line,
                format!("LOD thresholds must be strictly descending, found {} followed by {}", pair[0], pair[1]),
            ));
        }
    }
    if let Some(&last) = heights.last()
        && last.is_finite()
        && last > 0.0
    {
        out.push(Finding::warning(
            RULE_LOD_THRESHOLD,
            rel,
            line,
            format!("coarsest LOD threshold is {last} > 0.0 (model will disappear at distance)"),
        ));
    }
}

/// Checks every committed binary/media asset under `assets/` against `assets/CREDITS.md`.
pub fn lint_credits_coverage(root: &Path, credits_path: &Path) -> Vec<Finding> {
    let mut findings = Vec::new();
    let Ok(text) = std::fs::read_to_string(credits_path) else { return findings };
    let patterns = parse_credits_patterns(&text);
    let assets_dir = root.join("assets");
    let mut all_assets = Vec::new();
    collect_files(&assets_dir, &mut all_assets);
    let credits_rel = display_rel(root, credits_path);

    for asset in all_assets {
        let ext = asset.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase);
        if !ext.as_deref().is_some_and(|e| CREDITED_ASSET_EXTS.contains(&e)) {
            continue;
        }
        let Ok(rel_under_assets) = asset.strip_prefix(&assets_dir) else { continue };
        let rel_str = rel_under_assets.to_string_lossy().replace('\\', "/");
        if !patterns.iter().any(|p| credits_pattern_matches(p, &rel_str)) {
            findings.push(Finding::warning(
                RULE_UNCREDITED,
                &credits_rel,
                1,
                format!("asset `assets/{rel_str}` has no matching row in `assets/CREDITS.md`"),
            ));
        }
    }
    findings
}

/// Extracts backtick-quoted path patterns from column 1 of markdown tables in `CREDITS.md`.
pub fn parse_credits_patterns(markdown: &str) -> Vec<String> {
    let mut patterns = Vec::new();
    for line in markdown.lines() {
        let trimmed = line.trim();
        if !trimmed.starts_with('|') {
            continue;
        }
        let Some(first_col) = trimmed.split('|').nth(1) else { continue };
        let first_col = first_col.trim();
        if first_col.is_empty() || first_col.eq_ignore_ascii_case("File") || first_col.chars().all(|c| c == '-') {
            continue;
        }
        let mut rest = first_col;
        while let Some(start) = rest.find('`') {
            rest = &rest[start + 1..];
            let Some(end) = rest.find('`') else { break };
            let pat = rest[..end].trim().trim_start_matches("assets/");
            if !pat.is_empty() {
                patterns.push(pat.to_string());
            }
            rest = &rest[end + 1..];
        }
    }
    patterns
}

/// Matches a `CREDITS.md` pattern (supporting `*` wildcards and `01..10` numeric ranges)
/// against a `/`-separated path relative to `assets/`.
pub fn credits_pattern_matches(pattern: &str, path: &str) -> bool {
    if let Some(expanded) = expand_numeric_range(pattern) {
        return expanded.iter().any(|p| glob_matches(p, path));
    }
    glob_matches(pattern, path)
}

fn expand_numeric_range(pattern: &str) -> Option<Vec<String>> {
    let dots = pattern.find("..")?;
    let bytes = pattern.as_bytes();
    let mut start = dots;
    while start > 0 && bytes[start - 1].is_ascii_digit() {
        start -= 1;
    }
    let mut end = dots + 2;
    while end < bytes.len() && bytes[end].is_ascii_digit() {
        end += 1;
    }
    if start == dots || end == dots + 2 {
        return None;
    }
    let lo_str = &pattern[start..dots];
    let hi_str = &pattern[dots + 2..end];
    let lo: usize = lo_str.parse().ok()?;
    let hi: usize = hi_str.parse().ok()?;
    if lo > hi || hi - lo > 1000 {
        return None;
    }
    let width = lo_str.len();
    let prefix = &pattern[..start];
    let suffix = &pattern[end..];
    Some((lo..=hi).map(|n| format!("{prefix}{n:0width$}{suffix}")).collect())
}

fn glob_matches(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let (mut star_p, mut star_t) = (None, 0usize);

    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star_p = Some(pi);
            star_t = ti;
            pi += 1;
        } else if let Some(sp) = star_p {
            pi = sp + 1;
            star_t += 1;
            ti = star_t;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

fn ron_number_as_f64(num: &RonNumber) -> Option<f64> {
    match num {
        RonNumber::I8(v) => Some(f64::from(*v)),
        RonNumber::I16(v) => Some(f64::from(*v)),
        RonNumber::I32(v) => Some(f64::from(*v)),
        RonNumber::I64(v) => Some(*v as f64),
        RonNumber::U8(v) => Some(f64::from(*v)),
        RonNumber::U16(v) => Some(f64::from(*v)),
        RonNumber::U32(v) => Some(f64::from(*v)),
        RonNumber::U64(v) => Some(*v as f64),
        RonNumber::F32(v) => Some(f64::from(v.get())),
        RonNumber::F64(v) => Some(v.get()),
        _ => None,
    }
}

fn ron_as_f64(value: &RonValue) -> Option<f64> {
    match value {
        RonValue::Number(n) => ron_number_as_f64(n),
        RonValue::Option(Some(inner)) => ron_as_f64(inner),
        _ => None,
    }
}

fn ron_f64_tuple(value: &RonValue, len: usize) -> Option<Vec<f64>> {
    let RonValue::Seq(seq) = unwrap_option(value)? else { return None };
    if seq.len() != len {
        return None;
    }
    seq.iter().map(ron_as_f64).collect()
}

fn ron_key_str(value: &RonValue) -> Option<&str> {
    match value {
        RonValue::String(s) => Some(s.as_str()),
        _ => None,
    }
}

fn unwrap_option(value: &RonValue) -> Option<&RonValue> {
    match value {
        RonValue::Option(Some(inner)) => Some(inner),
        RonValue::Option(None) => None,
        other => Some(other),
    }
}

fn ron_as_map(value: &RonValue) -> Option<&RonMap> {
    match unwrap_option(value)? {
        RonValue::Map(m) => Some(m),
        _ => None,
    }
}

fn map_get<'a>(map: &'a RonMap, key: &str) -> Option<&'a RonValue> {
    map.get(&RonValue::String(key.to_string()))
}

fn map_get_f64(map: &RonMap, key: &str) -> Option<f64> {
    map_get(map, key).and_then(ron_as_f64)
}

fn map_get_str<'a>(map: &'a RonMap, key: &str) -> Option<&'a str> {
    match map_get(map, key).and_then(unwrap_option)? {
        RonValue::String(s) => Some(s.as_str()),
        _ => None,
    }
}

fn find_key_line(text: &str, key: &str) -> usize {
    let ron_needle = format!("{key}:");
    let json_needle = format!("\"{key}\"");
    for (idx, line) in text.lines().enumerate() {
        if line.contains(&ron_needle) || line.contains(&json_needle) {
            return idx + 1;
        }
    }
    1
}

fn find_literal_line(text: &str, literal: &str) -> usize {
    for (idx, line) in text.lines().enumerate() {
        if line.contains(literal) {
            return idx + 1;
        }
    }
    1
}
