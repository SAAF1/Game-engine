//! Spec-compliant GLB v2 binary builder for constructing clean and damaged test fixtures in memory.

use crate::glb::{CHUNK_BIN, CHUNK_JSON, COMP_F32, COMP_U16, GLB_MAGIC};
use serde_json::{Value, json};

/// Builds a 4-byte-aligned GLB v2 binary container from a JSON document and raw BIN payload.
pub fn pack_glb(root: &Value, bin: &[u8]) -> Vec<u8> {
    let mut json_bytes = serde_json::to_vec(root).expect("JSON serialization must succeed");
    while !json_bytes.len().is_multiple_of(4) {
        json_bytes.push(b' ');
    }
    let mut bin_bytes = bin.to_vec();
    while !bin_bytes.len().is_multiple_of(4) {
        bin_bytes.push(0);
    }

    let has_bin = !bin_bytes.is_empty();
    let total_len = 12 + 8 + json_bytes.len() + if has_bin { 8 + bin_bytes.len() } else { 0 };
    let mut out = Vec::with_capacity(total_len);

    // 12-byte GLB header
    out.extend_from_slice(&GLB_MAGIC.to_le_bytes());
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total_len as u32).to_le_bytes());

    // JSON chunk
    out.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(&CHUNK_JSON.to_le_bytes());
    out.extend_from_slice(&json_bytes);

    // Optional BIN chunk
    if has_bin {
        out.extend_from_slice(&(bin_bytes.len() as u32).to_le_bytes());
        out.extend_from_slice(&CHUNK_BIN.to_le_bytes());
        out.extend_from_slice(&bin_bytes);
    }

    out
}

/// Binary buffer accumulator that appends 4-byte-aligned typed glTF accessors.
#[derive(Default)]
pub struct BinBuilder {
    pub bin: Vec<u8>,
    pub buffer_views: Vec<Value>,
    pub accessors: Vec<Value>,
}

impl BinBuilder {
    fn align4(&mut self) {
        while !self.bin.len().is_multiple_of(4) {
            self.bin.push(0);
        }
    }

    pub fn push_f32(&mut self, values: &[f32], acc_type: &str, count: usize) -> usize {
        self.align4();
        let offset = self.bin.len();
        for &v in values {
            self.bin.extend_from_slice(&v.to_le_bytes());
        }
        let byte_len = self.bin.len() - offset;
        let bv = self.buffer_views.len();
        self.buffer_views.push(json!({ "buffer": 0, "byteOffset": offset, "byteLength": byte_len }));
        let acc = self.accessors.len();
        self.accessors.push(json!({
            "bufferView": bv,
            "byteOffset": 0,
            "componentType": COMP_F32,
            "count": count,
            "type": acc_type,
        }));
        acc
    }

    pub fn push_u16(&mut self, values: &[u16], acc_type: &str, count: usize) -> usize {
        self.align4();
        let offset = self.bin.len();
        for &v in values {
            self.bin.extend_from_slice(&v.to_le_bytes());
        }
        let byte_len = self.bin.len() - offset;
        let bv = self.buffer_views.len();
        self.buffer_views.push(json!({ "buffer": 0, "byteOffset": offset, "byteLength": byte_len }));
        let acc = self.accessors.len();
        self.accessors.push(json!({
            "bufferView": bv,
            "byteOffset": 0,
            "componentType": COMP_U16,
            "count": count,
            "type": acc_type,
        }));
        acc
    }

    pub fn push_raw_bytes(&mut self, bytes: &[u8]) -> usize {
        self.align4();
        let offset = self.bin.len();
        self.bin.extend_from_slice(bytes);
        let bv = self.buffer_views.len();
        self.buffer_views.push(json!({ "buffer": 0, "byteOffset": offset, "byteLength": bytes.len() }));
        bv
    }
}

/// Builds a clean, spec-compliant, rigged, skinned, morphed, animated, 3-LOD character GLB `(json, bin)`.
/// Callers can mutate either the returned `Value` or `Vec<u8>` before calling [`pack_glb`] to test exact defects.
pub fn build_clean_character_fixture() -> (Value, Vec<u8>) {
    let mut b = BinBuilder::default();

    // LOD0 mesh: 4 triangles (5 vertices, pyramid/quad fan), non-degenerate, unit normals, UVs, tangents
    let pos_lod0 = b.push_f32(
        &[
            0.0, 0.0, 0.0, // v0
            1.0, 0.0, 0.0, // v1
            1.0, 1.0, 0.0, // v2
            0.0, 1.0, 0.0, // v3
            0.5, 0.5, 0.5, // v4
        ],
        "VEC3",
        5,
    );
    let norm_lod0 = b.push_f32(
        &[0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0],
        "VEC3",
        5,
    );
    let uv_lod0 = b.push_f32(&[0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, 1.0, 0.5, 0.5], "VEC2", 5);
    let tan_lod0 = b.push_f32(
        &[
            1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0,
        ],
        "VEC4",
        5,
    );
    let joints_lod0 = b.push_u16(
        &[0, 1, 0, 0, 0, 1, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0],
        "VEC4",
        5,
    );
    let weights_lod0 = b.push_f32(
        &[
            0.75, 0.25, 0.0, 0.0, 0.75, 0.25, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.5, 0.5, 0.0, 0.0,
        ],
        "VEC4",
        5,
    );
    let idx_lod0 = b.push_u16(&[0, 1, 4, 1, 2, 4, 2, 3, 4, 3, 0, 4], "SCALAR", 12); // 4 triangles
    let morph_lod0 = b.push_f32(
        &[0.0, 0.05, 0.0, 0.0, 0.05, 0.0, 0.0, 0.1, 0.0, 0.0, 0.1, 0.0, 0.0, 0.08, 0.0],
        "VEC3",
        5,
    );

    // LOD1 mesh: 2 triangles (4 vertices)
    let pos_lod1 = b.push_f32(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 0.0], "VEC3", 4);
    let norm_lod1 = b.push_f32(&[0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0], "VEC3", 4);
    let uv_lod1 = b.push_f32(&[0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, 1.0], "VEC2", 4);
    let tan_lod1 = b.push_f32(
        &[1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0],
        "VEC4",
        4,
    );
    let idx_lod1 = b.push_u16(&[0, 1, 2, 0, 2, 3], "SCALAR", 6); // 2 triangles

    // LOD2 mesh: 1 triangle (3 vertices)
    let pos_lod2 = b.push_f32(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.5, 1.0, 0.0], "VEC3", 3);
    let norm_lod2 = b.push_f32(&[0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0], "VEC3", 3);
    let uv_lod2 = b.push_f32(&[0.0, 0.0, 1.0, 0.0, 0.5, 1.0], "VEC2", 3);
    let tan_lod2 = b.push_f32(&[1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0], "VEC4", 3);
    let idx_lod2 = b.push_u16(&[0, 1, 2], "SCALAR", 3); // 1 triangle

    // Inverse bind matrices for 2 joints (two 4x4 identity matrices)
    let identity: [f32; 16] = [
        1.0, 0.0, 0.0, 0.0, // col 0
        0.0, 1.0, 0.0, 0.0, // col 1
        0.0, 0.0, 1.0, 0.0, // col 2
        0.0, 0.0, 0.0, 1.0, // col 3
    ];
    let mut ibms = Vec::with_capacity(32);
    ibms.extend_from_slice(&identity);
    ibms.extend_from_slice(&identity);
    let ibm_acc = b.push_f32(&ibms, "MAT4", 2);

    // Animation: 2 keyframes (t = 0.0, 1.0) with unit rotation quaternions
    let anim_t = b.push_f32(&[0.0, 1.0], "SCALAR", 2);
    let anim_rot = b.push_f32(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.707_106_77, 0.0, 0.707_106_77], "VEC4", 2);

    let root = json!({
        "asset": { "version": "2.0", "generator": "rig-audit-fixture" },
        "scenes": [{ "nodes": [0, 2, 3, 4] }],
        "nodes": [
            { "name": "root_bone", "children": [1] },
            { "name": "head_bone" },
            { "name": "face_LOD0", "mesh": 0, "skin": 0 },
            { "name": "face_LOD1", "mesh": 1 },
            { "name": "face_LOD2", "mesh": 2 }
        ],
        "skins": [{
            "name": "body_skin",
            "inverseBindMatrices": ibm_acc,
            "joints": [0, 1]
        }],
        "materials": [{
            "name": "skin_mat",
            "pbrMetallicRoughness": {
                "baseColorTexture": { "index": 0 }
            },
            "normalTexture": { "index": 0 }
        }],
        "textures": [{ "source": 0 }],
        "images": [{ "name": "skin_albedo", "uri": "skin_albedo.ktx2" }],
        "meshes": [
            {
                "name": "face_LOD0",
                "weights": [0.0],
                "extras": { "targetNames": ["smile"] },
                "primitives": [{
                    "attributes": {
                        "POSITION": pos_lod0,
                        "NORMAL": norm_lod0,
                        "TEXCOORD_0": uv_lod0,
                        "TANGENT": tan_lod0,
                        "JOINTS_0": joints_lod0,
                        "WEIGHTS_0": weights_lod0
                    },
                    "indices": idx_lod0,
                    "material": 0,
                    "targets": [{ "POSITION": morph_lod0 }]
                }]
            },
            {
                "name": "face_LOD1",
                "primitives": [{
                    "attributes": {
                        "POSITION": pos_lod1,
                        "NORMAL": norm_lod1,
                        "TEXCOORD_0": uv_lod1,
                        "TANGENT": tan_lod1
                    },
                    "indices": idx_lod1,
                    "material": 0
                }]
            },
            {
                "name": "face_LOD2",
                "primitives": [{
                    "attributes": {
                        "POSITION": pos_lod2,
                        "NORMAL": norm_lod2,
                        "TEXCOORD_0": uv_lod2,
                        "TANGENT": tan_lod2
                    },
                    "indices": idx_lod2,
                    "material": 0
                }]
            }
        ],
        "animations": [{
            "name": "idle",
            "samplers": [{ "input": anim_t, "interpolation": "LINEAR", "output": anim_rot }],
            "channels": [{ "sampler": 0, "target": { "node": 1, "path": "rotation" } }]
        }],
        "bufferViews": b.buffer_views,
        "accessors": b.accessors,
        "buffers": [{ "byteLength": b.bin.len() }]
    });

    (root, b.bin)
}
