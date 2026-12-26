//! Pure safe Rust GLB v2 binary parser, glTF 2.0 JSON schema, and bounds-checked typed accessor readers.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// GLB magic header bytes `"glTF"` (`0x46546C67` little-endian).
pub const GLB_MAGIC: u32 = 0x4654_6C67;
/// GLB JSON chunk type `"JSON"` (`0x4E4F534A` little-endian).
pub const CHUNK_JSON: u32 = 0x4E4F_534A;
/// GLB binary chunk type `"BIN\0"` (`0x004E4942` little-endian).
pub const CHUNK_BIN: u32 = 0x004E_4942;

/// glTF component type constants (glTF 2.0 specification §3.6.2.2).
pub const COMP_I8: u32 = 5120;
pub const COMP_U8: u32 = 5121;
pub const COMP_I16: u32 = 5122;
pub const COMP_U16: u32 = 5123;
pub const COMP_U32: u32 = 5125;
pub const COMP_F32: u32 = 5126;

/// Structural parsing error from the binary GLB container.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GlbError {
    pub code: String,
    pub message: String,
}

impl GlbError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self { code: code.into(), message: message.into() }
    }
}

/// Parsed GLB v2 container holding the glTF JSON document and optional BIN chunk.
#[derive(Clone, Debug)]
pub struct GlbDocument {
    pub root: GltfRoot,
    pub bin: Vec<u8>,
    /// Structural warnings found while parsing chunks (e.g., extra chunks or trailing padding bytes).
    pub container_notes: Vec<GlbError>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GltfRoot {
    #[serde(default)]
    pub asset: AssetInfo,
    #[serde(default)]
    pub scenes: Vec<Scene>,
    #[serde(default)]
    pub nodes: Vec<Node>,
    #[serde(default)]
    pub meshes: Vec<Mesh>,
    #[serde(default)]
    pub skins: Vec<Skin>,
    #[serde(default)]
    pub animations: Vec<Animation>,
    #[serde(default)]
    pub materials: Vec<Material>,
    #[serde(default)]
    pub textures: Vec<Texture>,
    #[serde(default)]
    pub images: Vec<Image>,
    #[serde(default)]
    pub accessors: Vec<Accessor>,
    #[serde(default)]
    pub buffer_views: Vec<BufferView>,
    #[serde(default)]
    pub buffers: Vec<Buffer>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetInfo {
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub generator: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Scene {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub nodes: Vec<usize>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Node {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub children: Vec<usize>,
    #[serde(default)]
    pub mesh: Option<usize>,
    #[serde(default)]
    pub skin: Option<usize>,
    #[serde(default)]
    pub weights: Option<Vec<f64>>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Mesh {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub primitives: Vec<Primitive>,
    #[serde(default)]
    pub weights: Vec<f64>,
    #[serde(default)]
    pub extras: Option<Value>,
}

impl Mesh {
    /// Extracts `mesh.extras.targetNames` if present as a JSON array of strings.
    pub fn target_names(&self) -> Option<Vec<String>> {
        let arr = self.extras.as_ref()?.get("targetNames")?.as_array()?;
        Some(arr.iter().map(|v| v.as_str().unwrap_or("").to_string()).collect())
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Primitive {
    #[serde(default)]
    pub attributes: BTreeMap<String, usize>,
    #[serde(default)]
    pub indices: Option<usize>,
    #[serde(default)]
    pub material: Option<usize>,
    /// glTF primitive topology mode (default `4` = `TRIANGLES`).
    #[serde(default = "default_mode")]
    pub mode: u32,
    #[serde(default)]
    pub targets: Vec<BTreeMap<String, usize>>,
}

fn default_mode() -> u32 {
    4
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Skin {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub inverse_bind_matrices: Option<usize>,
    #[serde(default)]
    pub skeleton: Option<usize>,
    #[serde(default)]
    pub joints: Vec<usize>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Animation {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub channels: Vec<AnimationChannel>,
    #[serde(default)]
    pub samplers: Vec<AnimationSampler>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnimationChannel {
    pub sampler: usize,
    pub target: AnimationTarget,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnimationTarget {
    #[serde(default)]
    pub node: Option<usize>,
    pub path: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnimationSampler {
    pub input: usize,
    #[serde(default = "default_interpolation")]
    pub interpolation: String,
    pub output: usize,
}

fn default_interpolation() -> String {
    "LINEAR".to_string()
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Material {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub pbr_metallic_roughness: Option<PbrMetallicRoughness>,
    #[serde(default)]
    pub normal_texture: Option<TextureRef>,
    #[serde(default)]
    pub occlusion_texture: Option<TextureRef>,
    #[serde(default)]
    pub emissive_texture: Option<TextureRef>,
}

impl Material {
    pub fn references_any_texture(&self) -> bool {
        let pbr_tex = self.pbr_metallic_roughness.as_ref().is_some_and(|p| {
            p.base_color_texture.is_some() || p.metallic_roughness_texture.is_some()
        });
        pbr_tex
            || self.normal_texture.is_some()
            || self.occlusion_texture.is_some()
            || self.emissive_texture.is_some()
    }

    pub fn references_normal_map(&self) -> bool {
        self.normal_texture.is_some()
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PbrMetallicRoughness {
    #[serde(default)]
    pub base_color_texture: Option<TextureRef>,
    #[serde(default)]
    pub metallic_roughness_texture: Option<TextureRef>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextureRef {
    pub index: usize,
    #[serde(default)]
    pub tex_coord: usize,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Texture {
    #[serde(default)]
    pub source: Option<usize>,
    #[serde(default)]
    pub extensions: Option<Value>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Image {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub uri: Option<String>,
    #[serde(default)]
    pub mime_type: Option<String>,
    #[serde(default)]
    pub buffer_view: Option<usize>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Accessor {
    #[serde(default)]
    pub buffer_view: Option<usize>,
    #[serde(default)]
    pub byte_offset: usize,
    pub component_type: u32,
    #[serde(default)]
    pub normalized: bool,
    pub count: usize,
    #[serde(rename = "type")]
    pub accessor_type: String,
    #[serde(default)]
    pub sparse: Option<AccessorSparse>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccessorSparse {
    pub count: usize,
    pub indices: AccessorSparseIndices,
    pub values: AccessorSparseValues,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccessorSparseIndices {
    pub buffer_view: usize,
    #[serde(default)]
    pub byte_offset: usize,
    pub component_type: u32,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccessorSparseValues {
    pub buffer_view: usize,
    #[serde(default)]
    pub byte_offset: usize,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BufferView {
    pub buffer: usize,
    #[serde(default)]
    pub byte_offset: usize,
    pub byte_length: usize,
    #[serde(default)]
    pub byte_stride: Option<usize>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Buffer {
    pub byte_length: usize,
    #[serde(default)]
    pub uri: Option<String>,
}

/// Returns byte size of a single glTF component type, or `None` if unknown.
pub fn component_byte_size(component_type: u32) -> Option<usize> {
    match component_type {
        COMP_I8 | COMP_U8 => Some(1),
        COMP_I16 | COMP_U16 => Some(2),
        COMP_U32 | COMP_F32 => Some(4),
        _ => None,
    }
}

/// Returns number of scalar components per element for a glTF accessor type string.
pub fn type_component_count(accessor_type: &str) -> Option<usize> {
    match accessor_type {
        "SCALAR" => Some(1),
        "VEC2" => Some(2),
        "VEC3" => Some(3),
        "VEC4" | "MAT2" => Some(4),
        "MAT3" => Some(9),
        "MAT4" => Some(16),
        _ => None,
    }
}

/// Parses a binary GLB v2 container with strict header, chunk-alignment, and JSON validation.
pub fn parse_glb(bytes: &[u8]) -> Result<GlbDocument, Vec<GlbError>> {
    let mut errors = Vec::new();
    let mut notes = Vec::new();

    if bytes.len() < 12 {
        return Err(vec![GlbError::new(
            "glb-truncated-header",
            format!("GLB file is only {} bytes (need at least 12-byte header)", bytes.len()),
        )]);
    }

    let magic = read_u32_le(bytes, 0);
    let version = read_u32_le(bytes, 4);
    let declared_len = read_u32_le(bytes, 8) as usize;

    if magic != GLB_MAGIC {
        errors.push(GlbError::new(
            "glb-bad-magic",
            format!("GLB magic is 0x{magic:08X}, expected 0x{GLB_MAGIC:08X} (\"glTF\")"),
        ));
    }
    if version != 2 {
        errors.push(GlbError::new(
            "glb-bad-version",
            format!("GLB version is {version}, expected 2"),
        ));
    }
    if declared_len != bytes.len() {
        errors.push(GlbError::new(
            "glb-length-mismatch",
            format!("GLB header declares length {declared_len}, actual file is {} bytes", bytes.len()),
        ));
    }
    if !bytes.len().is_multiple_of(4) {
        errors.push(GlbError::new(
            "glb-unaligned-file",
            format!("GLB file length {} is not 4-byte aligned", bytes.len()),
        ));
    }
    if !errors.is_empty() {
        return Err(errors);
    }

    let mut offset = 12usize;
    let mut json_slice: Option<&[u8]> = None;
    let mut bin_slice: Option<&[u8]> = None;
    let mut chunk_idx = 0usize;

    while offset < bytes.len() {
        if offset + 8 > bytes.len() {
            errors.push(GlbError::new(
                "glb-truncated-chunk-header",
                format!("chunk {chunk_idx} header truncated at byte offset {offset}"),
            ));
            break;
        }
        let chunk_len = read_u32_le(bytes, offset) as usize;
        let chunk_type = read_u32_le(bytes, offset + 4);
        offset += 8;

        if !chunk_len.is_multiple_of(4) {
            errors.push(GlbError::new(
                "glb-unaligned-chunk",
                format!("chunk {chunk_idx} (type 0x{chunk_type:08X}) length {chunk_len} is not 4-byte aligned"),
            ));
        }
        if offset.checked_add(chunk_len).is_none_or(|end| end > bytes.len()) {
            errors.push(GlbError::new(
                "glb-chunk-out-of-bounds",
                format!("chunk {chunk_idx} length {chunk_len} at offset {offset} exceeds file length {}", bytes.len()),
            ));
            break;
        }
        let data = &bytes[offset..offset + chunk_len];
        offset += chunk_len;

        if chunk_idx == 0 {
            if chunk_type != CHUNK_JSON {
                errors.push(GlbError::new(
                    "glb-first-chunk-not-json",
                    format!("first GLB chunk type is 0x{chunk_type:08X}, expected JSON (0x{CHUNK_JSON:08X})"),
                ));
            } else {
                json_slice = Some(data);
            }
        } else if chunk_type == CHUNK_BIN {
            if bin_slice.is_some() {
                notes.push(GlbError::new("glb-duplicate-bin", "GLB contains multiple BIN chunks"));
            } else {
                bin_slice = Some(data);
            }
        }
        chunk_idx += 1;
    }

    let Some(json_bytes) = json_slice else {
        if errors.is_empty() {
            errors.push(GlbError::new("glb-missing-json", "GLB contains no JSON chunk"));
        }
        return Err(errors);
    };
    if !errors.is_empty() {
        return Err(errors);
    }

    let root: GltfRoot = serde_json::from_slice(json_bytes).map_err(|e| {
        vec![GlbError::new("glb-invalid-json", format!("failed to parse glTF JSON chunk: {e}"))]
    })?;

    Ok(GlbDocument { root, bin: bin_slice.unwrap_or(&[]).to_vec(), container_notes: notes })
}

impl GlbDocument {
    /// Reads all elements of accessor `acc_idx` as flat `f64` scalar values (`count * num_components`),
    /// honoring `byteOffset`, `byteStride`, normalized integer decoding, and sparse overrides.
    pub fn read_accessor_f64(&self, acc_idx: usize) -> Result<Vec<f64>, GlbError> {
        let acc = self
            .root
            .accessors
            .get(acc_idx)
            .ok_or_else(|| GlbError::new("accessor-out-of-range", format!("accessor {acc_idx} does not exist")))?;
        let comp_size = component_byte_size(acc.component_type).ok_or_else(|| {
            GlbError::new("accessor-bad-component", format!("accessor {acc_idx} unknown componentType {}", acc.component_type))
        })?;
        let comps = type_component_count(&acc.accessor_type).ok_or_else(|| {
            GlbError::new("accessor-bad-type", format!("accessor {acc_idx} unknown type `{}`", acc.accessor_type))
        })?;
        let elem_bytes = comp_size * comps;
        let total_scalars = acc.count.checked_mul(comps).ok_or_else(|| {
            GlbError::new("accessor-overflow", format!("accessor {acc_idx} count overflows"))
        })?;

        let mut values = vec![0.0f64; total_scalars];

        if let Some(bv_idx) = acc.buffer_view {
            let bv = self.root.buffer_views.get(bv_idx).ok_or_else(|| {
                GlbError::new("bufferview-out-of-range", format!("accessor {acc_idx} references missing bufferView {bv_idx}"))
            })?;
            let stride = bv.byte_stride.unwrap_or(elem_bytes);
            if stride < elem_bytes {
                return Err(GlbError::new(
                    "bufferview-bad-stride",
                    format!("accessor {acc_idx} bufferView {bv_idx} stride {stride} < element size {elem_bytes}"),
                ));
            }
            let base = bv.byte_offset.checked_add(acc.byte_offset).ok_or_else(|| {
                GlbError::new("accessor-offset-overflow", format!("accessor {acc_idx} byte offset overflow"))
            })?;
            if acc.count > 0 {
                let last_end = base
                    .checked_add((acc.count - 1).saturating_mul(stride))
                    .and_then(|v| v.checked_add(elem_bytes))
                    .ok_or_else(|| GlbError::new("accessor-bounds", format!("accessor {acc_idx} range overflow")))?;
                let bv_end = bv.byte_offset.saturating_add(bv.byte_length);
                if last_end > bv_end || last_end > self.bin.len() {
                    return Err(GlbError::new(
                        "accessor-out-of-bounds",
                        format!(
                            "accessor {acc_idx} reads up to byte {last_end}, exceeding bufferView end {bv_end} / BIN len {}",
                            self.bin.len()
                        ),
                    ));
                }
            }
            for item in 0..acc.count {
                let item_off = base + item * stride;
                for c in 0..comps {
                    let off = item_off + c * comp_size;
                    values[item * comps + c] = decode_scalar_f64(&self.bin, off, acc.component_type, acc.normalized);
                }
            }
        }

        // Apply sparse overrides if present (glTF 2.0 §3.6.2.3).
        if let Some(sparse) = &acc.sparse {
            let idx_bv = self.root.buffer_views.get(sparse.indices.buffer_view).ok_or_else(|| {
                GlbError::new("sparse-bad-indices-bv", format!("accessor {acc_idx} sparse indices bufferView out of range"))
            })?;
            let val_bv = self.root.buffer_views.get(sparse.values.buffer_view).ok_or_else(|| {
                GlbError::new("sparse-bad-values-bv", format!("accessor {acc_idx} sparse values bufferView out of range"))
            })?;
            let idx_comp_size = component_byte_size(sparse.indices.component_type).ok_or_else(|| {
                GlbError::new("sparse-bad-index-type", format!("accessor {acc_idx} sparse unknown index componentType"))
            })?;
            let idx_base = idx_bv.byte_offset + sparse.indices.byte_offset;
            let val_base = val_bv.byte_offset + sparse.values.byte_offset;
            if idx_base + sparse.count * idx_comp_size > self.bin.len()
                || val_base + sparse.count * elem_bytes > self.bin.len()
            {
                return Err(GlbError::new(
                    "sparse-out-of-bounds",
                    format!("accessor {acc_idx} sparse data exceeds BIN buffer"),
                ));
            }
            for k in 0..sparse.count {
                let target_idx = decode_uint(&self.bin, idx_base + k * idx_comp_size, sparse.indices.component_type)
                    .ok_or_else(|| GlbError::new("sparse-bad-index", format!("accessor {acc_idx} invalid sparse index type")))?
                    as usize;
                if target_idx >= acc.count {
                    return Err(GlbError::new(
                        "sparse-index-oob",
                        format!("accessor {acc_idx} sparse index {target_idx} >= count {}", acc.count),
                    ));
                }
                for c in 0..comps {
                    let off = val_base + k * elem_bytes + c * comp_size;
                    values[target_idx * comps + c] =
                        decode_scalar_f64(&self.bin, off, acc.component_type, acc.normalized);
                }
            }
        }

        Ok(values)
    }

    /// Reads an unsigned integer index or joint accessor (`U8`, `U16`, or `U32`).
    pub fn read_accessor_u32(&self, acc_idx: usize) -> Result<Vec<u32>, GlbError> {
        let acc = self
            .root
            .accessors
            .get(acc_idx)
            .ok_or_else(|| GlbError::new("accessor-out-of-range", format!("accessor {acc_idx} does not exist")))?;
        let comp_size = component_byte_size(acc.component_type).ok_or_else(|| {
            GlbError::new("accessor-bad-component", format!("accessor {acc_idx} unknown componentType"))
        })?;
        let comps = type_component_count(&acc.accessor_type).ok_or_else(|| {
            GlbError::new("accessor-bad-type", format!("accessor {acc_idx} unknown type"))
        })?;
        let elem_bytes = comp_size * comps;
        let bv_idx = acc.buffer_view.ok_or_else(|| {
            GlbError::new("accessor-missing-bv", format!("integer accessor {acc_idx} has no bufferView"))
        })?;
        let bv = self.root.buffer_views.get(bv_idx).ok_or_else(|| {
            GlbError::new("bufferview-out-of-range", format!("accessor {acc_idx} missing bufferView {bv_idx}"))
        })?;
        let stride = bv.byte_stride.unwrap_or(elem_bytes);
        if stride < elem_bytes {
            return Err(GlbError::new(
                "bufferview-bad-stride",
                format!("accessor {acc_idx} stride {stride} < element size {elem_bytes}"),
            ));
        }
        let base = bv.byte_offset.saturating_add(acc.byte_offset);
        if acc.count > 0 {
            let last_end = base + (acc.count - 1) * stride + elem_bytes;
            let bv_end = bv.byte_offset + bv.byte_length;
            if last_end > bv_end || last_end > self.bin.len() {
                return Err(GlbError::new(
                    "accessor-out-of-bounds",
                    format!("accessor {acc_idx} reads past end of bufferView/BIN"),
                ));
            }
        }

        let mut out = Vec::with_capacity(acc.count * comps);
        for item in 0..acc.count {
            let item_off = base + item * stride;
            for c in 0..comps {
                let off = item_off + c * comp_size;
                let v = decode_uint(&self.bin, off, acc.component_type).ok_or_else(|| {
                    GlbError::new(
                        "accessor-non-uint",
                        format!("accessor {acc_idx} componentType {} is not unsigned integer", acc.component_type),
                    )
                })?;
                out.push(v);
            }
        }
        Ok(out)
    }
}

fn read_u32_le(bytes: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]])
}

fn decode_uint(bytes: &[u8], off: usize, comp: u32) -> Option<u32> {
    match comp {
        COMP_U8 => Some(u32::from(bytes[off])),
        COMP_U16 => Some(u32::from(u16::from_le_bytes([bytes[off], bytes[off + 1]]))),
        COMP_U32 => Some(read_u32_le(bytes, off)),
        _ => None,
    }
}

fn decode_scalar_f64(bytes: &[u8], off: usize, comp: u32, normalized: bool) -> f64 {
    match comp {
        COMP_F32 => f64::from(f32::from_le_bytes([bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]])),
        COMP_U8 => {
            let v = f64::from(bytes[off]);
            if normalized { v / 255.0 } else { v }
        }
        COMP_I8 => {
            let v = f64::from(bytes[off] as i8);
            if normalized { (v / 127.0).max(-1.0) } else { v }
        }
        COMP_U16 => {
            let v = f64::from(u16::from_le_bytes([bytes[off], bytes[off + 1]]));
            if normalized { v / 65535.0 } else { v }
        }
        COMP_I16 => {
            let v = f64::from(i16::from_le_bytes([bytes[off], bytes[off + 1]]));
            if normalized { (v / 32767.0).max(-1.0) } else { v }
        }
        COMP_U32 => f64::from(read_u32_le(bytes, off)),
        _ => f64::NAN,
    }
}
