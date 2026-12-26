#![forbid(unsafe_code)]

use scene_lint::{LintOptions, Severity, assets, lint_repo, wgsl};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

fn temp_dir(label: &str) -> PathBuf {
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("scene-lint-test-{}-{label}-{id}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

// =========================================================================
// 1. WGSL/WESL Shader Rules — Clean Pass + Paired Damaged-Input Negative Tests
// =========================================================================

#[test]
fn wgsl_reversed_smoothstep_pr75_and_l8b() {
    let clean = r#"
        fn fade(age: f32, depth: f32, along: f32) -> f32 {
            // Comment mentioning smoothstep(0.32, 0.08, age) must be ignored!
            /* Nested /* smoothstep(1.0, 0.0, depth) */ comment ignored */
            let a = 1.0 - smoothstep(0.08, 0.32, age);
            let b = 1.0 - smoothstep(0.8, 3.0, depth);
            let c = 1.0 - smoothstep(0.7, 1.0, along);
            return a * b * c;
        }
    "#;
    let clean_findings = wgsl::lint_shader_source(Path::new("clean.wesl"), clean);
    assert!(clean_findings.is_empty(), "expected clean shader to pass, got: {clean_findings:?}");

    // Verbatim minimal repros of PR #75 and m2/l8b-richer-water Metal/SPIR-V UBs.
    let damaged = r#"
        fn bad(age: f32, depth: f32, along: f32) -> f32 {
            let a = smoothstep(0.32, 0.08, age);
            let b = smoothstep(3.0, 0.8, depth);
            let c = smoothstep(1.0, 0.7, along);
            let d = smoothstep(0.5, 0.5, age);
            return a + b + c + d;
        }
    "#;
    let findings = wgsl::lint_shader_source(Path::new("bad.wesl"), damaged);
    let reversed: Vec<_> = findings.iter().filter(|f| f.rule == wgsl::RULE_REVERSED_SMOOTHSTEP).collect();
    assert_eq!(reversed.len(), 4, "expected 4 reversed smoothstep errors, got: {findings:?}");
    assert!(reversed.iter().all(|f| f.severity == Severity::Error));
    assert_eq!(reversed.iter().map(|f| f.line).collect::<Vec<_>>(), vec![3, 4, 5, 6]);
}

#[test]
fn wgsl_unguarded_normalize_strand_nan() {
    let clean = r#"
        fn safe(slope: vec2<f32>, v: vec3<f32>, along: vec3<f32>) -> vec3<f32> {
            let n = normalize(vec3(-slope.x, 1.0, -slope.y));
            let proj = v - along * dot(v, along);
            let facing = select(vec3(0.0, 1.0, 0.0), normalize(proj), length(proj) > 1e-6);
            return normalize(n + vec3(0.0, 0.5, 0.0) + facing * 1e-6);
        }
    "#;
    let clean_findings = wgsl::lint_shader_source(Path::new("clean_norm.wesl"), clean);
    assert!(clean_findings.is_empty(), "expected guarded normalizes to pass, got: {clean_findings:?}");

    // Verbatim minimal repro of strand.wesl end-on and opposing-normal NaN sites.
    let damaged = r#"
        fn strand_bad(p_v: vec3<f32>, along: vec3<f32>, world_normal: vec3<f32>, round: vec3<f32>) -> vec3<f32> {
            let facing = normalize(p_v - along * dot(p_v, along));
            let side = normalize(cross(along, facing));
            let n = normalize(world_normal + round);
            return n + side;
        }
    "#;
    let findings = wgsl::lint_shader_source(Path::new("strand.wesl"), damaged);
    let norm_hits: Vec<_> = findings.iter().filter(|f| f.rule == wgsl::RULE_UNGUARDED_NORMALIZE).collect();
    assert_eq!(norm_hits.len(), 3, "expected 3 unguarded normalize warnings, got: {findings:?}");
    assert_eq!(norm_hits.iter().map(|f| f.line).collect::<Vec<_>>(), vec![3, 4, 5]);
}

#[test]
fn wgsl_unguarded_clip_div_w() {
    let clean = r#"
        fn safe_proj(clip: vec4<f32>, now: vec4<f32>) -> vec3<f32> {
            let depth = clip.z / max(clip.w, 1e-5);
            if now.w > 0.0 {
                let uv = now.xy / now.w;
                return vec3(uv, depth);
            }
            return vec3(0.0, 0.0, depth);
        }
    "#;
    let clean_findings = wgsl::lint_shader_source(Path::new("clean_proj.wesl"), clean);
    assert!(clean_findings.is_empty(), "expected guarded clip divides to pass, got: {clean_findings:?}");

    let damaged = r#"
        fn bad_proj(clip: vec4<f32>, now: vec4<f32>) -> vec3<f32> {
            let depth = clip.z / clip.w;
            let uv = now.xy / now.w;
            return vec3(uv, depth);
        }
    "#;
    let findings = wgsl::lint_shader_source(Path::new("bad_proj.wesl"), damaged);
    let div_hits: Vec<_> = findings.iter().filter(|f| f.rule == wgsl::RULE_UNGUARDED_CLIP_DIV_W).collect();
    assert_eq!(div_hits.len(), 2, "expected 2 unguarded clip-div-w warnings, got: {findings:?}");
    assert_eq!(div_hits.iter().map(|f| f.line).collect::<Vec<_>>(), vec![3, 4]);
}

#[test]
fn wgsl_shift_overflow() {
    let clean = r#"
        fn safe_shifts(x: u32, n: u32) -> u32 {
            var mask = 0u;
            for (var i = 0u; i < 4u; i++) {
                mask |= 1u << i;
            }
            let a = x << 15u;
            let b = x >> (n & 31u);
            let c = 1u << min(n, 31u);
            return mask | a | b | c;
        }
    "#;
    let clean_findings = wgsl::lint_shader_source(Path::new("clean_shift.wesl"), clean);
    assert!(clean_findings.is_empty(), "expected safe shifts to pass, got: {clean_findings:?}");

    let damaged = r#"
        fn bad_shifts(x: u32, shift_var: u32) -> u32 {
            let a = x << 32u;
            let b = 1u << shift_var;
            return a | b;
        }
    "#;
    let findings = wgsl::lint_shader_source(Path::new("bad_shift.wesl"), damaged);
    let shift_hits: Vec<_> = findings.iter().filter(|f| f.rule == wgsl::RULE_SHIFT_OVERFLOW).collect();
    assert_eq!(shift_hits.len(), 2, "expected 2 shift overflow findings, got: {findings:?}");
    assert_eq!(shift_hits[0].severity, Severity::Error);
    assert_eq!(shift_hits[1].severity, Severity::Warning);
}

// =========================================================================
// 2. Scenario, Sea, Sky, Model, Surface & CREDITS Rules
// =========================================================================

#[test]
fn asset_lod_thresholds_pr94() {
    let dir = temp_dir("lod");
    std::fs::write(dir.join("ship.glb"), b"glb").unwrap();

    // Clean model with strictly descending thresholds below 1/tan(30 deg) ending at 0.0.
    let clean_ron = r#"
        #![enable(implicit_some)]
        (
            gltf_path: "ship.glb",
            lods: [
                (nodes: ["hull_LOD0"], min_screen_height: 0.9),
                (nodes: ["hull_LOD1"], min_screen_height: 0.4),
                (nodes: ["hull_LOD2"], min_screen_height: 0.0),
            ],
        )
    "#;
    let clean_findings =
        assets::lint_ron_file(&dir, &dir.join("ship.model.ron"), Path::new("ship.model.ron"), clean_ron);
    assert!(clean_findings.is_empty(), "expected clean LODs to pass, got: {clean_findings:?}");

    // Verbatim repro of PR #94 unreachable threshold (> 1 / tan(30 deg) ~= 1.732) + non-descending cook recipe.
    let damaged_cook = r#"{ "source": "ship.glb", "lodScreenHeights": [2.4, 0.5, 0.6] }"#;
    let findings = assets::lint_json_file(&dir, &dir.join("ship.cook.json"), Path::new("ship.cook.json"), damaged_cook);
    let lod_hits: Vec<_> = findings.iter().filter(|f| f.rule == assets::RULE_LOD_THRESHOLD).collect();
    assert!(
        lod_hits.iter().any(|f| f.severity == Severity::Warning && f.message.contains("1 / tan(60")),
        "expected PR #94 > 1/tan(30°) warning, got: {findings:?}"
    );
    assert!(
        lod_hits.iter().any(|f| f.severity == Severity::Error && f.message.contains("strictly descending")),
        "expected non-descending LOD error, got: {findings:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn asset_sea_folding_and_buoyancy_pr98() {
    let dir = temp_dir("sea");
    let clean_sea = r#"
        (waves: [
            (amplitude: 1.0, wavelength: 90.0, heading_deg: 143.0, steepness: 0.4, phase: 0.0),
            (amplitude: 0.6, wavelength: 55.0, heading_deg: 107.0, steepness: 0.4, phase: 1.3),
        ])
    "#;
    let clean_findings = assets::lint_ron_file(&dir, &dir.join("clean.sea.ron"), Path::new("clean.sea.ron"), clean_sea);
    assert!(clean_findings.is_empty(), "expected clean sea to pass, got: {clean_findings:?}");

    // Verbatim PR #98 repro: steepness=0.5 keeps sum(k*A*steepness)=0.63 < 1.0,
    // while sum(k*A) = 2*pi*4.0 / 20.0 = 1.2566 >= 1.0 (inverted buoyancy / breaking slope!).
    let damaged_buoyancy = r#"
        (waves: [
            (amplitude: 4.0, wavelength: 20.0, heading_deg: 0.0, steepness: 0.5, phase: 0.0),
        ])
    "#;
    let findings =
        assets::lint_ron_file(&dir, &dir.join("rough.sea.ron"), Path::new("rough.sea.ron"), damaged_buoyancy);
    assert!(
        findings.iter().any(|f| f.rule == assets::RULE_SEA_FOLDING && f.message.contains("sum(k * A)")),
        "expected PR #98 sum(k*A) >= 1.0 error, got: {findings:?}"
    );

    // Also catches horizontal Gerstner fold sum(k*A*steepness) >= 1.0.
    let damaged_fold = r#"
        (waves: [
            (amplitude: 4.0, wavelength: 20.0, heading_deg: 0.0, steepness: 0.9, phase: 0.0),
        ])
    "#;
    let fold_findings = assets::lint_ron_file(&dir, &dir.join("fold.sea.ron"), Path::new("fold.sea.ron"), damaged_fold);
    assert!(
        fold_findings.iter().any(|f| f.rule == assets::RULE_SEA_FOLDING && f.message.contains("folds horizontally")),
        "expected Gerstner fold error, got: {fold_findings:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn asset_sky_invalid_sun_pr69() {
    let dir = temp_dir("sky");
    for f in ["bg.ktx2", "refl.ktx2", "diff.ktx2"] {
        std::fs::write(dir.join(f), b"ktx2").unwrap();
    }

    let clean_sky = r#"
        #![enable(implicit_some)]
        (
            background: "bg.ktx2",
            reflections: "refl.ktx2",
            diffuse: "diff.ktx2",
            nits: 1900.0,
            sun: (color: (1.0, 0.95, 0.8), lux: 80000.0, elevation: 25.0),
        )
    "#;
    let clean_findings = assets::lint_ron_file(&dir, &dir.join("noon.sky.ron"), Path::new("noon.sky.ron"), clean_sky);
    assert!(clean_findings.is_empty(), "expected clean sky to pass, got: {clean_findings:?}");

    // Verbatim PR #69 repro: sun.color = (0, 0, 0) -> 0/0 NaN directional light, plus negative lux and missing map.
    let damaged_sky = r#"
        #![enable(implicit_some)]
        (
            background: "missing.ktx2",
            reflections: "refl.ktx2",
            diffuse: "diff.ktx2",
            nits: 1900.0,
            sun: (color: (0.0, 0.0, 0.0), lux: -50.0, elevation: NaN),
        )
    "#;
    let findings = assets::lint_ron_file(&dir, &dir.join("bad.sky.ron"), Path::new("bad.sky.ron"), damaged_sky);
    assert!(findings.iter().any(|f| f.rule == assets::RULE_SKY_INVALID_SUN && f.message.contains("sun.color")));
    assert!(findings.iter().any(|f| f.rule == assets::RULE_SKY_INVALID_SUN && f.message.contains("sun.lux")));
    assert!(findings.iter().any(|f| f.rule == assets::RULE_NON_FINITE));
    assert!(findings.iter().any(|f| f.rule == assets::RULE_MISSING_FILE));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn asset_quaternion_scale_non_finite_and_missing_refs() {
    let dir = temp_dir("scenario");
    std::fs::write(dir.join("ok.sea.ron"), "(waves: [])").unwrap();

    let clean_scenario = r#"
        #![enable(implicit_some)]
        (
            seed: 1,
            duration: 10.0,
            sea: "ok.sea.ron",
            objects: [
                (name: "crate", body: (pose: (position: (0.0, 1.0, 0.0), rotation: (0.0, 0.0, 0.0, 1.0)), scale: (1.0, 1.0, 1.0))),
            ],
        )
    "#;
    let clean_findings =
        assets::lint_ron_file(&dir, &dir.join("ok.scenario.ron"), Path::new("ok.scenario.ron"), clean_scenario);
    assert!(clean_findings.is_empty(), "expected clean scenario to pass, got: {clean_findings:?}");

    let damaged_scenario = r#"
        #![enable(implicit_some)]
        (
            seed: 1,
            duration: inf,
            sea: "ghost.sea.ron",
            objects: [
                (name: "crate", body: (pose: (position: (NaN, 1.0, 0.0), rotation: (0.0, 0.0, 0.0, 0.0)), scale: (1.0, 0.0, 1.0)), model: "missing_ship"),
            ],
        )
    "#;
    let findings =
        assets::lint_ron_file(&dir, &dir.join("bad.scenario.ron"), Path::new("bad.scenario.ron"), damaged_scenario);
    assert!(findings.iter().any(|f| f.rule == assets::RULE_NON_FINITE));
    assert!(findings.iter().any(|f| f.rule == assets::RULE_INVALID_QUATERNION));
    assert!(findings.iter().any(|f| f.rule == assets::RULE_INVALID_SCALE));
    assert_eq!(findings.iter().filter(|f| f.rule == assets::RULE_MISSING_FILE).count(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn asset_surface_json_validation() {
    let dir = temp_dir("surface");
    let scans = dir.join("assets/surfaces/scans");
    std::fs::create_dir_all(&scans).unwrap();
    for suffix in ["diff", "nor", "arm"] {
        std::fs::write(scans.join(format!("oak_{suffix}.webp")), b"webp").unwrap();
    }

    let clean = r#"{ "scan": "oak", "size": 2.0, "textureSize": 1024, "roughness": [0.4, 0.9], "metal": 0.0 }"#;
    let clean_findings = assets::lint_json_file(
        &dir,
        &dir.join("assets/surfaces/oak.surface.json"),
        Path::new("oak.surface.json"),
        clean,
    );
    assert!(clean_findings.is_empty(), "expected clean surface to pass, got: {clean_findings:?}");

    let damaged =
        r#"{ "scan": "missing_scan", "size": 0.0, "textureSize": 300, "roughness": [0.9, 0.2], "metal": 1.5 }"#;
    let findings = assets::lint_json_file(
        &dir,
        &dir.join("assets/surfaces/bad.surface.json"),
        Path::new("bad.surface.json"),
        damaged,
    );
    assert_eq!(findings.iter().filter(|f| f.rule == assets::RULE_MISSING_FILE).count(), 3);
    assert_eq!(findings.iter().filter(|f| f.rule == assets::RULE_SURFACE_INVALID).count(), 4);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn asset_credits_md_coverage() {
    let dir = temp_dir("credits");
    std::fs::create_dir_all(dir.join("assets/cooked/ship")).unwrap();
    std::fs::create_dir_all(dir.join("assets/references/look")).unwrap();
    std::fs::write(dir.join("assets/cooked/ship/ship.glb"), b"glb").unwrap();
    std::fs::write(dir.join("assets/references/look/plate_03_sea.jpg"), b"jpg").unwrap();
    std::fs::write(
        dir.join("assets/CREDITS.md"),
        "| File | Source |\n|---|---|\n| `cooked/ship/*` | Orig |\n| `references/look/plate_01..05_*.jpg` | Orig |\n",
    )
    .unwrap();

    let clean_report = lint_repo(&dir, LintOptions { shaders: false, assets: true });
    assert!(clean_report.findings.is_empty(), "expected credited assets to pass, got: {:?}", clean_report.findings);

    // Add an uncredited asset and confirm it is caught.
    std::fs::create_dir_all(dir.join("assets/cooked/rogue")).unwrap();
    std::fs::write(dir.join("assets/cooked/rogue/mystery.glb"), b"glb").unwrap();
    let report = lint_repo(&dir, LintOptions { shaders: false, assets: true });
    assert_eq!(report.findings.len(), 1);
    assert_eq!(report.findings[0].rule, assets::RULE_UNCREDITED);
    assert!(report.findings[0].message.contains("assets/cooked/rogue/mystery.glb"));
    let _ = std::fs::remove_dir_all(&dir);
}
