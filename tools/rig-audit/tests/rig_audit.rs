//! Paired clean-pass and explicit damaged-GLB negative tests for all 6 audit categories of `rig-audit`.

#![forbid(unsafe_code)]

use rig_audit::audit::audit_paths;
use rig_audit::checks::{AuditPolicy, Category, Severity, audit_glb_bytes};
use rig_audit::manifest::ModelManifest;
use rig_audit::synth_glb::{BinBuilder, build_clean_character_fixture, pack_glb};
use serde_json::json;
use std::path::PathBuf;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn clean_manifest() -> ModelManifest {
    ModelManifest::from_ron(
        r#"
        #![enable(implicit_some)]
        (
            gltf_path: "clean.glb",
            lods: [
                (nodes: ["face_LOD0"], min_screen_height: 0.45),
                (nodes: ["face_LOD1"], min_screen_height: 0.15),
                (nodes: ["face_LOD2"], min_screen_height: 0.0),
            ],
            colliders: None,
            center_of_mass: None,
            float: None,
            interior_mask: None,
            sockets: [],
        )
        "#,
    )
    .expect("clean manifest must parse")
}

// ---------------------------------------------------------------------------
// 0. Clean rigged/skinned/morphed/animated/3-LOD fixture passes with 0 findings
// ---------------------------------------------------------------------------

#[test]
fn clean_rigged_morphed_animated_lod_glb_passes_with_zero_findings() {
    let (root, bin) = build_clean_character_fixture();
    let glb = pack_glb(&root, &bin);
    let manifest = clean_manifest();

    let (stats, findings) = audit_glb_bytes("clean.glb", &glb, Some(&manifest), AuditPolicy::default());
    assert!(findings.is_empty(), "expected 0 findings on clean GLB, got: {findings:#?}");
    assert_eq!(stats.triangles, 7); // 4 + 2 + 1
    assert_eq!(stats.skins, 1);
    assert_eq!(stats.morph_targets, 1);
    assert_eq!(stats.animations, 1);
}

// ---------------------------------------------------------------------------
// 1. Category 1 — GLB structural integrity (negative damaged tests)
// ---------------------------------------------------------------------------

#[test]
fn negative_damaged_glb_container_and_accessor_bounds_fail() {
    let (root, bin) = build_clean_character_fixture();
    let valid = pack_glb(&root, &bin);

    // 1a. Bad magic
    let mut bad_magic = valid.clone();
    bad_magic[0..4].copy_from_slice(b"BAD!");
    let (_, f) = audit_glb_bytes("bad_magic.glb", &bad_magic, None, AuditPolicy::default());
    assert!(f.iter().any(|x| x.category == Category::GlbStructure && x.code == "glb-bad-magic"));

    // 1b. Wrong version
    let mut bad_ver = valid.clone();
    bad_ver[4..8].copy_from_slice(&1u32.to_le_bytes());
    let (_, f) = audit_glb_bytes("bad_ver.glb", &bad_ver, None, AuditPolicy::default());
    assert!(f.iter().any(|x| x.category == Category::GlbStructure && x.code == "glb-bad-version"));

    // 1c. Header length mismatch
    let mut bad_len = valid.clone();
    bad_len[8..12].copy_from_slice(&((valid.len() as u32) + 8).to_le_bytes());
    let (_, f) = audit_glb_bytes("bad_len.glb", &bad_len, None, AuditPolicy::default());
    assert!(f.iter().any(|x| x.category == Category::GlbStructure && x.code == "glb-length-mismatch"));

    // 1d. BufferView exceeds buffer length + bad byteStride alignment + accessor out of bounds
    let (mut bad_root, bad_bin) = build_clean_character_fixture();
    bad_root["bufferViews"][0]["byteLength"] = json!(999_999);
    bad_root["bufferViews"][1]["byteStride"] = json!(6); // non-multiple of 4
    bad_root["accessors"][2]["byteOffset"] = json!(2); // unaligned for f32 (comp_size = 4)
    let glb = pack_glb(&bad_root, &bad_bin);
    let (_, f) = audit_glb_bytes("bad_bounds.glb", &glb, None, AuditPolicy::default());
    assert!(f.iter().any(|x| x.code == "bufferview-out-of-bounds"));
    assert!(f.iter().any(|x| x.code == "bufferview-bad-stride-align"));
    assert!(f.iter().any(|x| x.code == "accessor-unaligned-offset"));
}

// ---------------------------------------------------------------------------
// 2. Category 2 — Geometry hygiene & embedded images (negative damaged tests)
// ---------------------------------------------------------------------------

#[test]
fn negative_damaged_geometry_and_forbidden_embedded_images_fail() {
    let (mut root, mut bin) = build_clean_character_fixture();

    // Corrupt LOD0 vertex 0 POSITION with NaN
    let pos_off = root["bufferViews"][0]["byteOffset"].as_u64().unwrap() as usize;
    bin[pos_off..pos_off + 4].copy_from_slice(&f32::NAN.to_le_bytes());

    // Corrupt LOD0 NORMAL 0 to non-unit [0, 0, 3.0]
    let norm_off = root["bufferViews"][1]["byteOffset"].as_u64().unwrap() as usize;
    bin[norm_off + 8..norm_off + 12].copy_from_slice(&3.0f32.to_le_bytes());

    // Make LOD2 triangle degenerate (v0 = v1 = v2 = (0,0,0))
    let pos2_bv = root["accessors"][12]["bufferView"].as_u64().unwrap() as usize;
    let pos2_off = root["bufferViews"][pos2_bv]["byteOffset"].as_u64().unwrap() as usize;
    for slot in 0..9 {
        bin[pos2_off + slot * 4..pos2_off + (slot + 1) * 4].copy_from_slice(&0.0f32.to_le_bytes());
    }

    // Remove TEXCOORD_0 and TANGENT from LOD1 (material uses baseColorTexture & normalTexture)
    root["meshes"][1]["primitives"][0]["attributes"]
        .as_object_mut()
        .unwrap()
        .remove("TEXCOORD_0");
    root["meshes"][1]["primitives"][0]["attributes"]
        .as_object_mut()
        .unwrap()
        .remove("TANGENT");

    // Embed an image blob via bufferView
    let mut b = BinBuilder { bin, buffer_views: root["bufferViews"].as_array().unwrap().clone(), accessors: vec![] };
    let img_bv = b.push_raw_bytes(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
    root["bufferViews"] = json!(b.buffer_views);
    root["buffers"][0]["byteLength"] = json!(b.bin.len());
    root["images"] = json!([{ "name": "embedded_tex", "mimeType": "image/png", "bufferView": img_bv }]);

    let glb = pack_glb(&root, &b.bin);
    let (_, f) = audit_glb_bytes("bad_geom.glb", &glb, None, AuditPolicy { forbid_embedded_images: true });
    assert!(f.iter().any(|x| x.category == Category::Geometry && x.code == "geom-nonfinite-position"));
    assert!(f.iter().any(|x| x.category == Category::Geometry && x.code == "geom-nonunit-normal"));
    assert!(f.iter().any(|x| x.category == Category::Geometry && x.code == "geom-degenerate-triangles"));
    assert!(f.iter().any(|x| x.category == Category::Geometry && x.code == "geom-missing-texcoord0"));
    assert!(f.iter().any(|x| x.category == Category::Geometry && x.code == "geom-missing-tangent"));
    assert!(f.iter().any(|x| x.category == Category::Geometry && x.code == "embedded-image-forbidden"));
}

// ---------------------------------------------------------------------------
// 3. Category 3 — Skin & Rig integrity (negative damaged tests)
// ---------------------------------------------------------------------------

#[test]
fn negative_damaged_skin_joints_weights_ibm_and_node_cycle_fail() {
    let (mut root, mut bin) = build_clean_character_fixture();

    // 3a. Out-of-range joint index (skin has 2 joints [0, 1]; set vertex 0 joint 0 = 9)
    let j_acc = root["meshes"][0]["primitives"][0]["attributes"]["JOINTS_0"].as_u64().unwrap() as usize;
    let j_bv = root["accessors"][j_acc]["bufferView"].as_u64().unwrap() as usize;
    let j_off = root["bufferViews"][j_bv]["byteOffset"].as_u64().unwrap() as usize;
    bin[j_off..j_off + 2].copy_from_slice(&9u16.to_le_bytes());

    // 3b. Unnormalized weights on vertex 0 (sum = 1.75) and negative weight on vertex 1
    let w_acc = root["meshes"][0]["primitives"][0]["attributes"]["WEIGHTS_0"].as_u64().unwrap() as usize;
    let w_bv = root["accessors"][w_acc]["bufferView"].as_u64().unwrap() as usize;
    let w_off = root["bufferViews"][w_bv]["byteOffset"].as_u64().unwrap() as usize;
    bin[w_off..w_off + 4].copy_from_slice(&1.5f32.to_le_bytes());
    bin[w_off + 16..w_off + 20].copy_from_slice(&(-0.25f32).to_le_bytes());

    // 3c. Singular inverse bind matrix (zero out matrix 0 -> det = 0)
    let ibm_acc = root["skins"][0]["inverseBindMatrices"].as_u64().unwrap() as usize;
    let ibm_bv = root["accessors"][ibm_acc]["bufferView"].as_u64().unwrap() as usize;
    let ibm_off = root["bufferViews"][ibm_bv]["byteOffset"].as_u64().unwrap() as usize;
    for byte in &mut bin[ibm_off..ibm_off + 64] {
        *byte = 0;
    }

    // 3d. Node cycle: node[0] -> node[1] -> node[0]
    root["nodes"][1]["children"] = json!([0]);

    let glb = pack_glb(&root, &bin);
    let (_, f) = audit_glb_bytes("bad_rig.glb", &glb, None, AuditPolicy::default());
    assert!(f.iter().any(|x| x.category == Category::SkinRig && x.code == "skin-joint-index-oob"));
    assert!(f.iter().any(|x| x.category == Category::SkinRig && x.code == "skin-weights-unnormalized"));
    assert!(f.iter().any(|x| x.category == Category::SkinRig && x.code == "skin-weights-negative"));
    assert!(f.iter().any(|x| x.category == Category::SkinRig && x.code == "skin-ibm-singular"));
    assert!(f.iter().any(|x| x.category == Category::SkinRig && x.code == "rig-node-cycle"));
}

// ---------------------------------------------------------------------------
// 4. Category 4 — Morph targets & PR #96 overlay 0-morph bug class (negative tests)
// ---------------------------------------------------------------------------

#[test]
fn negative_damaged_morph_targets_and_zero_morph_overlay_fail() {
    let (mut root, mut bin) = build_clean_character_fixture();

    // 4a. Morph target name count mismatch (2 names for 1 target)
    root["meshes"][0]["extras"]["targetNames"] = json!(["smile", "blink"]);

    // 4b. Zero-effect empty morph target (zero out all deltas of morph_lod0)
    let m_acc = root["meshes"][0]["primitives"][0]["targets"][0]["POSITION"].as_u64().unwrap() as usize;
    let m_bv = root["accessors"][m_acc]["bufferView"].as_u64().unwrap() as usize;
    let m_off = root["bufferViews"][m_bv]["byteOffset"].as_u64().unwrap() as usize;
    let m_len = root["bufferViews"][m_bv]["byteLength"].as_u64().unwrap() as usize;
    for byte in &mut bin[m_off..m_off + m_len] {
        *byte = 0;
    }

    // 4c. Add a beard_LOD0 overlay node referencing a 0-morph mesh (PR #96 bug class!)
    root["nodes"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "name": "beard_LOD0", "mesh": 2, "weights": [0.0] }));

    let glb = pack_glb(&root, &bin);
    let (_, f) = audit_glb_bytes("bad_morph.glb", &glb, None, AuditPolicy::default());
    assert!(f.iter().any(|x| x.category == Category::MorphTargets && x.code == "morph-name-count-mismatch"));
    assert!(f.iter().any(|x| x.category == Category::MorphTargets && x.code == "morph-empty-target"));
    assert!(
        f.iter()
            .filter(|x| x.category == Category::MorphTargets && x.code == "morph-overlay-zero-targets")
            .count()
            >= 2
    );

    // 4d. Separate fixture: vertex count mismatch & NaN delta in morph target
    let (mut root2, mut bin2) = build_clean_character_fixture();
    let m_acc2 = root2["meshes"][0]["primitives"][0]["targets"][0]["POSITION"].as_u64().unwrap() as usize;
    root2["accessors"][m_acc2]["count"] = json!(3); // base POSITION has 5 vertices
    let m_bv2 = root2["accessors"][m_acc2]["bufferView"].as_u64().unwrap() as usize;
    let m_off2 = root2["bufferViews"][m_bv2]["byteOffset"].as_u64().unwrap() as usize;
    bin2[m_off2..m_off2 + 4].copy_from_slice(&f32::NAN.to_le_bytes());

    let glb2 = pack_glb(&root2, &bin2);
    let (_, f2) = audit_glb_bytes("bad_morph2.glb", &glb2, None, AuditPolicy::default());
    assert!(f2.iter().any(|x| x.code == "morph-vertex-count-mismatch"));
    assert!(f2.iter().any(|x| x.code == "morph-nonfinite-delta"));
}

// ---------------------------------------------------------------------------
// 5. Category 5 — Animation hygiene (positive CUBICSPLINE + negative damaged tests)
// ---------------------------------------------------------------------------

#[test]
fn animation_cubicspline_clean_passes_and_damaged_animations_fail() {
    // 5a. Positive: valid CUBICSPLINE (2 keys -> 6 output VEC4 values; value elements 1 & 4 are unit quaternions)
    let (mut good_root, good_bin) = build_clean_character_fixture();
    let mut b = BinBuilder {
        bin: good_bin,
        buffer_views: good_root["bufferViews"].as_array().unwrap().clone(),
        accessors: good_root["accessors"].as_array().unwrap().clone(),
    };
    let spline_out = b.push_f32(
        &[
            0.0, 0.0, 0.0, 0.0, // key 0 in-tangent
            0.0, 0.0, 0.0, 1.0, // key 0 value (unit)
            0.0, 0.1, 0.0, 0.0, // key 0 out-tangent
            0.0, 0.1, 0.0, 0.0, // key 1 in-tangent
            0.0, 0.707_106_77, 0.0, 0.707_106_77, // key 1 value (unit)
            0.0, 0.0, 0.0, 0.0, // key 1 out-tangent
        ],
        "VEC4",
        6,
    );
    good_root["bufferViews"] = json!(b.buffer_views);
    good_root["accessors"] = json!(b.accessors);
    good_root["buffers"][0]["byteLength"] = json!(b.bin.len());
    good_root["animations"][0]["samplers"][0]["interpolation"] = json!("CUBICSPLINE");
    good_root["animations"][0]["samplers"][0]["output"] = json!(spline_out);

    let (_, f_ok) = audit_glb_bytes("good_spline.glb", &pack_glb(&good_root, &b.bin), None, AuditPolicy::default());
    assert!(f_ok.is_empty(), "valid CUBICSPLINE must pass cleanly, got: {f_ok:#?}");

    // 5b. Negative: negative + non-monotonic timestamps, CUBICSPLINE 3x count mismatch, unnormalized quaternion
    let (mut bad_root, mut bad_bin) = build_clean_character_fixture();
    let t_acc = bad_root["animations"][0]["samplers"][0]["input"].as_u64().unwrap() as usize;
    let t_bv = bad_root["accessors"][t_acc]["bufferView"].as_u64().unwrap() as usize;
    let t_off = bad_root["bufferViews"][t_bv]["byteOffset"].as_u64().unwrap() as usize;
    bad_bin[t_off..t_off + 4].copy_from_slice(&0.5f32.to_le_bytes());
    bad_bin[t_off + 4..t_off + 8].copy_from_slice(&(-0.2f32).to_le_bytes());

    let r_acc = bad_root["animations"][0]["samplers"][0]["output"].as_u64().unwrap() as usize;
    let r_bv = bad_root["accessors"][r_acc]["bufferView"].as_u64().unwrap() as usize;
    let r_off = bad_root["bufferViews"][r_bv]["byteOffset"].as_u64().unwrap() as usize;
    bad_bin[r_off + 12..r_off + 16].copy_from_slice(&2.5f32.to_le_bytes()); // |q| = 2.5

    // Claim CUBICSPLINE while output still has only 2 values (expects 6!)
    bad_root["animations"][0]["samplers"][0]["interpolation"] = json!("CUBICSPLINE");

    let (_, f_bad) = audit_glb_bytes("bad_anim.glb", &pack_glb(&bad_root, &bad_bin), None, AuditPolicy::default());
    assert!(f_bad.iter().any(|x| x.category == Category::Animation && x.code == "anim-negative-time"));
    assert!(f_bad.iter().any(|x| x.category == Category::Animation && x.code == "anim-nonmonotonic-time"));
    assert!(f_bad.iter().any(|x| x.category == Category::Animation && x.code == "anim-io-count-mismatch"));

    // Check unnormalized rotation under LINEAR as well
    bad_root["animations"][0]["samplers"][0]["interpolation"] = json!("LINEAR");
    let (_, f_lin) = audit_glb_bytes("bad_anim_lin.glb", &pack_glb(&bad_root, &bad_bin), None, AuditPolicy::default());
    assert!(f_lin.iter().any(|x| x.category == Category::Animation && x.code == "anim-unnormalized-rotation"));
}

// ---------------------------------------------------------------------------
// 6. Category 6 — LOD & `.model.ron` cross-check (PR #94 bug class negative tests)
// ---------------------------------------------------------------------------

#[test]
fn negative_damaged_lod_order_ceiling_materials_and_missing_nodes_fail() {
    let (mut root, bin) = build_clean_character_fixture();

    // Add a second material and assign it only to LOD1 (material mismatch across LODs!)
    root["materials"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "name": "unexpected_mat" }));
    root["meshes"][1]["primitives"][0]["material"] = json!(1);

    let glb = pack_glb(&root, &bin);

    // Swap LOD0 and LOD1 nodes (triangles NOT descending: 2 -> 4!), exceed 1/tan(30 deg) ceiling (1.85),
    // non-monotonic thresholds, and missing node name!
    let bad_manifest = ModelManifest::from_ron(
        r#"
        #![enable(implicit_some)]
        (
            gltf_path: "bad.glb",
            lods: [
                (nodes: ["face_LOD1"], min_screen_height: 1.85),
                (nodes: ["face_LOD0"], min_screen_height: 0.30),
                (nodes: ["face_LOD2", "ghost_LOD2"], min_screen_height: 0.45),
            ],
            colliders: None,
            center_of_mass: None,
            float: None,
            interior_mask: None,
            sockets: [],
        )
        "#,
    )
    .unwrap();

    let (_, f) = audit_glb_bytes("bad_lod.glb", &glb, Some(&bad_manifest), AuditPolicy::default());
    assert!(f.iter().any(|x| x.category == Category::LodManifest && x.code == "lod-threshold-out-of-range"));
    assert!(f.iter().any(|x| x.category == Category::LodManifest && x.code == "lod-threshold-nonmonotonic"));
    assert!(f.iter().any(|x| x.category == Category::LodManifest && x.code == "lod-triangles-not-descending"));
    assert!(f.iter().any(|x| x.category == Category::LodManifest && x.code == "lod-material-mismatch"));
    assert!(f.iter().any(|x| x.category == Category::LodManifest && x.code == "lod-missing-node"));
    assert!(f.iter().any(|x| x.category == Category::LodManifest && x.code == "lod-final-nonzero"));
}

// ---------------------------------------------------------------------------
// 7. End-to-end CLI / real repo determinism & exit-code verification
// ---------------------------------------------------------------------------

#[test]
fn real_repo_audit_is_deterministic_and_catches_public_man_zero_morph_overlays() {
    let root = repo_root();
    let assets = vec![root.join("assets")];
    let r1 = audit_paths(&root, &assets, AuditPolicy::default()).unwrap();
    let r2 = audit_paths(&root, &assets, AuditPolicy::default()).unwrap();

    // Deterministic JSON serialization
    assert_eq!(serde_json::to_string_pretty(&r1).unwrap(), serde_json::to_string_pretty(&r2).unwrap());

    // All 6 cooked GLB assets audited, 0 hard structural/skin/LOD errors
    assert_eq!(r1.files.len(), 6);
    assert_eq!(r1.error_count, 0);

    // Real PR #96 bug class detected on public_man.glb overlays
    let overlay_warnings: Vec<_> = r1
        .findings
        .iter()
        .filter(|f| f.file.ends_with("public_man.glb") && f.code == "morph-overlay-zero-targets")
        .collect();
    assert_eq!(overlay_warnings.len(), 4, "expected 4 zero-morph overlay warnings on public_man.glb");

    // Policy check: `--forbid-embedded-images` flags embedded blobs as errors
    let strict = audit_paths(&root, &assets, AuditPolicy { forbid_embedded_images: true }).unwrap();
    assert!(strict.has_errors());
    assert!(strict.findings.iter().any(|f| f.code == "embedded-image-forbidden" && f.severity == Severity::Error));
}
