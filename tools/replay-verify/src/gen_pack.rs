//! Deterministic M3/M4 stress-scenario pack generator.
//!
//! Writes a complete suite of self-contained, `verify`-clean RON scenarios, sea states,
//! and sky definitions into an output directory (by default `tools/replay-verify/packs/`),
//! along with a canonical SHA-256 `manifest.json`.

use crate::FileKind;
use crate::verify::verify_source;
use serde::Serialize;
use std::path::Path;

#[derive(Clone, Debug, Serialize)]
pub struct PackEntry {
    pub file: String,
    pub kind: FileKind,
    pub sha256: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct PackManifest {
    pub version: u32,
    pub entries: Vec<PackEntry>,
}

const PACK_FILES: &[(&str, &str)] = &[
    (
        "calm.sea.ron",
        r#"// M3/M4 stress pack: calm flat sea.
(
    waves: [],
)
"#,
    ),
    (
        "steep_gale.sea.ron",
        r#"// M3/M4 stress pack: steep multi-directional gale below the sum(k*A) < 1.0 breaking ceiling.
// sum(k*A) = 2*pi*(2.2/45 + 1.4/28 + 0.6/16) = 0.856 < 1.0; sum(k*A*steepness) = 0.449 < 1.0.
(
    waves: [
        (amplitude: 2.2, wavelength: 45.0, heading_deg: 135.0, steepness: 0.55, phase: 0.0),
        (amplitude: 1.4, wavelength: 28.0, heading_deg: 162.0, steepness: 0.50, phase: 1.1),
        (amplitude: 0.6, wavelength: 16.0, heading_deg: 98.0, steepness: 0.50, phase: 2.4),
    ],
)
"#,
    ),
    (
        "fog_dawn.sky.ron",
        r#"#![enable(implicit_some)]
// M3/M4 stress pack: low-elevation dawn/fog sky with valid non-zero sun color.
(
    background: "fog_dawn.bg.ktx2",
    reflections: "fog_dawn.refl.ktx2",
    diffuse: "fog_dawn.diff.ktx2",
    nits: 850.0,
    horizon: (0.42, 0.45, 0.48),
    horizon_at_sun: (0.85, 0.62, 0.44),
    sun: (
        color: (1.0, 0.72, 0.48),
        lux: 22000.0,
        elevation: 4.5,
    ),
)
"#,
    ),
    (
        "calm_dual_hull.scenario.ron",
        r#"#![enable(implicit_some)]
// M3/M4 stress pack: calm dual-hull baseline with monotonically sorted Walk + LaunchAt events.
(
    seed: 101,
    duration: 30.0,
    sea: "calm.sea.ron",
    objects: [
        (
            name: "hull_a",
            body: (
                kind: Dynamic, layer: Hull, shape: Box(half: (4.0, 1.5, 12.0)),
                pose: (position: (0.0, 0.0, 0.0), rotation: (0.0, 0.0, 0.0, 1.0)),
                motion: (linear: (0.0, 0.0, 0.0), angular: (0.0, 0.0, 0.0)),
                mass: 180000.0, center_of_mass: None, friction: 0.8, restitution: 0.0, continuous: false,
            ),
            float: (
                drag_vertical: 0.8, drag_horizontal: 0.2,
                columns: [
                    (bottom: (-2.0, -1.5, -6.0), height: 3.0, area: 48.0),
                    (bottom: ( 2.0, -1.5, -6.0), height: 3.0, area: 48.0),
                    (bottom: (-2.0, -1.5,  6.0), height: 3.0, area: 48.0),
                    (bottom: ( 2.0, -1.5,  6.0), height: 3.0, area: 48.0),
                ],
            ),
            model: None,
        ),
        (
            name: "hull_b",
            body: (
                kind: Dynamic, layer: Hull, shape: Box(half: (4.0, 1.5, 12.0)),
                pose: (position: (45.0, 0.0, 0.0), rotation: (0.0, 0.0, 0.0, 1.0)),
                motion: (linear: (0.0, 0.0, 0.0), angular: (0.0, 0.0, 0.0)),
                mass: 180000.0, center_of_mass: None, friction: 0.8, restitution: 0.0, continuous: false,
            ),
            float: (
                drag_vertical: 0.8, drag_horizontal: 0.2,
                columns: [
                    (bottom: (-2.0, -1.5, -6.0), height: 3.0, area: 48.0),
                    (bottom: ( 2.0, -1.5, -6.0), height: 3.0, area: 48.0),
                    (bottom: (-2.0, -1.5,  6.0), height: 3.0, area: 48.0),
                    (bottom: ( 2.0, -1.5,  6.0), height: 3.0, area: 48.0),
                ],
            ),
            model: None,
        ),
    ],
    characters: [
        (name: "lookout", value: (height: 1.8, radius: 0.3, mass: 80.0, position: (0.0, 1.55, -4.0))),
    ],
    events: [
        Walk(at: 2.0, character: "lookout", input: (walk: (0.0, 0.0, 1.2), jump: false)),
        LaunchAt(at: 5.0, from: "hull_a", offset: (4.2, 1.8, -2.0), target: "hull_b", point: (-4.0, 1.5, 0.0), speed: 380.0, radius: 0.08, mass: 12.0),
        Walk(at: 8.0, character: "lookout", input: (walk: (0.0, 0.0, 0.0), jump: false)),
        LaunchAt(at: 12.0, from: "hull_b", offset: (-4.2, 1.8, 2.0), target: "hull_a", point: (4.0, 1.5, 0.0), speed: 380.0, radius: 0.08, mass: 12.0),
    ],
    cameras: [
        (name: "overview", follow: World, position: (22.0, 14.0, 42.0), look_at: (22.0, 1.0, 0.0), fov_deg: 50.0),
    ],
    shots: [
        (at: 6.0, camera: "overview"),
        (at: 14.0, camera: "overview"),
    ],
)
"#,
    ),
    (
        "steep_gale.scenario.ron",
        r#"#![enable(implicit_some)]
// M3/M4 stress pack: single hull + stacked crates + crew in a steep gale sea.
(
    seed: 202,
    duration: 45.0,
    sea: "steep_gale.sea.ron",
    objects: [
        (
            name: "gale_hull",
            body: (
                kind: Dynamic, layer: Hull, shape: Box(half: (4.5, 1.8, 14.0)),
                pose: (position: (0.0, 0.0, 0.0), rotation: (0.0, 0.0, 0.0, 1.0)),
                motion: (linear: (0.0, 0.0, 0.0), angular: (0.0, 0.0, 0.0)),
                mass: 240000.0, center_of_mass: (0.0, -0.8, 0.0), friction: 0.85, restitution: 0.0, continuous: false,
            ),
            float: (
                drag_vertical: 0.9, drag_horizontal: 0.25,
                columns: [
                    (bottom: (-2.25, -1.8, -7.0), height: 3.6, area: 63.0),
                    (bottom: ( 2.25, -1.8, -7.0), height: 3.6, area: 63.0),
                    (bottom: (-2.25, -1.8,  7.0), height: 3.6, area: 63.0),
                    (bottom: ( 2.25, -1.8,  7.0), height: 3.6, area: 63.0),
                ],
            ),
            model: None,
        ),
        (
            name: "crate_low",
            body: (
                kind: Dynamic, layer: Prop, shape: Box(half: (0.4, 0.4, 0.4)),
                pose: (position: (0.0, 2.25, 2.0), rotation: (0.0, 0.0, 0.0, 1.0)),
                motion: (linear: (0.0, 0.0, 0.0), angular: (0.0, 0.0, 0.0)),
                mass: 25.0, center_of_mass: None, friction: 0.9, restitution: 0.05, continuous: false,
            ),
            float: None,
            model: None,
        ),
    ],
    characters: [
        (name: "helmsman", value: (height: 1.8, radius: 0.3, mass: 82.0, position: (0.0, 1.85, 8.0))),
    ],
    events: [
        Walk(at: 5.0, character: "helmsman", input: (walk: (0.8, 0.0, -0.6), jump: false)),
        Walk(at: 11.0, character: "helmsman", input: (walk: (-0.8, 0.0, 0.6), jump: false)),
        Walk(at: 17.0, character: "helmsman", input: (walk: (0.0, 0.0, 0.0), jump: false)),
    ],
    cameras: [
        (name: "deck", follow: FollowPose("gale_hull"), position: (0.0, 4.5, 13.0), look_at: (0.0, 1.8, -6.0), fov_deg: 60.0),
    ],
    shots: [
        (at: 10.0, camera: "deck"),
        (at: 25.0, camera: "deck"),
    ],
)
"#,
    ),
    (
        "fog_patrol.scenario.ron",
        r#"#![enable(implicit_some)]
// M3/M4 stress pack: dawn fog patrol on gentle calm sea with low-angle lighting.
(
    seed: 303,
    duration: 25.0,
    sea: "calm.sea.ron",
    objects: [
        (
            name: "cutter",
            body: (
                kind: Dynamic, layer: Hull, shape: Box(half: (3.0, 1.2, 9.0)),
                pose: (position: (0.0, 0.0, 0.0), rotation: (0.0, 0.0, 0.0, 1.0)),
                motion: (linear: (0.0, 0.0, -2.5), angular: (0.0, 0.0, 0.0)),
                mass: 95000.0, center_of_mass: (0.0, -0.5, 0.0), friction: 0.8, restitution: 0.0, continuous: false,
            ),
            float: (
                drag_vertical: 0.8, drag_horizontal: 0.15,
                columns: [
                    (bottom: (-1.5, -1.2, -4.5), height: 2.4, area: 27.0),
                    (bottom: ( 1.5, -1.2, -4.5), height: 2.4, area: 27.0),
                    (bottom: (-1.5, -1.2,  4.5), height: 2.4, area: 27.0),
                    (bottom: ( 1.5, -1.2,  4.5), height: 2.4, area: 27.0),
                ],
            ),
            model: None,
        ),
    ],
    characters: [
        (name: "watch", value: (height: 1.78, radius: 0.28, mass: 76.0, position: (0.0, 1.25, -5.0))),
    ],
    events: [
        Walk(at: 3.0, character: "watch", input: (walk: (1.0, 0.0, 0.0), jump: false)),
        Walk(at: 6.0, character: "watch", input: (walk: (-1.0, 0.0, 0.0), jump: false)),
        Walk(at: 9.0, character: "watch", input: (walk: (0.0, 0.0, 0.0), jump: false)),
    ],
    cameras: [
        (name: "bow", follow: FollowPosition("cutter"), position: (-12.0, 3.5, -16.0), look_at: (0.0, 1.5, 0.0), fov_deg: 48.0),
    ],
    shots: [(at: 8.0, camera: "bow")],
)
"#,
    ),
    (
        "land_walk_edge.scenario.ron",
        r#"#![enable(implicit_some)]
// M3/M4 stress pack: sea-free land scene with start/stop/turn/jump edge cases.
(
    seed: 404,
    duration: 20.0,
    objects: [
        (
            name: "ground",
            body: (
                kind: Static, layer: World, shape: Box(half: (80.0, 1.0, 80.0)),
                pose: (position: (0.0, -1.0, 0.0), rotation: (0.0, 0.0, 0.0, 1.0)),
                motion: (linear: (0.0, 0.0, 0.0), angular: (0.0, 0.0, 0.0)),
                mass: 0.0, center_of_mass: None, friction: 0.9, restitution: 0.0, continuous: false,
            ),
            float: None,
            model: None,
        ),
        (
            name: "step_block",
            body: (
                kind: Static, layer: World, shape: Box(half: (2.0, 0.2, 2.0)),
                pose: (position: (0.0, 0.2, -5.0), rotation: (0.0, 0.0, 0.0, 1.0)),
                motion: (linear: (0.0, 0.0, 0.0), angular: (0.0, 0.0, 0.0)),
                mass: 0.0, center_of_mass: None, friction: 0.85, restitution: 0.0, continuous: false,
            ),
            float: None,
            model: None,
        ),
    ],
    characters: [
        (name: "runner", value: (height: 1.8, radius: 0.3, mass: 78.0, position: (0.0, 0.05, 4.0))),
    ],
    events: [
        Walk(at: 1.0, character: "runner", input: (walk: (0.0, 0.0, -1.6), jump: false)),
        Walk(at: 4.5, character: "runner", input: (walk: (0.0, 0.0, -1.6), jump: true)),
        Walk(at: 5.0, character: "runner", input: (walk: (1.2, 0.0, 0.0), jump: false)),
        Walk(at: 9.0, character: "runner", input: (walk: (0.0, 0.0, 0.0), jump: false)),
    ],
    cameras: [
        (name: "track", follow: World, position: (-8.0, 3.0, 8.0), look_at: (0.0, 0.8, -3.0), fov_deg: 55.0),
    ],
    shots: [
        (at: 4.6, camera: "track"),
        (at: 10.0, camera: "track"),
    ],
)
"#,
    ),
];

/// Writes the deterministic stress pack into `out_dir`, verifying every generated file
/// and emitting `manifest.json` with canonical SHA-256 hashes.
pub fn generate_pack(out_dir: &Path) -> Result<PackManifest, String> {
    std::fs::create_dir_all(out_dir).map_err(|e| format!("failed to create {}: {e}", out_dir.display()))?;
    let mut entries = Vec::with_capacity(PACK_FILES.len());

    for &(filename, content) in PACK_FILES {
        let full = out_dir.join(filename);
        let kind = FileKind::from_path(&full);
        let check = verify_source(&full, kind, content);
        if !check.ok() {
            return Err(format!("generated pack file `{filename}` failed verify: {:?}", check.diagnostics));
        }
        let sha256 = check.sha256.ok_or_else(|| format!("missing sha256 for `{filename}`"))?;
        std::fs::write(&full, content).map_err(|e| format!("failed to write {}: {e}", full.display()))?;
        entries.push(PackEntry { file: filename.to_string(), kind, sha256 });
    }

    let manifest = PackManifest { version: 1, entries };
    let manifest_json =
        serde_json::to_string_pretty(&manifest).map_err(|e| format!("failed to serialize manifest: {e}"))?;
    std::fs::write(out_dir.join("manifest.json"), format!("{manifest_json}\n"))
        .map_err(|e| format!("failed to write manifest.json: {e}"))?;

    Ok(manifest)
}
