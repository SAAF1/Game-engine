#![forbid(unsafe_code)]

use replay_verify::{
    FileKind, canonical_ron_sha256,
    diff::{DiffKind, diff_nodes, parse_auto},
    fuzz::run_corrupt_fuzz,
    gen_pack::generate_pack,
    verify::{
        CODE_COINCIDENT_LAUNCH, CODE_DUPLICATE_OR_UNKNOWN_REF, CODE_INVALID_PHYSICS_RANGE, CODE_INVALID_QUATERNION,
        CODE_INVALID_SKY, CODE_INVALID_WAVE, CODE_NON_FINITE, CODE_PARSE_ERROR, CODE_UNKNOWN_FIELD,
        CODE_UNSORTED_EVENTS, verify_file, verify_source,
    },
};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

fn temp_dir(label: &str) -> PathBuf {
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("replay-verify-test-{}-{label}-{id}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

const CLEAN_SCENARIO: &str = r#"
#![enable(implicit_some)]
(
    seed: 1,
    duration: 20.0,
    sea: "calm.sea.ron",
    objects: [
        (
            name: "brig",
            body: (
                kind: Dynamic, layer: Hull, shape: Box(half: (4.0, 1.0, 10.0)),
                pose: (position: (0.0, 0.0, 0.0), rotation: (0.0, 0.0, 0.0, 1.0)),
                motion: (linear: (0.0, 0.0, 0.0), angular: (0.0, 0.0, 0.0)),
                mass: 100000.0, center_of_mass: None, friction: 0.8, restitution: 0.0, continuous: false,
            ),
            float: (
                drag_vertical: 0.8, drag_horizontal: 0.2,
                columns: [(bottom: (0.0, -1.0, 0.0), height: 2.0, area: 80.0)],
            ),
            model: None,
        ),
        (
            name: "target",
            body: (
                kind: Dynamic, layer: Hull, shape: Box(half: (4.0, 1.0, 10.0)),
                pose: (position: (50.0, 0.0, 0.0), rotation: (0.0, 0.0, 0.0, 1.0)),
                motion: (linear: (0.0, 0.0, 0.0), angular: (0.0, 0.0, 0.0)),
                mass: 100000.0, center_of_mass: None, friction: 0.8, restitution: 0.0, continuous: false,
            ),
            float: None,
            model: None,
        ),
    ],
    characters: [
        (name: "sailor", value: (height: 1.8, radius: 0.3, mass: 80.0, position: (0.0, 1.1, 0.0))),
    ],
    events: [
        Walk(at: 2.0, character: "sailor", input: (walk: (0.0, 0.0, 1.0), jump: false)),
        LaunchAt(at: 5.0, from: "brig", offset: (4.0, 1.5, 0.0), target: "target", point: (-4.0, 1.5, 0.0), speed: 400.0, radius: 0.08, mass: 14.5),
        Walk(at: 8.0, character: "sailor", input: (walk: (0.0, 0.0, 0.0), jump: false)),
    ],
    cameras: [
        (name: "main", follow: World, position: (25.0, 10.0, 30.0), look_at: (25.0, 1.0, 0.0), fov_deg: 55.0),
    ],
    shots: [(at: 6.0, camera: "main")],
)
"#;

#[test]
fn verify_clean_scenario_and_canonical_hash_stability() {
    let r1 = verify_source(Path::new("clean.scenario.ron"), FileKind::Scenario, CLEAN_SCENARIO);
    assert!(r1.ok(), "expected clean scenario to pass, got: {:?}", r1.diagnostics);
    assert!(r1.sha256.is_some());

    // Formatting and comments must NOT change the canonical SHA-256 fingerprint.
    let reformatted = format!("// Extra comment\n{}", CLEAN_SCENARIO.replace("    ", " "));
    let r2 = verify_source(Path::new("clean.scenario.ron"), FileKind::Scenario, &reformatted);
    assert!(r2.ok(), "reformatted failed: {:?}", r2.diagnostics);
    assert_eq!(r1.sha256, r2.sha256, "canonical hash must ignore comments and whitespace");

    // Verify canonical hash ignores map key order too.
    let v1: ron::Value = ron::from_str("(a: 1.0, b: 2.0)").unwrap();
    let v2: ron::Value = ron::from_str("(b: 2.0, a: 1.0)").unwrap();
    assert_eq!(canonical_ron_sha256(&v1), canonical_ron_sha256(&v2));
}

#[test]
fn verify_damaged_parse_error_rv001() {
    let res = verify_source(Path::new("broken.scenario.ron"), FileKind::Scenario, "(seed: 1, duration: ");
    assert!(!res.ok());
    assert!(res.diagnostics.iter().any(|d| d.code == CODE_PARSE_ERROR));
}

#[test]
fn verify_damaged_non_finite_rv002() {
    let damaged = CLEAN_SCENARIO.replace("duration: 20.0", "duration: NaN");
    let res = verify_source(Path::new("nan.scenario.ron"), FileKind::Scenario, &damaged);
    assert!(!res.ok());
    assert!(res.diagnostics.iter().any(|d| d.code == CODE_NON_FINITE));
}

#[test]
fn verify_damaged_quaternion_rv003() {
    let damaged = CLEAN_SCENARIO.replacen("(0.0, 0.0, 0.0, 1.0)", "(0.0, 0.0, 0.0, 0.0)", 1);
    let res = verify_source(Path::new("quat.scenario.ron"), FileKind::Scenario, &damaged);
    assert!(!res.ok());
    assert!(res.diagnostics.iter().any(|d| d.code == CODE_INVALID_QUATERNION));
}

#[test]
fn verify_damaged_physics_ranges_rv004() {
    for (from, to, label) in [
        ("mass: 100000.0", "mass: -5.0", "negative mass"),
        ("friction: 0.8", "friction: -0.1", "negative friction"),
        ("restitution: 0.0", "restitution: 1.5", "restitution > 1"),
        ("drag_vertical: 0.8", "drag_vertical: -0.2", "negative drag"),
        ("duration: 20.0", "duration: 0.0", "zero duration"),
    ] {
        let damaged = CLEAN_SCENARIO.replacen(from, to, 1);
        let res = verify_source(Path::new("range.scenario.ron"), FileKind::Scenario, &damaged);
        assert!(
            res.diagnostics.iter().any(|d| d.code == CODE_INVALID_PHYSICS_RANGE),
            "expected RV004 for {label}, got: {:?}",
            res.diagnostics
        );
    }
}

#[test]
fn verify_damaged_unsorted_events_rv005() {
    // Reversed timeline (`at: 5.0` then `at: 2.0`).
    let damaged = CLEAN_SCENARIO.replace("at: 2.0", "at: 9.0");
    let res = verify_source(Path::new("unsorted.scenario.ron"), FileKind::Scenario, &damaged);
    assert!(!res.ok());
    assert!(
        res.diagnostics.iter().any(|d| d.code == CODE_UNSORTED_EVENTS),
        "expected RV005, got: {:?}",
        res.diagnostics
    );
}

#[test]
fn verify_damaged_duplicate_and_unknown_refs_rv006() {
    let dup = CLEAN_SCENARIO.replace("name: \"target\"", "name: \"brig\"");
    let res_dup = verify_source(Path::new("dup.scenario.ron"), FileKind::Scenario, &dup);
    assert!(res_dup.diagnostics.iter().any(|d| d.code == CODE_DUPLICATE_OR_UNKNOWN_REF));

    let ghost = CLEAN_SCENARIO.replace("character: \"sailor\"", "character: \"ghost\"");
    let res_ghost = verify_source(Path::new("ghost.scenario.ron"), FileKind::Scenario, &ghost);
    assert!(res_ghost.diagnostics.iter().any(|d| d.code == CODE_DUPLICATE_OR_UNKNOWN_REF));
}

#[test]
fn verify_damaged_coincident_launch_rv007() {
    let damaged = CLEAN_SCENARIO.replace(
        r#"LaunchAt(at: 5.0, from: "brig", offset: (4.0, 1.5, 0.0), target: "target", point: (-4.0, 1.5, 0.0), speed: 400.0, radius: 0.08, mass: 14.5)"#,
        r#"LaunchAt(at: 5.0, from: "brig", offset: (4.0, 1.5, 0.0), target: "brig", point: (4.0, 1.5, 0.0), speed: 400.0, radius: 0.08, mass: 14.5)"#,
    );
    let res = verify_source(Path::new("coinc.scenario.ron"), FileKind::Scenario, &damaged);
    assert!(!res.ok());
    assert!(
        res.diagnostics.iter().any(|d| d.code == CODE_COINCIDENT_LAUNCH),
        "expected RV007, got: {:?}",
        res.diagnostics
    );
}

#[test]
fn verify_sea_clean_and_damaged_rv008() {
    let clean = "(waves: [(amplitude: 1.0, wavelength: 90.0, heading_deg: 143.0, steepness: 0.4, phase: 0.0)])";
    assert!(verify_source(Path::new("ok.sea.ron"), FileKind::Sea, clean).ok());

    let short_wl = "(waves: [(amplitude: 0.01, wavelength: 0.02, heading_deg: 0.0, steepness: 0.1, phase: 0.0)])";
    assert!(verify_source(Path::new("short.sea.ron"), FileKind::Sea, short_wl).diagnostics.iter().any(|d| d.code == CODE_INVALID_WAVE));

    let steep = "(waves: [(amplitude: 4.0, wavelength: 20.0, heading_deg: 0.0, steepness: 0.5, phase: 0.0)])";
    assert!(verify_source(Path::new("steep.sea.ron"), FileKind::Sea, steep).diagnostics.iter().any(|d| d.code == CODE_INVALID_WAVE));
}

#[test]
fn verify_sky_clean_and_damaged_rv009() {
    let clean = r#"
        #![enable(implicit_some)]
        (
            background: "bg.ktx2", reflections: "refl.ktx2", diffuse: "diff.ktx2",
            nits: 1900.0,
            sun: (color: (1.0, 0.9, 0.8), lux: 50000.0, elevation: 20.0),
        )
    "#;
    assert!(verify_source(Path::new("ok.sky.ron"), FileKind::Sky, clean).ok());

    let damaged = r#"
        #![enable(implicit_some)]
        (
            background: "bg.ktx2", reflections: "refl.ktx2", diffuse: "diff.ktx2",
            nits: 1900.0,
            sun: (color: (0.0, 0.0, 0.0), lux: -10.0, elevation: 120.0),
        )
    "#;
    let res = verify_source(Path::new("bad.sky.ron"), FileKind::Sky, damaged);
    assert_eq!(res.diagnostics.iter().filter(|d| d.code == CODE_INVALID_SKY).count(), 3);
}

#[test]
fn verify_unknown_field_rv010_and_recording_save() {
    let unknown = CLEAN_SCENARIO.replacen("seed: 1,", "seed: 1, __typo_field__: 42,", 1);
    let res = verify_source(Path::new("typo.scenario.ron"), FileKind::Scenario, &unknown);
    assert!(res.diagnostics.iter().any(|d| d.code == CODE_UNKNOWN_FIELD));

    let clean_rec = "(version: 1, dt: 0.016666666666666666, commands: [(step: 0, player: 0), (step: 1, player: 0)])";
    assert!(verify_source(Path::new("ok.recording.ron"), FileKind::Recording, clean_rec).ok());

    let bad_rec = "(version: 1, dt: 0.016666666666666666, commands: [(step: 2, player: 0), (step: 1, player: 0)])";
    assert!(verify_source(Path::new("bad.recording.ron"), FileKind::Recording, bad_rec).diagnostics.iter().any(|d| d.code == CODE_UNSORTED_EVENTS));
}

#[test]
fn semantic_diff_ignores_comments_and_enforces_tolerance() {
    let a = parse_auto(Path::new("a.sea.ron"), "// comment\n(waves: [(amplitude: 1.0, wavelength: 90.0)])").unwrap();
    let b = parse_auto(Path::new("b.sea.ron"), "(waves: [(wavelength: 90.0, amplitude: 1.00001)])").unwrap();

    let pass = diff_nodes(&a, &b, 1e-4);
    assert!(pass.passed, "expected delta 1e-5 to pass tol 1e-4: {pass:?}");
    assert_eq!(pass.entries.len(), 1);
    assert_eq!(pass.entries[0].kind, DiffKind::NumericDelta);

    let fail = diff_nodes(&a, &b, 1e-6);
    assert!(!fail.passed, "expected delta 1e-5 to fail tol 1e-6");

    // JSON metric snapshot diff
    let ja = parse_auto(Path::new("m1.json"), r#"{"roll_deg": 12.5, "ok": true}"#).unwrap();
    let jb = parse_auto(Path::new("m2.json"), r#"{"roll_deg": 12.8, "ok": false}"#).unwrap();
    let jdiff = diff_nodes(&ja, &jb, 0.1);
    assert!(!jdiff.passed);
    assert_eq!(jdiff.entries.len(), 2);
}

#[test]
fn corrupt_fuzz_catches_100_percent_with_zero_panics() {
    let report = run_corrupt_fuzz(Path::new("fuzz.scenario.ron"), FileKind::Scenario, CLEAN_SCENARIO, 42, 90);
    assert_eq!(report.total_cases, 90);
    assert_eq!(report.panics, 0, "fuzzer must never panic");
    assert_eq!(report.missed, 0, "missed corruptions: {:?}", report.missed_samples);
    assert_eq!(report.caught, 90);

    let sea = "(waves: [(amplitude: 1.0, wavelength: 90.0, heading_deg: 143.0, steepness: 0.4, phase: 0.0)])";
    let sea_report = run_corrupt_fuzz(Path::new("fuzz.sea.ron"), FileKind::Sea, sea, 7, 45);
    assert_eq!(sea_report.panics, 0);
    assert_eq!(sea_report.missed, 0, "missed sea corruptions: {:?}", sea_report.missed_samples);
}

#[test]
fn gen_pack_produces_deterministic_verified_pack() {
    let dir = temp_dir("pack");
    let m1 = generate_pack(&dir).unwrap();
    assert_eq!(m1.entries.len(), 7);
    for e in &m1.entries {
        let res = verify_file(&dir.join(&e.file));
        assert!(res.ok(), "generated pack file {} failed verify: {:?}", e.file, res.diagnostics);
        assert_eq!(res.sha256.as_deref(), Some(e.sha256.as_str()));
    }
    // Re-running into a second dir produces identical manifest hashes.
    let dir2 = temp_dir("pack2");
    let m2 = generate_pack(&dir2).unwrap();
    let h1: Vec<_> = m1.entries.iter().map(|e| (&e.file, &e.sha256)).collect();
    let h2: Vec<_> = m2.entries.iter().map(|e| (&e.file, &e.sha256)).collect();
    assert_eq!(h1, h2);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&dir2);
}
