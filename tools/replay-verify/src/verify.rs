//! Strict deterministic verification for `.scenario.ron`, `.sea.ron`, `.sky.ron`,
//! command/event timelines, and save-state manifests.

use crate::{Diagnostic, FileKind, Severity, canonical_ron_sha256};
use ron::value::{Map as RonMap, Number as RonNumber, Value as RonValue};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::TAU;
use std::path::{Path, PathBuf};

pub const CODE_PARSE_ERROR: &str = "RV001";
pub const CODE_NON_FINITE: &str = "RV002";
pub const CODE_INVALID_QUATERNION: &str = "RV003";
pub const CODE_INVALID_PHYSICS_RANGE: &str = "RV004";
pub const CODE_UNSORTED_EVENTS: &str = "RV005";
pub const CODE_DUPLICATE_OR_UNKNOWN_REF: &str = "RV006";
pub const CODE_COINCIDENT_LAUNCH: &str = "RV007";
pub const CODE_INVALID_WAVE: &str = "RV008";
pub const CODE_INVALID_SKY: &str = "RV009";
pub const CODE_UNKNOWN_FIELD: &str = "RV010";
pub const CODE_ROUNDTRIP_MISMATCH: &str = "RV011";

/// Result of verifying one file.
#[derive(Clone, Debug, Serialize)]
pub struct FileVerifyResult {
    pub file: PathBuf,
    pub kind: FileKind,
    pub sha256: Option<String>,
    pub diagnostics: Vec<Diagnostic>,
}

impl FileVerifyResult {
    pub fn ok(&self) -> bool {
        !self.diagnostics.iter().any(|d| d.severity == Severity::Error)
    }
}

/// Aggregated report across all verified files.
#[derive(Clone, Debug, Default, Serialize)]
pub struct VerifyReport {
    pub files: Vec<FileVerifyResult>,
}

impl VerifyReport {
    pub fn error_count(&self) -> usize {
        self.files
            .iter()
            .flat_map(|f| &f.diagnostics)
            .filter(|d| d.severity == Severity::Error)
            .count()
    }

    pub fn warning_count(&self) -> usize {
        self.files
            .iter()
            .flat_map(|f| &f.diagnostics)
            .filter(|d| d.severity == Severity::Warning)
            .count()
    }
}

/// Verifies a file on disk.
pub fn verify_file(path: &Path) -> FileVerifyResult {
    let kind = FileKind::from_path(path);
    match std::fs::read_to_string(path) {
        Ok(text) => verify_source(path, kind, &text),
        Err(err) => FileVerifyResult {
            file: path.to_path_buf(),
            kind,
            sha256: None,
            diagnostics: vec![Diagnostic::error(
                CODE_PARSE_ERROR,
                path,
                "$",
                format!("failed to read file: {err}"),
            )],
        },
    }
}

/// Verifies RON text in memory with full structural round-trip and canonical SHA-256 hashing.
pub fn verify_source(file: &Path, kind: FileKind, text: &str) -> FileVerifyResult {
    let mut diagnostics = Vec::new();
    let value: RonValue = match ron::from_str(text) {
        Ok(v) => v,
        Err(err) => {
            diagnostics.push(Diagnostic::error(
                CODE_PARSE_ERROR,
                file,
                format!("line {}", err.span.start.line.max(1)),
                format!("RON parse error: {}", err.code),
            ));
            return FileVerifyResult { file: file.to_path_buf(), kind, sha256: None, diagnostics };
        }
    };

    // Universal checks: non-finite numbers, quaternions, drag/friction/restitution/scale.
    check_generic(file, &value, "$", &mut diagnostics);

    // Kind-specific structural and physical invariants.
    match kind {
        FileKind::Scenario => check_scenario(file, &value, &mut diagnostics),
        FileKind::Sea => check_sea(file, &value, &mut diagnostics),
        FileKind::Sky => check_sky(file, &value, &mut diagnostics),
        FileKind::Recording => check_recording(file, &value, &mut diagnostics),
        FileKind::Save => check_save(file, &value, &mut diagnostics),
        FileKind::GenericRon => {}
    }

    // Strict structural round-trip & canonical SHA-256 hash.
    let sha256 = if diagnostics.iter().any(|d| d.code == CODE_NON_FINITE) {
        None
    } else {
        let hash1 = canonical_ron_sha256(&value);
        match ron::ser::to_string(&value) {
            Ok(serialized) => match ron::from_str::<RonValue>(&serialized) {
                Ok(reparsed) => {
                    let hash2 = canonical_ron_sha256(&reparsed);
                    if hash1 != hash2 {
                        diagnostics.push(Diagnostic::error(
                            CODE_ROUNDTRIP_MISMATCH,
                            file,
                            "$",
                            format!("RON round-trip hash mismatch: {hash1} != {hash2}"),
                        ));
                    }
                }
                Err(err) => diagnostics.push(Diagnostic::error(
                    CODE_ROUNDTRIP_MISMATCH,
                    file,
                    "$",
                    format!("RON round-trip re-parse failed: {}", err.code),
                )),
            },
            Err(err) => diagnostics.push(Diagnostic::error(
                CODE_ROUNDTRIP_MISMATCH,
                file,
                "$",
                format!("RON round-trip serialize failed: {err}"),
            )),
        }
        Some(hash1)
    };

    FileVerifyResult { file: file.to_path_buf(), kind, sha256, diagnostics }
}

fn check_generic(file: &Path, value: &RonValue, path: &str, out: &mut Vec<Diagnostic>) {
    match value {
        RonValue::Number(n) => {
            if let Some(f) = ron_number_f64(n)
                && !f.is_finite()
            {
                out.push(Diagnostic::error(
                    CODE_NON_FINITE,
                    file,
                    path,
                    format!("non-finite numeric value `{f}`"),
                ));
            }
        }
        RonValue::Seq(seq) => {
            for (i, item) in seq.iter().enumerate() {
                check_generic(file, item, &format!("{path}[{i}]"), out);
            }
        }
        RonValue::Option(Some(inner)) => check_generic(file, inner, path, out),
        RonValue::Map(map) => {
            for (k, v) in map.iter() {
                let key = ron_key_str(k).unwrap_or("?");
                let child = format!("{path}.{key}");
                match key {
                    "rotation" => check_quaternion(file, v, &child, out),
                    "friction" => check_min_f64(file, v, &child, 0.0, "friction", out),
                    "restitution" => check_range_f64(file, v, &child, 0.0, 1.0, "restitution", out),
                    "drag" | "drag_vertical" | "drag_horizontal" => check_min_f64(file, v, &child, 0.0, key, out),
                    "scale" => check_positive_scalar_or_vec3(file, v, &child, "scale", out),
                    "half" => check_positive_scalar_or_vec3(file, v, &child, "half", out),
                    _ => {}
                }
                check_generic(file, v, &child, out);
            }
        }
        _ => {}
    }
}

fn check_quaternion(file: &Path, value: &RonValue, path: &str, out: &mut Vec<Diagnostic>) {
    let Some(q) = ron_f64_tuple(value, 4) else { return };
    if q.iter().any(|v| !v.is_finite()) {
        return;
    }
    let norm = q.iter().map(|v| v * v).sum::<f64>().sqrt();
    if (norm - 1.0).abs() > 1e-3 {
        out.push(Diagnostic::error(
            CODE_INVALID_QUATERNION,
            file,
            path,
            format!("quaternion ({:.4}, {:.4}, {:.4}, {:.4}) has norm {norm:.6}, expected 1.0 ± 1e-3", q[0], q[1], q[2], q[3]),
        ));
    }
}

fn check_min_f64(file: &Path, value: &RonValue, path: &str, min: f64, label: &str, out: &mut Vec<Diagnostic>) {
    if let Some(v) = ron_as_f64(value)
        && v.is_finite()
        && v < min
    {
        out.push(Diagnostic::error(
            CODE_INVALID_PHYSICS_RANGE,
            file,
            path,
            format!("{label} must be >= {min}, found {v}"),
        ));
    }
}

fn check_range_f64(
    file: &Path,
    value: &RonValue,
    path: &str,
    min: f64,
    max: f64,
    label: &str,
    out: &mut Vec<Diagnostic>,
) {
    if let Some(v) = ron_as_f64(value)
        && v.is_finite()
        && !(min..=max).contains(&v)
    {
        out.push(Diagnostic::error(
            CODE_INVALID_PHYSICS_RANGE,
            file,
            path,
            format!("{label} must be in {min}..={max}, found {v}"),
        ));
    }
}

fn check_positive_scalar_or_vec3(file: &Path, value: &RonValue, path: &str, label: &str, out: &mut Vec<Diagnostic>) {
    let nums = if let Some(s) = ron_as_f64(value) {
        vec![s]
    } else if let Some(t) = ron_f64_tuple(value, 3) {
        t
    } else {
        return;
    };
    for v in nums {
        if v.is_finite() && v <= 0.0 {
            out.push(Diagnostic::error(
                CODE_INVALID_PHYSICS_RANGE,
                file,
                path,
                format!("{label} must be strictly positive, found {v}"),
            ));
        }
    }
}

fn check_allowed_top_keys(file: &Path, map: &RonMap, allowed: &[&str], out: &mut Vec<Diagnostic>) {
    for (k, _) in map.iter() {
        if let Some(key) = ron_key_str(k)
            && !allowed.contains(&key)
        {
            out.push(Diagnostic::error(
                CODE_UNKNOWN_FIELD,
                file,
                format!("$.{key}"),
                format!("unknown top-level field `{key}`"),
            ));
        }
    }
}

fn check_scenario(file: &Path, value: &RonValue, out: &mut Vec<Diagnostic>) {
    let Some(map) = ron_as_map(value) else {
        out.push(Diagnostic::error(CODE_PARSE_ERROR, file, "$", "scenario root must be a struct/map"));
        return;
    };
    const ALLOWED: &[&str] = &[
        "seed",
        "duration",
        "sea",
        "objects",
        "characters",
        "events",
        "cameras",
        "shots",
        "light",
        "look",
        "weather",
        "sound",
        "wind",
    ];
    check_allowed_top_keys(file, map, ALLOWED, out);

    let duration = map_get_f64(map, "duration");
    if let Some(d) = duration
        && d.is_finite()
        && d <= 0.0
    {
        out.push(Diagnostic::error(
            CODE_INVALID_PHYSICS_RANGE,
            file,
            "$.duration",
            format!("scenario duration must be > 0, found {d}"),
        ));
    }

    // Peek typed `BodyKind` directly from RON so unit variants (`Static` vs `Dynamic`) are preserved.
    let static_objects = extract_static_object_names(text);

    // Collect objects (check duplicate names, mass ranges, float columns, positions).
    let mut object_positions: BTreeMap<String, [f64; 3]> = BTreeMap::new();
    if let Some(RonValue::Seq(objs)) = map_get(map, "objects") {
        for (i, item) in objs.iter().enumerate() {
            let p = format!("$.objects[{i}]");
            let Some(om) = ron_as_map(item) else { continue };
            let name = map_get_str(om, "name").unwrap_or("").to_string();
            if name.is_empty() {
                out.push(Diagnostic::error(CODE_DUPLICATE_OR_UNKNOWN_REF, file, &p, "object has empty name"));
            } else if object_positions.contains_key(&name) {
                out.push(Diagnostic::error(
                    CODE_DUPLICATE_OR_UNKNOWN_REF,
                    file,
                    format!("{p}.name"),
                    format!("duplicate object name `{name}`"),
                ));
            }
            if let Some(body) = map_get(om, "body").and_then(ron_as_map) {
                let is_static = static_objects.contains(&name);
                if let Some(mass) = map_get_f64(body, "mass")
                    && mass.is_finite()
                {
                    if mass < 0.0 || (!is_static && mass <= 0.0) {
                        out.push(Diagnostic::error(
                            CODE_INVALID_PHYSICS_RANGE,
                            file,
                            format!("{p}.body.mass"),
                            format!("body `{name}` has invalid mass {mass} (must be > 0 for non-static bodies)"),
                        ));
                    }
                }
                if let Some(pose) = map_get(body, "pose").and_then(ron_as_map)
                    && let Some(pos) = map_get(pose, "position").and_then(|v| ron_f64_tuple(v, 3))
                    && !name.is_empty()
                {
                    object_positions.insert(name.clone(), [pos[0], pos[1], pos[2]]);
                }
            } else if !name.is_empty() {
                object_positions.insert(name.clone(), [0.0, 0.0, 0.0]);
            }
            if let Some(fl) = map_get(om, "float").and_then(unwrap_option).and_then(ron_as_map)
                && let Some(RonValue::Seq(cols)) = map_get(fl, "columns")
            {
                for (ci, col) in cols.iter().enumerate() {
                    let Some(cm) = ron_as_map(col) else { continue };
                    for field in ["height", "area"] {
                        if let Some(val) = map_get_f64(cm, field)
                            && val.is_finite()
                            && val <= 0.0
                        {
                            out.push(Diagnostic::error(
                                CODE_INVALID_PHYSICS_RANGE,
                                file,
                                format!("{p}.float.columns[{ci}].{field}"),
                                format!("float column `{field}` must be > 0, found {val}"),
                            ));
                        }
                    }
                }
            }
        }
    }

    // Collect characters (check duplicate names and capsule dimensions).
    let mut character_names: BTreeSet<String> = BTreeSet::new();
    if let Some(RonValue::Seq(chars)) = map_get(map, "characters") {
        for (i, item) in chars.iter().enumerate() {
            let p = format!("$.characters[{i}]");
            let Some(cm) = ron_as_map(item) else { continue };
            let name = map_get_str(cm, "name").unwrap_or("").to_string();
            if name.is_empty() || !character_names.insert(name.clone()) || object_positions.contains_key(&name) {
                out.push(Diagnostic::error(
                    CODE_DUPLICATE_OR_UNKNOWN_REF,
                    file,
                    format!("{p}.name"),
                    format!("duplicate or empty character name `{name}`"),
                ));
            }
            if let Some(val) = map_get(cm, "value").and_then(ron_as_map) {
                let h = map_get_f64(val, "height");
                let r = map_get_f64(val, "radius");
                let m = map_get_f64(val, "mass");
                if let Some(mass) = m
                    && mass.is_finite()
                    && mass <= 0.0
                {
                    out.push(Diagnostic::error(
                        CODE_INVALID_PHYSICS_RANGE,
                        file,
                        format!("{p}.value.mass"),
                        format!("character `{name}` mass must be > 0, found {mass}"),
                    ));
                }
                if let (Some(height), Some(radius)) = (h, r)
                    && height.is_finite()
                    && radius.is_finite()
                    && (radius <= 0.0 || height < 2.0 * radius)
                {
                    out.push(Diagnostic::error(
                        CODE_INVALID_PHYSICS_RANGE,
                        file,
                        format!("{p}.value"),
                        format!("character `{name}` capsule invalid: height={height}, radius={radius}"),
                    ));
                }
            }
        }
    }

    // Validate event timeline: monotonic timestamps, bounds, refs, non-coincident launches.
    if let Some(RonValue::Seq(events)) = map_get(map, "events") {
        let mut prev_at: Option<f64> = None;
        for (i, ev) in events.iter().enumerate() {
            let p = format!("$.events[{i}]");
            let Some(em) = ron_event_fields(ev) else { continue };
            if let Some(at) = map_get_f64(em, "at")
                && at.is_finite()
            {
                if at < 0.0 || duration.is_some_and(|d| d.is_finite() && at > d) {
                    out.push(Diagnostic::error(
                        CODE_INVALID_PHYSICS_RANGE,
                        file,
                        format!("{p}.at"),
                        format!("event timestamp `at: {at}` is outside 0..=duration"),
                    ));
                }
                if let Some(prev) = prev_at
                    && at < prev
                {
                    out.push(Diagnostic::error(
                        CODE_UNSORTED_EVENTS,
                        file,
                        format!("{p}.at"),
                        format!("event timeline is not monotonically sorted: `at: {at}` follows `at: {prev}`"),
                    ));
                }
                prev_at = Some(at);
            }
            // Walk event character reference
            if let Some(ch) = map_get_str(em, "character")
                && !character_names.contains(ch)
            {
                out.push(Diagnostic::error(
                    CODE_DUPLICATE_OR_UNKNOWN_REF,
                    file,
                    format!("{p}.character"),
                    format!("event references unknown character `{ch}`"),
                ));
            }
            // Fire / Launch / FireAt / LaunchAt physics & target checks
            for field in ["speed", "radius", "mass"] {
                if let Some(v) = map_get_f64(em, field)
                    && v.is_finite()
                    && v <= 0.0
                {
                    out.push(Diagnostic::error(
                        CODE_INVALID_PHYSICS_RANGE,
                        file,
                        format!("{p}.{field}"),
                        format!("event `{field}` must be > 0, found {v}"),
                    ));
                }
            }
            if let Some(from) = map_get_str(em, "from")
                && !object_positions.contains_key(from)
            {
                out.push(Diagnostic::error(
                    CODE_DUPLICATE_OR_UNKNOWN_REF,
                    file,
                    format!("{p}.from"),
                    format!("launch event references unknown source object `{from}`"),
                ));
            }
            if let Some(target) = map_get_str(em, "target") {
                if !object_positions.contains_key(target) {
                    out.push(Diagnostic::error(
                        CODE_DUPLICATE_OR_UNKNOWN_REF,
                        file,
                        format!("{p}.target"),
                        format!("launch event references unknown target object `{target}`"),
                    ));
                } else if let Some(from) = map_get_str(em, "from")
                    && let (Some(fpos), Some(tpos)) = (object_positions.get(from), object_positions.get(target))
                {
                    let off = map_get(em, "offset").and_then(|v| ron_f64_tuple(v, 3)).unwrap_or_else(|| vec![0.0; 3]);
                    let pt = map_get(em, "point").and_then(|v| ron_f64_tuple(v, 3)).unwrap_or_else(|| vec![0.0; 3]);
                    let dx = (fpos[0] + off[0]) - (tpos[0] + pt[0]);
                    let dy = (fpos[1] + off[1]) - (tpos[1] + pt[1]);
                    let dz = (fpos[2] + off[2]) - (tpos[2] + pt[2]);
                    let dist = (dx * dx + dy * dy + dz * dz).sqrt();
                    if dist.is_finite() && dist < 1e-3 {
                        out.push(Diagnostic::error(
                            CODE_COINCIDENT_LAUNCH,
                            file,
                            &p,
                            format!("LaunchAt/FireAt source `{from}` and target `{target}` coincide (distance {dist:.6} m)"),
                        ));
                    }
                }
            }
            if let Some(dir) = map_get(em, "direction").and_then(|v| ron_f64_tuple(v, 3))
                && dir.iter().all(|v| v.is_finite())
            {
                let len = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
                if len < 1e-6 {
                    out.push(Diagnostic::error(
                        CODE_COINCIDENT_LAUNCH,
                        file,
                        format!("{p}.direction"),
                        "launch direction vector is zero",
                    ));
                }
            }
        }
    }

    // Check cameras for duplicate names & valid FOV.
    if let Some(RonValue::Seq(cams)) = map_get(map, "cameras") {
        let mut cam_names = BTreeSet::new();
        for (i, cam) in cams.iter().enumerate() {
            let p = format!("$.cameras[{i}]");
            let Some(cm) = ron_as_map(cam) else { continue };
            if let Some(name) = map_get_str(cm, "name")
                && !cam_names.insert(name.to_string())
            {
                out.push(Diagnostic::error(
                    CODE_DUPLICATE_OR_UNKNOWN_REF,
                    file,
                    format!("{p}.name"),
                    format!("duplicate camera name `{name}`"),
                ));
            }
            if let Some(fov) = map_get_f64(cm, "fov_deg")
                && fov.is_finite()
                && !(1.0..180.0).contains(&fov)
            {
                out.push(Diagnostic::error(
                    CODE_INVALID_PHYSICS_RANGE,
                    file,
                    format!("{p}.fov_deg"),
                    format!("camera `fov_deg` must be in 1..180, found {fov}"),
                ));
            }
        }
    }
}

fn check_sea(file: &Path, value: &RonValue, out: &mut Vec<Diagnostic>) {
    let Some(map) = ron_as_map(value) else {
        out.push(Diagnostic::error(CODE_PARSE_ERROR, file, "$", "sea state root must be a struct/map"));
        return;
    };
    check_allowed_top_keys(file, map, &["waves", "wind"], out);

    if let Some(RonValue::Seq(waves)) = map_get(map, "waves") {
        let mut sum_ka = 0.0f64;
        let mut sum_kas = 0.0f64;
        for (i, w) in waves.iter().enumerate() {
            let p = format!("$.waves[{i}]");
            let Some(wm) = ron_as_map(w) else { continue };
            let amp = map_get_f64(wm, "amplitude").unwrap_or(0.0);
            let wl = map_get_f64(wm, "wavelength").unwrap_or(0.0);
            let steep = map_get_f64(wm, "steepness").unwrap_or(0.0);
            if !amp.is_finite() || !wl.is_finite() || !steep.is_finite() {
                continue;
            }
            if wl <= 0.05 {
                out.push(Diagnostic::error(
                    CODE_INVALID_WAVE,
                    file,
                    format!("{p}.wavelength"),
                    format!("wave wavelength must be > 0.05 m (avoids zero-normal collapse), found {wl}"),
                ));
                continue;
            }
            if amp < 0.0 || steep < 0.0 {
                out.push(Diagnostic::error(
                    CODE_INVALID_WAVE,
                    file,
                    &p,
                    format!("wave amplitude ({amp}) and steepness ({steep}) must be >= 0"),
                ));
                continue;
            }
            let k = TAU / wl;
            sum_ka += k * amp;
            sum_kas += k * amp * steep;
        }
        if sum_kas >= 1.0 {
            out.push(Diagnostic::error(
                CODE_INVALID_WAVE,
                file,
                "$.waves",
                format!("sea folds horizontally: sum(k * A * steepness) = {sum_kas:.4} >= 1.0"),
            ));
        }
        if sum_ka >= 1.0 {
            out.push(Diagnostic::error(
                CODE_INVALID_WAVE,
                file,
                "$.waves",
                format!("sea slope exceeds breaking limit: sum(k * A) = {sum_ka:.4} >= 1.0"),
            ));
        }
    }

    if let Some(wind) = map_get(map, "wind").and_then(unwrap_option).and_then(ron_as_map) {
        if let Some(speed) = map_get_f64(wind, "wind_speed_10m")
            && speed.is_finite()
            && !(1.0..=40.0).contains(&speed)
        {
            out.push(Diagnostic::error(
                CODE_INVALID_WAVE,
                file,
                "$.wind.wind_speed_10m",
                format!("wind_speed_10m must be in 1..=40 m/s, found {speed}"),
            ));
        }
        if let Some(fetch) = map_get_f64(wind, "fetch")
            && fetch.is_finite()
            && fetch <= 0.0
        {
            out.push(Diagnostic::error(
                CODE_INVALID_WAVE,
                file,
                "$.wind.fetch",
                format!("wind fetch must be > 0, found {fetch}"),
            ));
        }
        if let Some(sharp) = map_get_f64(wind, "sharpness")
            && sharp.is_finite()
            && !(0.0..=1.0).contains(&sharp)
        {
            out.push(Diagnostic::error(
                CODE_INVALID_WAVE,
                file,
                "$.wind.sharpness",
                format!("wind sharpness must be in 0..=1, found {sharp}"),
            ));
        }
    }
}

fn check_sky(file: &Path, value: &RonValue, out: &mut Vec<Diagnostic>) {
    let Some(map) = ron_as_map(value) else {
        out.push(Diagnostic::error(CODE_PARSE_ERROR, file, "$", "sky root must be a struct/map"));
        return;
    };
    check_allowed_top_keys(
        file,
        map,
        &["background", "reflections", "diffuse", "nits", "horizon", "horizon_at_sun", "sun"],
        out,
    );
    if let Some(nits) = map_get_f64(map, "nits")
        && nits.is_finite()
        && nits <= 0.0
    {
        out.push(Diagnostic::error(CODE_INVALID_SKY, file, "$.nits", format!("sky nits must be > 0, found {nits}")));
    }
    for key in ["horizon", "horizon_at_sun"] {
        if let Some(rgb) = map_get(map, key).and_then(|v| ron_f64_tuple(v, 3))
            && rgb.iter().all(|c| c.is_finite())
            && rgb.iter().any(|&c| c <= 0.0)
        {
            out.push(Diagnostic::error(
                CODE_INVALID_SKY,
                file,
                format!("$.{key}"),
                format!("sky `{key}` channels must be > 0, found {rgb:?}"),
            ));
        }
    }
    if let Some(sun) = map_get(map, "sun").and_then(unwrap_option).and_then(ron_as_map) {
        if let Some(lux) = map_get_f64(sun, "lux")
            && lux.is_finite()
            && lux <= 0.0
        {
            out.push(Diagnostic::error(
                CODE_INVALID_SKY,
                file,
                "$.sun.lux",
                format!("sky sun.lux must be > 0, found {lux}"),
            ));
        }
        if let Some(elev) = map_get_f64(sun, "elevation")
            && elev.is_finite()
            && !(-90.0..=90.0).contains(&elev)
        {
            out.push(Diagnostic::error(
                CODE_INVALID_SKY,
                file,
                "$.sun.elevation",
                format!("sky sun.elevation must be in -90..=90, found {elev}"),
            ));
        }
        if let Some(rgb) = map_get(sun, "color").and_then(|v| ron_f64_tuple(v, 3))
            && rgb.iter().all(|c| c.is_finite())
        {
            let min_c = rgb.iter().copied().fold(f64::INFINITY, f64::min);
            let max_c = rgb.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            if min_c < 0.0 || max_c <= 0.0 {
                out.push(Diagnostic::error(
                    CODE_INVALID_SKY,
                    file,
                    "$.sun.color",
                    format!("sky sun.color {rgb:?} must be non-negative with max > 0"),
                ));
            }
        }
    }
}

fn check_recording(file: &Path, value: &RonValue, out: &mut Vec<Diagnostic>) {
    let Some(map) = ron_as_map(value) else {
        out.push(Diagnostic::error(CODE_PARSE_ERROR, file, "$", "recording root must be a struct/map"));
        return;
    };
    check_allowed_top_keys(
        file,
        map,
        &["version", "dt", "scenario", "scenario_hash", "players", "actions", "deltas", "commands", "steps", "fingerprint"],
        out,
    );
    if let Some(dt) = map_get_f64(map, "dt")
        && dt.is_finite()
        && dt <= 0.0
    {
        out.push(Diagnostic::error(CODE_INVALID_PHYSICS_RANGE, file, "$.dt", format!("recording dt must be > 0, found {dt}")));
    }
    if let Some(RonValue::Seq(cmds)) = map_get(map, "commands") {
        let mut prev_step: Option<(i64, i64)> = None;
        for (i, cmd) in cmds.iter().enumerate() {
            let Some(cm) = ron_as_map(cmd) else { continue };
            let step = map_get_i64(cm, "step").unwrap_or(0);
            let player = map_get_i64(cm, "player").unwrap_or(0);
            if step < 0 || player < 0 {
                out.push(Diagnostic::error(
                    CODE_INVALID_PHYSICS_RANGE,
                    file,
                    format!("$.commands[{i}]"),
                    format!("negative step ({step}) or player ({player})"),
                ));
            }
            if let Some(prev) = prev_step {
                if (step, player) < prev {
                    out.push(Diagnostic::error(
                        CODE_UNSORTED_EVENTS,
                        file,
                        format!("$.commands[{i}]"),
                        format!("command log out of order: ({step}, {player}) follows ({}, {})", prev.0, prev.1),
                    ));
                } else if (step, player) == prev {
                    out.push(Diagnostic::error(
                        CODE_DUPLICATE_OR_UNKNOWN_REF,
                        file,
                        format!("$.commands[{i}]"),
                        format!("duplicate command for (step={step}, player={player})"),
                    ));
                }
            }
            prev_step = Some((step, player));
        }
    }
}

fn check_save(file: &Path, value: &RonValue, out: &mut Vec<Diagnostic>) {
    let Some(map) = ron_as_map(value) else {
        out.push(Diagnostic::error(CODE_PARSE_ERROR, file, "$", "save manifest root must be a struct/map"));
        return;
    };
    check_allowed_top_keys(
        file,
        map,
        &["version", "tick", "time", "scenario", "scenario_hash", "bodies", "characters", "fingerprint", "exact"],
        out,
    );
    if let Some(t) = map_get_f64(map, "time")
        && t.is_finite()
        && t < 0.0
    {
        out.push(Diagnostic::error(CODE_INVALID_PHYSICS_RANGE, file, "$.time", format!("save time must be >= 0, found {t}")));
    }
}

/// Extracts the inner field map of a RON enum event like `Walk(at: 1.0, ...)` or plain map `(at: 1.0, ...)`.
fn ron_event_fields(value: &RonValue) -> Option<&RonMap> {
    let map = ron_as_map(value)?;
    // `ron::Value` represents struct variants either directly as a Map of fields,
    // or as a 1-entry Map `{ "VariantName": Map(...) }`.
    if map.len() == 1
        && let Some((_, inner)) = map.iter().next()
        && let Some(inner_map) = ron_as_map(inner)
    {
        return Some(inner_map);
    }
    Some(map)
}

fn ron_number_f64(num: &RonNumber) -> Option<f64> {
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
    match unwrap_option(value)? {
        RonValue::Number(n) => ron_number_f64(n),
        _ => None,
    }
}

fn ron_as_i64(value: &RonValue) -> Option<i64> {
    match unwrap_option(value)? {
        RonValue::Number(RonNumber::I8(v)) => Some(i64::from(*v)),
        RonValue::Number(RonNumber::I16(v)) => Some(i64::from(*v)),
        RonValue::Number(RonNumber::I32(v)) => Some(i64::from(*v)),
        RonValue::Number(RonNumber::I64(v)) => Some(*v),
        RonValue::Number(RonNumber::U8(v)) => Some(i64::from(*v)),
        RonValue::Number(RonNumber::U16(v)) => Some(i64::from(*v)),
        RonValue::Number(RonNumber::U32(v)) => Some(i64::from(*v)),
        RonValue::Number(RonNumber::U64(v)) => i64::try_from(*v).ok(),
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

fn map_get_i64(map: &RonMap, key: &str) -> Option<i64> {
    map_get(map, key).and_then(ron_as_i64)
}

fn map_get_str<'a>(map: &'a RonMap, key: &str) -> Option<&'a str> {
    match map_get(map, key).and_then(unwrap_option)? {
        RonValue::String(s) => Some(s.as_str()),
        _ => None,
    }
}

fn map_get_ident_or_str(map: &RonMap, key: &str) -> Option<String> {
    match map_get(map, key).and_then(unwrap_option)? {
        RonValue::String(s) => Some(s.clone()),
        RonValue::Map(m) if m.len() == 1 => m.iter().next().and_then(|(k, _)| ron_key_str(k)).map(ToOwned::to_owned),
        _ => None,
    }
}
