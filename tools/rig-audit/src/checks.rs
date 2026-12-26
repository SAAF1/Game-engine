//! Six static audit suites for GLB containers, geometry, skins/rigs, morph targets, animations, and LOD manifests.

use crate::glb::{GlbDocument, GltfRoot, Primitive, component_byte_size, parse_glb, type_component_count};
use crate::manifest::ModelManifest;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Screen-height ceiling at 60 deg vertical FOV (`1 / tan(30 deg) = sqrt(3) ~ 1.73205`).
pub const LOD_TAN30_CEILING: f64 = 1.732_050_807_568_877_2;

/// Audit defect category.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Category {
    GlbStructure,
    Geometry,
    SkinRig,
    MorphTargets,
    Animation,
    LodManifest,
}

impl Category {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::GlbStructure => "glb-structure",
            Self::Geometry => "geometry",
            Self::SkinRig => "skin-rig",
            Self::MorphTargets => "morph-targets",
            Self::Animation => "animation",
            Self::LodManifest => "lod-manifest",
        }
    }
}

/// Severity of an audit finding.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Severity {
    Error,
    Warning,
}

/// Structured audit diagnostic.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finding {
    pub file: String,
    pub category: Category,
    pub severity: Severity,
    pub code: String,
    pub subject: String,
    pub message: String,
}

/// Policy knobs controlling strictness of optional checks.
#[derive(Clone, Copy, Debug, Default)]
pub struct AuditPolicy {
    /// When `true`, embedded image blobs (`image.bufferView` or `data:` URI) are flagged as Errors.
    pub forbid_embedded_images: bool,
}

/// Per-file summary returned alongside findings.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FileStats {
    pub file: String,
    pub bytes: usize,
    pub nodes: usize,
    pub meshes: usize,
    pub triangles: usize,
    pub skins: usize,
    pub morph_targets: usize,
    pub animations: usize,
    pub images: usize,
    pub embedded_images: usize,
}

/// Audits raw GLB bytes (plus optional `.model.ron` manifest) and returns `(FileStats, Vec<Finding>)`.
pub fn audit_glb_bytes(
    file_label: &str,
    bytes: &[u8],
    manifest: Option<&ModelManifest>,
    policy: AuditPolicy,
) -> (FileStats, Vec<Finding>) {
    let mut findings = Vec::new();
    let doc = match parse_glb(bytes) {
        Ok(d) => d,
        Err(errs) => {
            for e in errs {
                findings.push(Finding {
                    file: file_label.to_string(),
                    category: Category::GlbStructure,
                    severity: Severity::Error,
                    code: e.code,
                    subject: "container".into(),
                    message: e.message,
                });
            }
            let empty_stats = FileStats {
                file: file_label.to_string(),
                bytes: bytes.len(),
                nodes: 0,
                meshes: 0,
                triangles: 0,
                skins: 0,
                morph_targets: 0,
                animations: 0,
                images: 0,
                embedded_images: 0,
            };
            return (empty_stats, findings);
        }
    };

    for note in &doc.container_notes {
        findings.push(Finding {
            file: file_label.to_string(),
            category: Category::GlbStructure,
            severity: Severity::Warning,
            code: note.code.clone(),
            subject: "container".into(),
            message: note.message.clone(),
        });
    }

    // 1. BufferView & Accessor structural bounds + alignment
    check_structure(file_label, &doc, &mut findings);

    // 2. Geometry hygiene & embedded images
    let total_triangles = check_geometry(file_label, &doc, policy, &mut findings);

    // 3. Skin & Rig integrity (joints, weights, IBMs, node parent cycles)
    check_skins_and_rig(file_label, &doc, &mut findings);

    // 4. Morph-target integrity & overlay zero-morph bug class
    let total_morphs = check_morph_targets(file_label, &doc, &mut findings);

    // 5. Animation hygiene (monotonic timestamps, CUBICSPLINE 3x, quaternion normalization)
    check_animations(file_label, &doc, &mut findings);

    // 6. LOD & `.model.ron` cross-check
    check_lods(file_label, &doc, manifest, &mut findings);

    let embedded_images = doc
        .root
        .images
        .iter()
        .filter(|img| img.buffer_view.is_some() || img.uri.as_deref().is_some_and(|u| u.starts_with("data:")))
        .count();

    let stats = FileStats {
        file: file_label.to_string(),
        bytes: bytes.len(),
        nodes: doc.root.nodes.len(),
        meshes: doc.root.meshes.len(),
        triangles: total_triangles,
        skins: doc.root.skins.len(),
        morph_targets: total_morphs,
        animations: doc.root.animations.len(),
        images: doc.root.images.len(),
        embedded_images,
    };

    (stats, findings)
}

// ---------------------------------------------------------------------------
// 1. Structural integrity: buffers, bufferViews, accessors, alignment
// ---------------------------------------------------------------------------

fn check_structure(file: &str, doc: &GlbDocument, out: &mut Vec<Finding>) {
    let root = &doc.root;
    let bin_len = doc.bin.len();

    for (bi, buf) in root.buffers.iter().enumerate() {
        if buf.uri.is_none() && buf.byte_length > bin_len {
            out.push(Finding {
                file: file.into(),
                category: Category::GlbStructure,
                severity: Severity::Error,
                code: "buffer-exceeds-bin".into(),
                subject: format!("buffer[{bi}]"),
                message: format!("buffer byteLength {} exceeds GLB BIN chunk length {bin_len}", buf.byte_length),
            });
        }
    }

    for (bvi, bv) in root.buffer_views.iter().enumerate() {
        let Some(buf) = root.buffers.get(bv.buffer) else {
            out.push(Finding {
                file: file.into(),
                category: Category::GlbStructure,
                severity: Severity::Error,
                code: "bufferview-bad-buffer".into(),
                subject: format!("bufferView[{bvi}]"),
                message: format!("references missing buffer {}", bv.buffer),
            });
            continue;
        };
        let end = bv.byte_offset.saturating_add(bv.byte_length);
        if end > buf.byte_length {
            out.push(Finding {
                file: file.into(),
                category: Category::GlbStructure,
                severity: Severity::Error,
                code: "bufferview-out-of-bounds".into(),
                subject: format!("bufferView[{bvi}]"),
                message: format!(
                    "range {}..{} exceeds buffer[{}].byteLength {}",
                    bv.byte_offset, end, bv.buffer, buf.byte_length
                ),
            });
        }
        if let Some(stride) = bv.byte_stride {
            if !(4..=252).contains(&stride) || !stride.is_multiple_of(4) {
                out.push(Finding {
                    file: file.into(),
                    category: Category::GlbStructure,
                    severity: Severity::Error,
                    code: "bufferview-bad-stride-align".into(),
                    subject: format!("bufferView[{bvi}]"),
                    message: format!("byteStride {stride} must be a multiple of 4 in [4, 252]"),
                });
            }
        }
    }

    for (ai, acc) in root.accessors.iter().enumerate() {
        let Some(comp_size) = component_byte_size(acc.component_type) else {
            out.push(Finding {
                file: file.into(),
                category: Category::GlbStructure,
                severity: Severity::Error,
                code: "accessor-bad-component".into(),
                subject: format!("accessor[{ai}]"),
                message: format!("unknown componentType {}", acc.component_type),
            });
            continue;
        };
        let Some(comps) = type_component_count(&acc.accessor_type) else {
            out.push(Finding {
                file: file.into(),
                category: Category::GlbStructure,
                severity: Severity::Error,
                code: "accessor-bad-type".into(),
                subject: format!("accessor[{ai}]"),
                message: format!("unknown accessor type `{}`", acc.accessor_type),
            });
            continue;
        };
        let elem_bytes = comp_size * comps;
        if let Some(bvi) = acc.buffer_view {
            let Some(bv) = root.buffer_views.get(bvi) else {
                out.push(Finding {
                    file: file.into(),
                    category: Category::GlbStructure,
                    severity: Severity::Error,
                    code: "accessor-bad-bufferview".into(),
                    subject: format!("accessor[{ai}]"),
                    message: format!("references missing bufferView {bvi}"),
                });
                continue;
            };
            let abs_off = bv.byte_offset.saturating_add(acc.byte_offset);
            if !abs_off.is_multiple_of(comp_size) {
                out.push(Finding {
                    file: file.into(),
                    category: Category::GlbStructure,
                    severity: Severity::Error,
                    code: "accessor-unaligned-offset".into(),
                    subject: format!("accessor[{ai}]"),
                    message: format!("effective byte offset {abs_off} is not aligned to component size {comp_size}"),
                });
            }
            let stride = bv.byte_stride.unwrap_or(elem_bytes);
            if stride < elem_bytes {
                out.push(Finding {
                    file: file.into(),
                    category: Category::GlbStructure,
                    severity: Severity::Error,
                    code: "accessor-stride-too-small".into(),
                    subject: format!("accessor[{ai}]"),
                    message: format!("bufferView[{bvi}] byteStride {stride} < element byte size {elem_bytes}"),
                });
            } else if acc.count > 0 {
                let end_in_bv = acc.byte_offset + (acc.count - 1) * stride + elem_bytes;
                if end_in_bv > bv.byte_length {
                    out.push(Finding {
                        file: file.into(),
                        category: Category::GlbStructure,
                        severity: Severity::Error,
                        code: "accessor-out-of-bounds".into(),
                        subject: format!("accessor[{ai}]"),
                        message: format!(
                            "spans up to byte {end_in_bv} inside bufferView[{bvi}] (byteLength {})",
                            bv.byte_length
                        ),
                    });
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 2. Geometry hygiene & embedded images
// ---------------------------------------------------------------------------

fn check_geometry(file: &str, doc: &GlbDocument, policy: AuditPolicy, out: &mut Vec<Finding>) -> usize {
    let root = &doc.root;
    let mut total_triangles = 0usize;

    if policy.forbid_embedded_images {
        for (ii, img) in root.images.iter().enumerate() {
            let embedded =
                img.buffer_view.is_some() || img.uri.as_deref().is_some_and(|u| u.starts_with("data:"));
            if embedded {
                let name = img.name.as_deref().unwrap_or("<unnamed>");
                out.push(Finding {
                    file: file.into(),
                    category: Category::Geometry,
                    severity: Severity::Error,
                    code: "embedded-image-forbidden".into(),
                    subject: format!("image[{ii}] `{name}`"),
                    message: "embedded image blob present while policy forbids embedded images".into(),
                });
            }
        }
    }

    for (mi, mesh) in root.meshes.iter().enumerate() {
        let mesh_name = mesh.name.as_deref().unwrap_or("<unnamed>");
        for (pi, prim) in mesh.primitives.iter().enumerate() {
            let subj = format!("mesh[{mi}] `{mesh_name}` prim[{pi}]");

            // Check POSITION
            let positions = if let Some(&pos_acc) = prim.attributes.get("POSITION") {
                match doc.read_accessor_f64(pos_acc) {
                    Ok(v) => {
                        let non_finite = v.iter().filter(|x| !x.is_finite()).count();
                        if non_finite > 0 {
                            out.push(Finding {
                                file: file.into(),
                                category: Category::Geometry,
                                severity: Severity::Error,
                                code: "geom-nonfinite-position".into(),
                                subject: subj.clone(),
                                message: format!("POSITION contains {non_finite} NaN/Inf scalar values"),
                            });
                        }
                        Some(v)
                    }
                    Err(e) => {
                        out.push(Finding {
                            file: file.into(),
                            category: Category::GlbStructure,
                            severity: Severity::Error,
                            code: e.code,
                            subject: subj.clone(),
                            message: format!("POSITION: {}", e.message),
                        });
                        None
                    }
                }
            } else {
                out.push(Finding {
                    file: file.into(),
                    category: Category::Geometry,
                    severity: Severity::Error,
                    code: "geom-missing-position".into(),
                    subject: subj.clone(),
                    message: "primitive is missing required POSITION attribute".into(),
                });
                None
            };

            // Check NORMAL finiteness & unit length (|len - 1| <= 0.05)
            if let Some(&norm_acc) = prim.attributes.get("NORMAL")
                && let Ok(norms) = doc.read_accessor_f64(norm_acc)
            {
                let mut non_finite = 0usize;
                let mut non_unit = 0usize;
                let mut worst_err = 0.0f64;
                for n in norms.chunks_exact(3) {
                    if !n[0].is_finite() || !n[1].is_finite() || !n[2].is_finite() {
                        non_finite += 1;
                        continue;
                    }
                    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                    let err = (len - 1.0).abs();
                    if err > 0.05 {
                        non_unit += 1;
                        worst_err = worst_err.max(err);
                    }
                }
                if non_finite > 0 {
                    out.push(Finding {
                        file: file.into(),
                        category: Category::Geometry,
                        severity: Severity::Error,
                        code: "geom-nonfinite-normal".into(),
                        subject: subj.clone(),
                        message: format!("NORMAL contains {non_finite} non-finite vectors"),
                    });
                }
                if non_unit > 0 {
                    out.push(Finding {
                        file: file.into(),
                        category: Category::Geometry,
                        severity: Severity::Error,
                        code: "geom-nonunit-normal".into(),
                        subject: subj.clone(),
                        message: format!("{non_unit} normals deviate from unit length by > 0.05 (worst {worst_err:.3})"),
                    });
                }
            }

            // Check TEXCOORD_0 finiteness
            if let Some(&uv_acc) = prim.attributes.get("TEXCOORD_0")
                && let Ok(uvs) = doc.read_accessor_f64(uv_acc)
            {
                let bad = uvs.iter().filter(|x| !x.is_finite()).count();
                if bad > 0 {
                    out.push(Finding {
                        file: file.into(),
                        category: Category::Geometry,
                        severity: Severity::Error,
                        code: "geom-nonfinite-uv".into(),
                        subject: subj.clone(),
                        message: format!("TEXCOORD_0 contains {bad} NaN/Inf values"),
                    });
                }
            }

            // Material texture requirements: TEXCOORD_0 & TANGENT
            if let Some(mat_idx) = prim.material {
                if let Some(mat) = root.materials.get(mat_idx) {
                    if mat.references_any_texture() && !prim.attributes.contains_key("TEXCOORD_0") {
                        out.push(Finding {
                            file: file.into(),
                            category: Category::Geometry,
                            severity: Severity::Error,
                            code: "geom-missing-texcoord0".into(),
                            subject: subj.clone(),
                            message: format!(
                                "material[{mat_idx}] `{}` references textures but primitive lacks TEXCOORD_0",
                                mat.name.as_deref().unwrap_or("<unnamed>")
                            ),
                        });
                    }
                    if mat.references_normal_map() && !prim.attributes.contains_key("TANGENT") {
                        out.push(Finding {
                            file: file.into(),
                            category: Category::Geometry,
                            severity: Severity::Warning,
                            code: "geom-missing-tangent".into(),
                            subject: subj.clone(),
                            message: format!(
                                "material[{mat_idx}] `{}` uses normalTexture but primitive lacks precomputed TANGENT",
                                mat.name.as_deref().unwrap_or("<unnamed>")
                            ),
                        });
                    }
                } else {
                    out.push(Finding {
                        file: file.into(),
                        category: Category::GlbStructure,
                        severity: Severity::Error,
                        code: "geom-bad-material-index".into(),
                        subject: subj.clone(),
                        message: format!("references missing material[{mat_idx}]"),
                    });
                }
            }

            // Degenerate zero-area triangles (for TRIANGLES mode = 4)
            if prim.mode == 4
                && let Some(pos) = positions.as_deref()
            {
                let vcount = pos.len() / 3;
                let indices: Option<Vec<u32>> = match prim.indices {
                    Some(idx_acc) => match doc.read_accessor_u32(idx_acc) {
                        Ok(ix) => Some(ix),
                        Err(e) => {
                            out.push(Finding {
                                file: file.into(),
                                category: Category::GlbStructure,
                                severity: Severity::Error,
                                code: e.code,
                                subject: subj.clone(),
                                message: format!("indices: {}", e.message),
                            });
                            None
                        }
                    },
                    None => Some((0..vcount as u32).collect()),
                };

                if let Some(ix) = indices {
                    let tris = ix.len() / 3;
                    total_triangles += tris;
                    let mut oob_idx = 0usize;
                    let mut degenerate = 0usize;
                    for tri in ix.chunks_exact(3) {
                        let [a, b, c] = [tri[0] as usize, tri[1] as usize, tri[2] as usize];
                        if a >= vcount || b >= vcount || c >= vcount {
                            oob_idx += 1;
                            continue;
                        }
                        if a == b || b == c || a == c {
                            degenerate += 1;
                            continue;
                        }
                        let pa = &pos[a * 3..a * 3 + 3];
                        let pb = &pos[b * 3..b * 3 + 3];
                        let pc = &pos[c * 3..c * 3 + 3];
                        let ab = [pb[0] - pa[0], pb[1] - pa[1], pb[2] - pa[2]];
                        let ac = [pc[0] - pa[0], pc[1] - pa[1], pc[2] - pa[2]];
                        let cross = [
                            ab[1] * ac[2] - ab[2] * ac[1],
                            ab[2] * ac[0] - ab[0] * ac[2],
                            ab[0] * ac[1] - ab[1] * ac[0],
                        ];
                        let twice_area = (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2]).sqrt();
                        if !twice_area.is_finite() || twice_area < 2e-12 {
                            degenerate += 1;
                        }
                    }
                    if oob_idx > 0 {
                        out.push(Finding {
                            file: file.into(),
                            category: Category::GlbStructure,
                            severity: Severity::Error,
                            code: "geom-index-out-of-bounds".into(),
                            subject: subj.clone(),
                            message: format!("{oob_idx} triangles reference vertex index >= vertex count {vcount}"),
                        });
                    }
                    if degenerate > 0 {
                        out.push(Finding {
                            file: file.into(),
                            category: Category::Geometry,
                            severity: Severity::Warning,
                            code: "geom-degenerate-triangles".into(),
                            subject: subj.clone(),
                            message: format!("{degenerate} of {tris} triangles are degenerate / zero-area"),
                        });
                    }
                }
            }
        }
    }

    total_triangles
}

// ---------------------------------------------------------------------------
// 3. Skin & Rig integrity
// ---------------------------------------------------------------------------

fn check_skins_and_rig(file: &str, doc: &GlbDocument, out: &mut Vec<Finding>) {
    let root = &doc.root;

    // 3a. Node parent cycles, out-of-range children, multi-parent nodes
    let n_nodes = root.nodes.len();
    let mut parent_count = vec![0usize; n_nodes];
    for (ni, node) in root.nodes.iter().enumerate() {
        for &child in &node.children {
            if child >= n_nodes {
                out.push(Finding {
                    file: file.into(),
                    category: Category::SkinRig,
                    severity: Severity::Error,
                    code: "rig-child-out-of-range".into(),
                    subject: format!("node[{ni}] `{}`", node.name.as_deref().unwrap_or("<unnamed>")),
                    message: format!("child node index {child} >= node count {n_nodes}"),
                });
            } else {
                parent_count[child] += 1;
            }
        }
    }
    for (ci, &cnt) in parent_count.iter().enumerate() {
        if cnt > 1 {
            out.push(Finding {
                file: file.into(),
                category: Category::SkinRig,
                severity: Severity::Error,
                code: "rig-node-multiple-parents".into(),
                subject: format!("node[{ci}] `{}`", root.nodes[ci].name.as_deref().unwrap_or("<unnamed>")),
                message: format!("node has {cnt} parents (glTF scene graph must be a forest)"),
            });
        }
    }
    // 3-color DFS cycle detection: 0 = unvisited, 1 = visiting, 2 = done
    let mut color = vec![0u8; n_nodes];
    for start in 0..n_nodes {
        if color[start] == 0 {
            dfs_cycles(file, root, start, &mut color, out);
        }
    }

    // 3b. Skin definitions & inverseBindMatrices
    for (si, skin) in root.skins.iter().enumerate() {
        let subj = format!("skin[{si}] `{}`", skin.name.as_deref().unwrap_or("<unnamed>"));
        for (ji, &joint_node) in skin.joints.iter().enumerate() {
            if joint_node >= n_nodes {
                out.push(Finding {
                    file: file.into(),
                    category: Category::SkinRig,
                    severity: Severity::Error,
                    code: "skin-joint-node-oob".into(),
                    subject: subj.clone(),
                    message: format!("joints[{ji}] references missing node {joint_node}"),
                });
            }
        }
        if let Some(ibm_acc) = skin.inverse_bind_matrices {
            match doc.read_accessor_f64(ibm_acc) {
                Ok(mats) => {
                    let count = mats.len() / 16;
                    if count < skin.joints.len() {
                        out.push(Finding {
                            file: file.into(),
                            category: Category::SkinRig,
                            severity: Severity::Error,
                            code: "skin-ibm-count-mismatch".into(),
                            subject: subj.clone(),
                            message: format!(
                                "inverseBindMatrices has {count} matrices, fewer than {} joints",
                                skin.joints.len()
                            ),
                        });
                    }
                    let mut non_finite = 0usize;
                    let mut singular = 0usize;
                    for m in mats.chunks_exact(16) {
                        if !m.iter().all(|v| v.is_finite()) {
                            non_finite += 1;
                            continue;
                        }
                        let det = mat4_det_col_major(m);
                        if !det.is_finite() || det.abs() < 1e-6 {
                            singular += 1;
                        }
                    }
                    if non_finite > 0 {
                        out.push(Finding {
                            file: file.into(),
                            category: Category::SkinRig,
                            severity: Severity::Error,
                            code: "skin-ibm-nonfinite".into(),
                            subject: subj.clone(),
                            message: format!("{non_finite} inverse bind matrices contain NaN/Inf"),
                        });
                    }
                    if singular > 0 {
                        out.push(Finding {
                            file: file.into(),
                            category: Category::SkinRig,
                            severity: Severity::Error,
                            code: "skin-ibm-singular".into(),
                            subject: subj.clone(),
                            message: format!("{singular} inverse bind matrices are singular (|det| < 1e-6)"),
                        });
                    }
                }
                Err(e) => out.push(Finding {
                    file: file.into(),
                    category: Category::GlbStructure,
                    severity: Severity::Error,
                    code: e.code,
                    subject: subj,
                    message: format!("inverseBindMatrices: {}", e.message),
                }),
            }
        }
    }

    // 3c. Per-node skinned mesh JOINTS_0 bounds and WEIGHTS_0 normalization
    for (ni, node) in root.nodes.iter().enumerate() {
        let Some(mesh_idx) = node.mesh else { continue };
        let Some(mesh) = root.meshes.get(mesh_idx) else {
            out.push(Finding {
                file: file.into(),
                category: Category::GlbStructure,
                severity: Severity::Error,
                code: "node-bad-mesh".into(),
                subject: format!("node[{ni}]"),
                message: format!("references missing mesh[{mesh_idx}]"),
            });
            continue;
        };
        let skin = match node.skin {
            Some(si) => match root.skins.get(si) {
                Some(s) => Some(s),
                None => {
                    out.push(Finding {
                        file: file.into(),
                        category: Category::SkinRig,
                        severity: Severity::Error,
                        code: "node-bad-skin".into(),
                        subject: format!("node[{ni}] `{}`", node.name.as_deref().unwrap_or("<unnamed>")),
                        message: format!("references missing skin[{si}]"),
                    });
                    None
                }
            },
            None => None,
        };

        for (pi, prim) in mesh.primitives.iter().enumerate() {
            let subj = format!(
                "node[{ni}] `{}` prim[{pi}]",
                node.name.as_deref().unwrap_or("<unnamed>")
            );

            if let Some(&j_acc) = prim.attributes.get("JOINTS_0") {
                if let Some(s) = skin {
                    if let Ok(joints) = doc.read_accessor_u32(j_acc) {
                        let weights = prim
                            .attributes
                            .get("WEIGHTS_0")
                            .and_then(|&w| doc.read_accessor_f64(w).ok());
                        let mut oob = 0usize;
                        let mut max_seen = 0u32;
                        for (idx, &j) in joints.iter().enumerate() {
                            let active = weights.as_ref().and_then(|w| w.get(idx)).is_none_or(|&w| w > 0.0);
                            if (j as usize) >= s.joints.len() && active {
                                oob += 1;
                                max_seen = max_seen.max(j);
                            }
                        }
                        if oob > 0 {
                            out.push(Finding {
                                file: file.into(),
                                category: Category::SkinRig,
                                severity: Severity::Error,
                                code: "skin-joint-index-oob".into(),
                                subject: subj.clone(),
                                message: format!(
                                    "{oob} JOINTS_0 entries >= skin.joints.len() ({}) (max index {max_seen})",
                                    s.joints.len()
                                ),
                            });
                        }
                    }
                } else {
                    out.push(Finding {
                        file: file.into(),
                        category: Category::SkinRig,
                        severity: Severity::Warning,
                        code: "skin-joints-without-skin".into(),
                        subject: subj.clone(),
                        message: "primitive defines JOINTS_0 but node has no skin attached".into(),
                    });
                }
            }

            if let Some(&w_acc) = prim.attributes.get("WEIGHTS_0")
                && let Ok(weights) = doc.read_accessor_f64(w_acc)
            {
                let mut non_finite = 0usize;
                let mut negative = 0usize;
                let mut unnorm = 0usize;
                let mut worst = 0.0f64;
                for w in weights.chunks_exact(4) {
                    if !w.iter().all(|v| v.is_finite()) {
                        non_finite += 1;
                        continue;
                    }
                    if w.iter().any(|&v| v < -1e-6) {
                        negative += 1;
                        continue;
                    }
                    let sum: f64 = w.iter().sum();
                    let err = (sum - 1.0).abs();
                    if err > 1e-2 {
                        unnorm += 1;
                        worst = worst.max(err);
                    }
                }
                if non_finite > 0 {
                    out.push(Finding {
                        file: file.into(),
                        category: Category::SkinRig,
                        severity: Severity::Error,
                        code: "skin-weights-nonfinite".into(),
                        subject: subj.clone(),
                        message: format!("WEIGHTS_0 has {non_finite} vertices with NaN/Inf weights"),
                    });
                }
                if negative > 0 {
                    out.push(Finding {
                        file: file.into(),
                        category: Category::SkinRig,
                        severity: Severity::Error,
                        code: "skin-weights-negative".into(),
                        subject: subj.clone(),
                        message: format!("WEIGHTS_0 has {negative} vertices with negative weights"),
                    });
                }
                if unnorm > 0 {
                    out.push(Finding {
                        file: file.into(),
                        category: Category::SkinRig,
                        severity: Severity::Error,
                        code: "skin-weights-unnormalized".into(),
                        subject: subj,
                        message: format!(
                            "WEIGHTS_0 has {unnorm} vertices with |sum - 1.0| > 1e-2 (worst diff {worst:.4})"
                        ),
                    });
                }
            }
        }
    }
}

fn dfs_cycles(file: &str, root: &GltfRoot, u: usize, color: &mut [u8], out: &mut Vec<Finding>) {
    color[u] = 1;
    for &v in &root.nodes[u].children {
        if v >= root.nodes.len() {
            continue;
        }
        if color[v] == 1 {
            out.push(Finding {
                file: file.into(),
                category: Category::SkinRig,
                severity: Severity::Error,
                code: "rig-node-cycle".into(),
                subject: format!("node[{u}] -> node[{v}]"),
                message: "cycle detected in node parent/child hierarchy".into(),
            });
        } else if color[v] == 0 {
            dfs_cycles(file, root, v, color, out);
        }
    }
    color[u] = 2;
}

/// Exact determinant of a column-major 4x4 matrix.
fn mat4_det_col_major(m: &[f64]) -> f64 {
    let at = |r: usize, c: usize| m[c * 4 + r];
    let det3 = |c0: usize, c1: usize, c2: usize| {
        at(1, c0) * (at(2, c1) * at(3, c2) - at(2, c2) * at(3, c1))
            - at(1, c1) * (at(2, c0) * at(3, c2) - at(2, c2) * at(3, c0))
            + at(1, c2) * (at(2, c0) * at(3, c1) - at(2, c1) * at(3, c0))
    };
    at(0, 0) * det3(1, 2, 3) - at(0, 1) * det3(0, 2, 3) + at(0, 2) * det3(0, 1, 3) - at(0, 3) * det3(0, 1, 2)
}

// ---------------------------------------------------------------------------
// 4. Morph-target integrity & overlay 0-morph bug class
// ---------------------------------------------------------------------------

fn check_morph_targets(file: &str, doc: &GlbDocument, out: &mut Vec<Finding>) -> usize {
    let root = &doc.root;
    let mut total_targets = 0usize;

    // Track whether any head/face mesh at a given LOD suffix has morph targets (for PR #96 overlay check).
    let mut morphed_lods: BTreeSet<String> = BTreeSet::new();
    for node in &root.nodes {
        let Some(mi) = node.mesh else { continue };
        let Some(mesh) = root.meshes.get(mi) else { continue };
        let has_targets = mesh.primitives.iter().any(|p| !p.targets.is_empty());
        if has_targets {
            let name = node.name.as_deref().or(mesh.name.as_deref()).unwrap_or("");
            let lower = name.to_ascii_lowercase();
            if lower.contains("face") || lower.contains("head") {
                morphed_lods.insert(lod_suffix(name).unwrap_or_default().to_string());
            }
        }
    }

    for (mi, mesh) in root.meshes.iter().enumerate() {
        let mesh_name = mesh.name.as_deref().unwrap_or("<unnamed>");
        let subj_mesh = format!("mesh[{mi}] `{mesh_name}`");
        let target_names = mesh.target_names();

        // Expected target count across all primitives in the mesh (glTF 2.0 requires identical count per primitive).
        let prim_counts: Vec<usize> = mesh.primitives.iter().map(|p| p.targets.len()).collect();
        let expected_targets = prim_counts.first().copied().unwrap_or(0);
        total_targets += expected_targets;

        if prim_counts.iter().any(|&c| c != expected_targets) {
            out.push(Finding {
                file: file.into(),
                category: Category::MorphTargets,
                severity: Severity::Error,
                code: "morph-primitive-count-mismatch".into(),
                subject: subj_mesh.clone(),
                message: format!("primitives disagree on morph target counts: {prim_counts:?}"),
            });
        }

        if let Some(ref names) = target_names
            && names.len() != expected_targets
        {
            out.push(Finding {
                file: file.into(),
                category: Category::MorphTargets,
                severity: Severity::Error,
                code: "morph-name-count-mismatch".into(),
                subject: subj_mesh.clone(),
                message: format!(
                    "extras.targetNames has {} entries but primitives have {expected_targets} targets",
                    names.len()
                ),
            });
        }

        if !mesh.weights.is_empty() && mesh.weights.len() != expected_targets {
            out.push(Finding {
                file: file.into(),
                category: Category::MorphTargets,
                severity: Severity::Error,
                code: "morph-weights-count-mismatch".into(),
                subject: subj_mesh.clone(),
                message: format!(
                    "mesh.weights has {} entries but primitives have {expected_targets} targets",
                    mesh.weights.len()
                ),
            });
        }

        for (pi, prim) in mesh.primitives.iter().enumerate() {
            let base_vcount = prim
                .attributes
                .get("POSITION")
                .and_then(|&acc| root.accessors.get(acc))
                .map(|a| a.count);

            for (ti, target) in prim.targets.iter().enumerate() {
                let tname = target_names
                    .as_ref()
                    .and_then(|v| v.get(ti))
                    .map(String::as_str)
                    .unwrap_or("<unnamed>");
                let subj = format!("mesh[{mi}] `{mesh_name}` prim[{pi}] target[{ti}] `{tname}`");

                let mut max_delta = 0.0f64;
                let mut saw_position_delta = false;

                for (attr_name, &acc_idx) in target {
                    if let (Some(base_n), Some(acc)) = (base_vcount, root.accessors.get(acc_idx))
                        && acc.count != base_n
                    {
                        out.push(Finding {
                            file: file.into(),
                            category: Category::MorphTargets,
                            severity: Severity::Error,
                            code: "morph-vertex-count-mismatch".into(),
                            subject: subj.clone(),
                            message: format!(
                                "target {attr_name} vertex count {} != base POSITION count {base_n}",
                                acc.count
                            ),
                        });
                    }
                    if let Ok(vals) = doc.read_accessor_f64(acc_idx) {
                        let non_finite = vals.iter().filter(|v| !v.is_finite()).count();
                        if non_finite > 0 {
                            out.push(Finding {
                                file: file.into(),
                                category: Category::MorphTargets,
                                severity: Severity::Error,
                                code: "morph-nonfinite-delta".into(),
                                subject: subj.clone(),
                                message: format!("target {attr_name} contains {non_finite} NaN/Inf deltas"),
                            });
                        }
                        if attr_name == "POSITION" {
                            saw_position_delta = true;
                            for d in vals.chunks_exact(3) {
                                if d[0].is_finite() && d[1].is_finite() && d[2].is_finite() {
                                    let mag = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
                                    max_delta = max_delta.max(mag);
                                }
                            }
                        }
                    }
                }

                if saw_position_delta && max_delta < 1e-6 {
                    out.push(Finding {
                        file: file.into(),
                        category: Category::MorphTargets,
                        severity: Severity::Warning,
                        code: "morph-empty-target".into(),
                        subject: subj,
                        message: format!("morph target POSITION delta has zero effect (max |delta| = {max_delta:.2e})"),
                    });
                }
            }
        }
    }

    // Check nodes claiming morph weights on a 0-target mesh, plus PR #96 overlay 0-morph check.
    for (ni, node) in root.nodes.iter().enumerate() {
        let Some(mi) = node.mesh else { continue };
        let Some(mesh) = root.meshes.get(mi) else { continue };
        let n_targets = mesh.primitives.first().map_or(0, |p| p.targets.len());
        let node_name = node.name.as_deref().or(mesh.name.as_deref()).unwrap_or("<unnamed>");

        if let Some(ref w) = node.weights
            && !w.is_empty()
            && n_targets == 0
        {
            out.push(Finding {
                file: file.into(),
                category: Category::MorphTargets,
                severity: Severity::Error,
                code: "morph-overlay-zero-targets".into(),
                subject: format!("node[{ni}] `{node_name}`"),
                message: format!("node declares {} morph weights but mesh[{mi}] has 0 morph targets", w.len()),
            });
        }

        let lower = node_name.to_ascii_lowercase();
        let is_facial_overlay = ["beard", "brows", "brow", "lashes", "lash", "mustache", "strand", "overlay"]
            .iter()
            .any(|kw| lower.contains(kw));
        let suffix = lod_suffix(node_name).unwrap_or_default();
        if is_facial_overlay && n_targets == 0 && morphed_lods.contains(suffix) {
            out.push(Finding {
                file: file.into(),
                category: Category::MorphTargets,
                severity: Severity::Warning,
                code: "morph-overlay-zero-targets".into(),
                subject: format!("node[{ni}] `{node_name}`"),
                message: "facial overlay mesh has 0 morph targets while sibling face/head mesh at same LOD has morph targets (PR #96 bug class)".into(),
            });
        }
    }

    total_targets
}

// ---------------------------------------------------------------------------
// 5. Animation hygiene
// ---------------------------------------------------------------------------

fn check_animations(file: &str, doc: &GlbDocument, out: &mut Vec<Finding>) {
    let root = &doc.root;

    for (ai, anim) in root.animations.iter().enumerate() {
        let anim_name = anim.name.as_deref().unwrap_or("<unnamed>");
        for (ci, ch) in anim.channels.iter().enumerate() {
            let subj = format!("anim[{ai}] `{anim_name}` ch[{ci}] ({})", ch.target.path);
            let Some(sampler) = anim.samplers.get(ch.sampler) else {
                out.push(Finding {
                    file: file.into(),
                    category: Category::Animation,
                    severity: Severity::Error,
                    code: "anim-bad-sampler".into(),
                    subject: subj,
                    message: format!("references missing sampler {}", ch.sampler),
                });
                continue;
            };

            let inputs = match doc.read_accessor_f64(sampler.input) {
                Ok(v) => v,
                Err(e) => {
                    out.push(Finding {
                        file: file.into(),
                        category: Category::GlbStructure,
                        severity: Severity::Error,
                        code: e.code,
                        subject: subj,
                        message: format!("sampler.input: {}", e.message),
                    });
                    continue;
                }
            };
            let outputs = match doc.read_accessor_f64(sampler.output) {
                Ok(v) => v,
                Err(e) => {
                    out.push(Finding {
                        file: file.into(),
                        category: Category::GlbStructure,
                        severity: Severity::Error,
                        code: e.code,
                        subject: subj,
                        message: format!("sampler.output: {}", e.message),
                    });
                    continue;
                }
            };

            // Timestamp checks: finite, non-negative, strictly increasing
            if inputs.iter().any(|t| !t.is_finite()) {
                out.push(Finding {
                    file: file.into(),
                    category: Category::Animation,
                    severity: Severity::Error,
                    code: "anim-nonfinite-time".into(),
                    subject: subj.clone(),
                    message: "keyframe timestamps contain NaN/Inf".into(),
                });
            }
            if inputs.iter().any(|&t| t < 0.0) {
                out.push(Finding {
                    file: file.into(),
                    category: Category::Animation,
                    severity: Severity::Error,
                    code: "anim-negative-time".into(),
                    subject: subj.clone(),
                    message: "keyframe timestamps contain negative time".into(),
                });
            }
            if inputs.windows(2).any(|w| w[1] <= w[0]) {
                out.push(Finding {
                    file: file.into(),
                    category: Category::Animation,
                    severity: Severity::Error,
                    code: "anim-nonmonotonic-time".into(),
                    subject: subj.clone(),
                    message: "keyframe timestamps are not strictly increasing".into(),
                });
            }

            // Output finiteness
            if outputs.iter().any(|v| !v.is_finite()) {
                out.push(Finding {
                    file: file.into(),
                    category: Category::Animation,
                    severity: Severity::Error,
                    code: "anim-nonfinite-output".into(),
                    subject: subj.clone(),
                    message: "keyframe output values contain NaN/Inf".into(),
                });
            }

            // Input vs output count (accounting for CUBICSPLINE 3x rule and morph `weights`)
            let Some(out_acc) = root.accessors.get(sampler.output) else { continue };
            let spline_mult = if sampler.interpolation == "CUBICSPLINE" { 3usize } else { 1usize };
            let key_count = inputs.len();

            let expected_out_count = if ch.target.path == "weights" {
                let morph_count = ch
                    .target
                    .node
                    .and_then(|ni| root.nodes.get(ni))
                    .and_then(|n| n.mesh)
                    .and_then(|mi| root.meshes.get(mi))
                    .and_then(|m| m.primitives.first())
                    .map(|p| p.targets.len())
                    .unwrap_or(1)
                    .max(1);
                key_count * spline_mult * morph_count
            } else {
                key_count * spline_mult
            };

            if out_acc.count != expected_out_count {
                out.push(Finding {
                    file: file.into(),
                    category: Category::Animation,
                    severity: Severity::Error,
                    code: "anim-io-count-mismatch".into(),
                    subject: subj.clone(),
                    message: format!(
                        "interpolation `{}` expects output accessor count {expected_out_count} (input={key_count}), got {}",
                        sampler.interpolation, out_acc.count
                    ),
                });
            }

            // Rotation quaternion normalization (for CUBICSPLINE, check the value element index 1 of every 3-tuple)
            if ch.target.path == "rotation" {
                let mut unnorm = 0usize;
                let mut worst = 0.0f64;
                for (q_idx, q) in outputs.chunks_exact(4).enumerate() {
                    if spline_mult == 3 && q_idx % 3 != 1 {
                        continue; // in-tangent / out-tangent need not be unit quaternions
                    }
                    if !q.iter().all(|v| v.is_finite()) {
                        continue;
                    }
                    let len = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
                    let err = (len - 1.0).abs();
                    if err > 1e-2 {
                        unnorm += 1;
                        worst = worst.max(err);
                    }
                }
                if unnorm > 0 {
                    out.push(Finding {
                        file: file.into(),
                        category: Category::Animation,
                        severity: Severity::Error,
                        code: "anim-unnormalized-rotation".into(),
                        subject: subj,
                        message: format!(
                            "{unnorm} rotation keyframe quaternions deviate from unit length by > 1e-2 (worst {worst:.4})"
                        ),
                    });
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 6. LOD & `.model.ron` cross-check
// ---------------------------------------------------------------------------

fn check_lods(file: &str, doc: &GlbDocument, manifest: Option<&ModelManifest>, out: &mut Vec<Finding>) {
    let root = &doc.root;
    let node_by_name: BTreeMap<&str, usize> = root
        .nodes
        .iter()
        .enumerate()
        .filter_map(|(i, n)| n.name.as_deref().map(|name| (name, i)))
        .collect();

    let node_tris_and_mats = |node_idx: usize| -> (usize, BTreeSet<String>) {
        let mut tris = 0usize;
        let mut mats = BTreeSet::new();
        let Some(mesh_idx) = root.nodes.get(node_idx).and_then(|n| n.mesh) else {
            return (0, mats);
        };
        let Some(mesh) = root.meshes.get(mesh_idx) else {
            return (0, mats);
        };
        for prim in &mesh.primitives {
            tris += primitive_triangle_count(root, prim);
            if let Some(mi) = prim.material {
                let mname = root
                    .materials
                    .get(mi)
                    .and_then(|m| m.name.clone())
                    .unwrap_or_else(|| format!("material[{mi}]"));
                mats.insert(mname);
            }
        }
        (tris, mats)
    };

    // 6a. Manifest `.model.ron` LOD checks (if manifest provided with non-empty lods)
    if let Some(m) = manifest
        && !m.lods.is_empty()
    {
        let mut prev_height = f64::INFINITY;
        let mut prev_tris: Option<usize> = None;
        let mut lod0_mats: Option<BTreeSet<String>> = None;

        for (i, lod) in m.lods.iter().enumerate() {
            let subj = format!("manifest lods[{i}]");
            let h = f64::from(lod.min_screen_height);

            if lod.nodes.is_empty() {
                out.push(Finding {
                    file: file.into(),
                    category: Category::LodManifest,
                    severity: Severity::Error,
                    code: "lod-empty-nodes".into(),
                    subject: subj.clone(),
                    message: "LOD entry lists zero nodes".into(),
                });
            }
            if !h.is_finite() || h < 0.0 || h >= LOD_TAN30_CEILING || h > 1.0 {
                out.push(Finding {
                    file: file.into(),
                    category: Category::LodManifest,
                    severity: Severity::Error,
                    code: "lod-threshold-out-of-range".into(),
                    subject: subj.clone(),
                    message: format!(
                        "min_screen_height {h} must be finite in [0.0, 1.0] and below 1/tan(30 deg) ({LOD_TAN30_CEILING:.3})"
                    ),
                });
            } else if h >= prev_height {
                out.push(Finding {
                    file: file.into(),
                    category: Category::LodManifest,
                    severity: Severity::Error,
                    code: "lod-threshold-nonmonotonic".into(),
                    subject: subj.clone(),
                    message: format!("min_screen_height {h} is not strictly less than previous LOD {prev_height}"),
                });
            }
            prev_height = h;

            let mut lod_tris = 0usize;
            let mut lod_mats = BTreeSet::new();
            let mut missing_nodes = Vec::new();
            for node_name in &lod.nodes {
                if let Some(&ni) = node_by_name.get(node_name.as_str()) {
                    let (t, mats) = node_tris_and_mats(ni);
                    lod_tris += t;
                    lod_mats.extend(mats);
                } else {
                    missing_nodes.push(node_name.as_str());
                }
            }
            if !missing_nodes.is_empty() {
                out.push(Finding {
                    file: file.into(),
                    category: Category::LodManifest,
                    severity: Severity::Error,
                    code: "lod-missing-node".into(),
                    subject: subj.clone(),
                    message: format!("references nodes missing from GLB: {}", missing_nodes.join(", ")),
                });
            }

            if let Some(prev_t) = prev_tris
                && lod_tris >= prev_t
            {
                out.push(Finding {
                    file: file.into(),
                    category: Category::LodManifest,
                    severity: Severity::Error,
                    code: "lod-triangles-not-descending".into(),
                    subject: subj.clone(),
                    message: format!(
                        "LOD{i} has {lod_tris} triangles, not strictly fewer than LOD{} ({prev_t})",
                        i - 1
                    ),
                });
            }
            prev_tris = Some(lod_tris);

            if let Some(ref base_mats) = lod0_mats {
                let extra: Vec<&String> = lod_mats.difference(base_mats).collect();
                let dropped: Vec<&String> = base_mats.difference(&lod_mats).collect();
                if !extra.is_empty() {
                    out.push(Finding {
                        file: file.into(),
                        category: Category::LodManifest,
                        severity: Severity::Error,
                        code: "lod-material-mismatch".into(),
                        subject: subj.clone(),
                        message: format!("LOD{i} introduces materials not present in LOD0: {extra:?}"),
                    });
                } else if !dropped.is_empty() {
                    out.push(Finding {
                        file: file.into(),
                        category: Category::LodManifest,
                        severity: Severity::Warning,
                        code: "lod-material-dropped".into(),
                        subject: subj,
                        message: format!("LOD{i} drops materials present in LOD0: {dropped:?}"),
                    });
                }
            } else {
                lod0_mats = Some(lod_mats);
            }
        }

        if let Some(last) = m.lods.last()
            && last.min_screen_height > 0.0
        {
            out.push(Finding {
                file: file.into(),
                category: Category::LodManifest,
                severity: Severity::Warning,
                code: "lod-final-nonzero".into(),
                subject: format!("manifest lods[{}]", m.lods.len() - 1),
                message: format!(
                    "coarsest LOD has min_screen_height {} > 0.0; model will vanish at long distance",
                    last.min_screen_height
                ),
            });
        }
        return;
    }

    // 6b. Fallback: standalone GLB `_LOD0` / `_LOD1` / `_LOD2` naming convention check when no manifest is given.
    let mut by_lod: BTreeMap<usize, (usize, BTreeSet<String>)> = BTreeMap::new();
    for (ni, node) in root.nodes.iter().enumerate() {
        let Some(name) = node.name.as_deref() else { continue };
        if let Some(lvl) = lod_level(name) {
            let (t, mats) = node_tris_and_mats(ni);
            let entry = by_lod.entry(lvl).or_insert_with(|| (0, BTreeSet::new()));
            entry.0 += t;
            entry.1.extend(mats);
        }
    }
    if by_lod.len() >= 2 {
        let mut prev: Option<(usize, usize)> = None;
        let mut base_mats: Option<BTreeSet<String>> = None;
        for (lvl, (tris, mats)) in by_lod {
            if let Some((prev_lvl, prev_tris)) = prev
                && tris >= prev_tris
            {
                out.push(Finding {
                    file: file.into(),
                    category: Category::LodManifest,
                    severity: Severity::Error,
                    code: "lod-triangles-not-descending".into(),
                    subject: format!("_LOD{lvl}"),
                    message: format!(
                        "_LOD{lvl} has {tris} triangles, not strictly fewer than _LOD{prev_lvl} ({prev_tris})"
                    ),
                });
            }
            if let Some(ref base) = base_mats {
                let extra: Vec<&String> = mats.difference(base).collect();
                if !extra.is_empty() {
                    out.push(Finding {
                        file: file.into(),
                        category: Category::LodManifest,
                        severity: Severity::Error,
                        code: "lod-material-mismatch".into(),
                        subject: format!("_LOD{lvl}"),
                        message: format!("_LOD{lvl} introduces materials absent from coarsest/base LOD: {extra:?}"),
                    });
                }
            } else {
                base_mats = Some(mats);
            }
            prev = Some((lvl, tris));
        }
    }
}

fn primitive_triangle_count(root: &GltfRoot, prim: &Primitive) -> usize {
    if prim.mode != 4 {
        return 0;
    }
    if let Some(idx_acc) = prim.indices {
        root.accessors.get(idx_acc).map_or(0, |a| a.count / 3)
    } else {
        prim.attributes
            .get("POSITION")
            .and_then(|&acc| root.accessors.get(acc))
            .map_or(0, |a| a.count / 3)
    }
}

fn lod_suffix(name: &str) -> Option<&str> {
    let idx = name.rfind("_LOD")?;
    let rest = &name[idx + 4..];
    if !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()) {
        Some(&name[idx..])
    } else {
        None
    }
}

fn lod_level(name: &str) -> Option<usize> {
    let suffix = lod_suffix(name)?;
    suffix[4..].parse::<usize>().ok()
}
