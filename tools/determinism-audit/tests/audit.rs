//! Positive and explicit damaged-input negative tests for `determinism-audit`.
//!
//! Every detector rule has both a clean pass case (proving comments, strings, raw strings,
//! `#[cfg(test)]` blocks, and `libm::*` do NOT false-positive) and a paired damaged-source
//! negative test proving injected determinism hazards fail the audit.

#![forbid(unsafe_code)]

use determinism_audit::audit::{DEFAULT_SIM_CRATES, audit_workspace};
use determinism_audit::rules::{Category, ScanOptions, Severity, check_cargo_toml_glam_libm, scan_rust_source};
use std::path::PathBuf;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).parent().unwrap().parent().unwrap().to_path_buf()
}

// ---------------------------------------------------------------------------
// 1. Clean production code & false-positive immunity (positive)
// ---------------------------------------------------------------------------

#[test]
fn clean_code_with_comments_strings_lifetimes_cfg_test_and_libm_has_zero_findings() {
    let clean_src = r##"
use std::collections::{BTreeMap, BTreeSet};

// Line comment mentioning x.sin(), HashMap::new(), Instant::now(), a.mul_add(b, c)
/* Outer block comment
   /* Nested block comment: y.cos(); DVec3::angle_between(a, b); HashSet::new(); */
   still inside outer comment: z.exp(); f64::powf(2.0, 3.0);
*/
pub fn pure_sim<'a>(x: &'a f64, y: f64) -> (f64, &'static str, char) {
    let (s, c) = libm::sincos(*x);
    let e = libm::exp(s) + libm::log(y.max(1.0)) + libm::hypot(s, c) + libm::fma(s, c, y);
    let _msg = "literal string with \"x.sin()\" and HashMap and Instant::now() and a.mul_add(b, c)";
    let _raw = r#"raw string with x.powf(2.0), DQuat::from_axis_angle(a, b), thread_rng()"#;
    let _ch = '\'';
    let mut map: BTreeMap<u64, f64> = BTreeMap::new();
    let mut set: BTreeSet<u64> = BTreeSet::new();
    map.insert(1, e);
    set.insert(1);
    (e, _msg, _ch)
}

/// Helper function legitimately named `sin` (declaration, not a std call)
fn sin(x: f64) -> f64 {
    libm::sin(x)
}

#[cfg(test)]
#[allow(dead_code)]
mod tests {
    use std::collections::{HashMap, HashSet};
    use std::time::Instant;

    #[test]
    fn test_only_code_is_ignored() {
        let _t = Instant::now();
        let _m: HashMap<u32, f64> = HashMap::new();
        let _s: HashSet<u32> = HashSet::new();
        let _v = 1.0f64.sin() + 2.0f64.mul_add(3.0, 4.0);
    }
}

#[cfg(all(test, feature = "extra"))]
fn test_helper(x: f64) -> f64 {
    x.cos()
}
"##;

    let findings = scan_rust_source("clean-crate", "src/lib.rs", clean_src, ScanOptions { glam_libm_enabled: false });
    assert!(findings.is_empty(), "expected 0 findings on clean source, got: {findings:#?}");

    // Whole-file `#![cfg(test)]` module must also produce 0 findings.
    let whole_file_test = "#![cfg(test)]\nuse std::collections::HashMap;\nfn f(x: f64) -> f64 { x.sin() }\n";
    let findings = scan_rust_source("clean-crate", "src/test_only.rs", whole_file_test, ScanOptions::default());
    assert!(findings.is_empty(), "expected 0 findings for #![cfg(test)] file, got: {findings:#?}");
}

#[test]
fn negative_cfg_not_test_is_still_audited() {
    let src = r#"
#[cfg(not(test))]
pub fn prod_only(x: f64) -> f64 {
    x.sin()
}
"#;
    let findings = scan_rust_source("prod", "src/lib.rs", src, ScanOptions::default());
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].category, Category::StdTranscendental);
    assert_eq!(findings[0].symbol, ".sin()");
}

// ---------------------------------------------------------------------------
// 2. Std transcendentals (damaged-source negative test)
// ---------------------------------------------------------------------------

#[test]
fn negative_std_transcendental_methods_and_paths_fail() {
    let damaged = r#"
pub fn bad_math(x: f64, y: f64, z: f32) -> f64 {
    let a = x.sin() + x.cos() + x.tan();
    let (s, c) = x.sin_cos();
    let b = x.asin() + x.acos() + x.atan() + y.atan2(x);
    let d = x.exp() + x.exp2() + x.ln() + x.log(2.0) + x.log2() + x.log10();
    let e = x.powf(y) + x.cbrt() + x.hypot(y);
    let f = f64::sin(x) + f32::cos(z) as f64;
    a + s + c + b + d + e + f
}
"#;
    let findings = scan_rust_source("bad", "src/math.rs", damaged, ScanOptions::default());
    let symbols: Vec<&str> = findings.iter().map(|f| f.symbol.as_str()).collect();
    for expected in [
        ".sin()",
        ".cos()",
        ".tan()",
        ".sin_cos()",
        ".asin()",
        ".acos()",
        ".atan()",
        ".atan2()",
        ".exp()",
        ".exp2()",
        ".ln()",
        ".log()",
        ".log2()",
        ".log10()",
        ".powf()",
        ".cbrt()",
        ".hypot()",
        "f64::sin()",
        "f32::cos()",
    ] {
        assert!(symbols.contains(&expected), "missing expected std transcendental `{expected}` in {symbols:?}");
    }
    assert!(findings.iter().all(|f| f.category == Category::StdTranscendental && f.severity == Severity::Error));
}

// ---------------------------------------------------------------------------
// 3. glam std trig + Cargo.toml `glam/libm` check (positive + negative)
// ---------------------------------------------------------------------------

#[test]
fn negative_glam_std_trig_fails_without_libm_and_passes_with_libm() {
    let src = r#"
pub fn rotate(a: DVec3, b: DVec3, q1: DQuat, q2: DQuat) -> (f64, DQuat) {
    let ang = a.angle_between(b);
    let q_arc = DQuat::from_rotation_arc(a, b);
    let q_axis = DQuat::from_axis_angle(DVec3::Y, ang);
    let q_eul = DQuat::from_euler(EulerRot::YXZ, 0.1, 0.2, 0.3);
    let q_rot = DQuat::from_rotation_y(0.5);
    let blended = q1.slerp(q2, 0.5);
    let (_ax, _th) = blended.to_axis_angle();
    (ang, q_arc * q_axis * q_eul * q_rot)
}
"#;
    // Without glam/libm -> ALL 7 trig calls must fail.
    let without = scan_rust_source("phys", "src/rot.rs", src, ScanOptions { glam_libm_enabled: false });
    assert_eq!(without.len(), 7, "expected 7 glam-std-trig findings, got: {without:#?}");
    assert!(without.iter().all(|f| f.category == Category::GlamStdTrig && f.severity == Severity::Error));

    // With glam/libm enabled -> 0 findings!
    let with_libm = scan_rust_source("phys", "src/rot.rs", src, ScanOptions { glam_libm_enabled: true });
    assert!(with_libm.is_empty(), "expected 0 findings when glam/libm is enabled, got: {with_libm:#?}");

    // Cargo.toml manifest checks: damaged (missing "libm") fails, fixed (with "libm") passes.
    let bad_toml = "[workspace.dependencies]\nglam = { version = \"0.33\", features = [\"f64\", \"serde\"] }\n";
    let (decl, has_libm, finding) = check_cargo_toml_glam_libm("workspace", "Cargo.toml", bad_toml);
    assert!(decl && !has_libm);
    assert_eq!(finding.unwrap().category, Category::GlamMissingLibmFeature);

    let good_toml =
        "[workspace.dependencies]\nglam = { version = \"0.33\", features = [\"f64\", \"libm\", \"serde\"] }\n";
    let (decl, has_libm, finding) = check_cargo_toml_glam_libm("workspace", "Cargo.toml", good_toml);
    assert!(decl && has_libm && finding.is_none());
}

// ---------------------------------------------------------------------------
// 4. Non-deterministic collections (damaged-source negative test)
// ---------------------------------------------------------------------------

#[test]
fn negative_hashmap_hashset_and_random_state_fail() {
    let damaged = r#"
use std::collections::{HashMap, HashSet};
use std::collections::hash_map::RandomState;

pub fn collect() {
    let _m: HashMap<u64, f64> = HashMap::new();
    let _s: HashSet<u64> = HashSet::new();
    let _r = RandomState::new();
}
"#;
    let findings = scan_rust_source("bad", "src/col.rs", damaged, ScanOptions::default());
    assert!(findings.iter().any(|f| f.symbol == "HashMap" && f.category == Category::NonDeterministicCollection));
    assert!(findings.iter().any(|f| f.symbol == "HashSet" && f.category == Category::NonDeterministicCollection));
    assert!(findings.iter().any(|f| f.symbol == "RandomState" && f.category == Category::NonDeterministicCollection));
}

// ---------------------------------------------------------------------------
// 5. Wall-clock, OS entropy, and rayon unordered reductions (negative test)
// ---------------------------------------------------------------------------

#[test]
fn negative_wall_clock_entropy_and_rayon_fail() {
    let damaged = r#"
pub fn nondet(items: &[f64]) -> f64 {
    let _t0 = Instant::now();
    let _t1 = SystemTime::now();
    let _epoch = UNIX_EPOCH;
    let mut _rng = thread_rng();
    let _os = OsRng;
    let sum: f64 = items.par_iter().copied().sum();
    let _ = rayon::join(|| 1, || 2);
    sum
}
"#;
    let findings = scan_rust_source("bad", "src/clock.rs", damaged, ScanOptions::default());
    let symbols: Vec<&str> = findings.iter().map(|f| f.symbol.as_str()).collect();
    for expected in ["Instant::now", "SystemTime::now", "UNIX_EPOCH", "thread_rng()", "OsRng", ".par_iter()", "rayon::"]
    {
        assert!(symbols.contains(&expected), "missing expected `{expected}` in {symbols:?}");
    }
    assert!(findings.iter().all(|f| f.category == Category::WallClockOrEntropy));
}

// ---------------------------------------------------------------------------
// 6. Hardware FMA (`mul_add`) (damaged-source negative test)
// ---------------------------------------------------------------------------

#[test]
fn negative_hardware_fma_mul_add_fails() {
    let damaged = r#"
pub fn fma_drift(a: f64, b: f64, c: f64) -> f64 {
    a.mul_add(b, c) + f64::mul_add(a, b, c)
}
"#;
    let findings = scan_rust_source("bad", "src/fma.rs", damaged, ScanOptions::default());
    assert_eq!(findings.len(), 2, "expected both method and path mul_add findings, got: {findings:#?}");
    assert!(findings.iter().all(|f| f.category == Category::HardwareFma && f.severity == Severity::Error));
}

// ---------------------------------------------------------------------------
// 7. End-to-end workspace audit (clean temp workspace vs damaged temp workspace)
// ---------------------------------------------------------------------------

#[test]
fn workspace_audit_clean_passes_and_damaged_fails() {
    let tmp = std::env::temp_dir().join(format!("determinism-audit-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(tmp.join("crates/demo/src")).unwrap();

    // Clean workspace: glam has "libm", code uses only libm::* and BTreeMap.
    std::fs::write(
        tmp.join("Cargo.toml"),
        "[workspace]\n[workspace.dependencies]\nglam = { version = \"0.33\", features = [\"f64\", \"libm\"] }\n",
    )
    .unwrap();
    std::fs::write(
        tmp.join("crates/demo/src/lib.rs"),
        "use std::collections::BTreeMap;\npub fn step(x: f64) -> f64 { let _m = BTreeMap::<u32, f64>::new(); libm::sin(x) }\n",
    )
    .unwrap();

    let clean = audit_workspace(&tmp, &["demo".into()]).unwrap();
    assert!(clean.is_clean(), "clean workspace should have 0 findings: {:#?}", clean.findings);
    assert!(clean.workspace_glam_has_libm);

    // Damage the workspace: drop "libm" from glam and inject `.sin()`, `HashMap`, and `.mul_add()`.
    std::fs::write(
        tmp.join("Cargo.toml"),
        "[workspace]\n[workspace.dependencies]\nglam = { version = \"0.33\", features = [\"f64\"] }\n",
    )
    .unwrap();
    std::fs::write(
        tmp.join("crates/demo/src/lib.rs"),
        "use std::collections::HashMap;\npub fn step(x: f64, a: DVec3, b: DVec3) -> f64 { let _m: HashMap<u32, f64> = HashMap::new(); x.sin().mul_add(2.0, a.angle_between(b)) }\n",
    )
    .unwrap();

    let damaged = audit_workspace(&tmp, &["demo".into()]).unwrap();
    assert!(damaged.has_errors());
    assert!(!damaged.workspace_glam_has_libm);
    assert!(damaged.findings.iter().any(|f| f.category == Category::GlamMissingLibmFeature));
    assert!(damaged.findings.iter().any(|f| f.category == Category::StdTranscendental));
    assert!(damaged.findings.iter().any(|f| f.category == Category::GlamStdTrig));
    assert!(damaged.findings.iter().any(|f| f.category == Category::NonDeterministicCollection));
    assert!(damaged.findings.iter().any(|f| f.category == Category::HardwareFma));

    let _ = std::fs::remove_dir_all(&tmp);
}

// ---------------------------------------------------------------------------
// 8. Real origin/main audit determinism & baseline sanity check
// ---------------------------------------------------------------------------

#[test]
fn real_workspace_audit_is_deterministic_and_verifies_clean_eng_env() {
    let crates: Vec<String> = DEFAULT_SIM_CRATES.iter().map(|s| (*s).to_string()).collect();
    let r1 = audit_workspace(&repo_root(), &crates).unwrap();
    let r2 = audit_workspace(&repo_root(), &crates).unwrap();

    // Byte-for-byte deterministic JSON output across runs.
    let j1 = serde_json::to_string_pretty(&r1).unwrap();
    let j2 = serde_json::to_string_pretty(&r2).unwrap();
    assert_eq!(j1, j2, "audit report JSON must be byte-for-byte deterministic");

    // `eng-core` and `eng-env` are already libm-clean on origin/main (zero false positives).
    assert_eq!(r1.counts_by_crate["eng-core"], 0, "eng-core should have 0 findings");
    assert_eq!(r1.counts_by_crate["eng-env"], 0, "eng-env should have 0 findings");

    // Verify real known hazards on origin/main are caught.
    assert!(r1.files_scanned >= 30);
    assert!(r1.findings.iter().any(|f| f.file == "crates/eng-ocean/src/gerstner.rs"));
    assert!(r1.findings.iter().any(|f| f.file == "crates/eng-physics/src/contacts.rs"));
    assert!(r1.findings.iter().any(|f| f.file == "crates/eng-audio/src/synth.rs"));
}
