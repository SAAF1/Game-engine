//! Pure-Rust binary header parsers for KTX2, PNG, JPEG, WebP, WAV, and shared surface specs.

use crate::config::BudgetError;
use serde::{Deserialize, Serialize};
use std::path::Path;

const KTX2_MAGIC: [u8; 12] = [0xAB, 0x4B, 0x54, 0x58, 0x20, 0x32, 0x30, 0xBB, 0x0D, 0x0A, 0x1A, 0x0A];
const PNG_MAGIC: [u8; 8] = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];

/// Supported image/texture container formats.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TextureFormatKind {
    Ktx2,
    Png,
    Jpeg,
    Webp,
}

/// GPU block/pixel layout decoded from a KTX2 `vkFormat` or uncompressed raster header.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PixelLayout {
    pub format_name: &'static str,
    pub block_w: u32,
    pub block_h: u32,
    pub bytes_per_block: u32,
    pub gpu_compressed: bool,
}

impl PixelLayout {
    /// Map Vulkan `VkFormat` integer from KTX2 header to exact GPU footprint layout.
    pub fn from_vk_format(vk_format: u32) -> Self {
        match vk_format {
            // Uncompressed single/multi-channel integer formats
            9 => Self { format_name: "R8_UNORM", block_w: 1, block_h: 1, bytes_per_block: 1, gpu_compressed: false },
            16 => Self { format_name: "R8G8_UNORM", block_w: 1, block_h: 1, bytes_per_block: 2, gpu_compressed: false },
            23 => Self { format_name: "R8G8B8_UNORM", block_w: 1, block_h: 1, bytes_per_block: 4, gpu_compressed: false },
            37 => Self { format_name: "R8G8B8A8_UNORM", block_w: 1, block_h: 1, bytes_per_block: 4, gpu_compressed: false },
            43 => Self { format_name: "R8G8B8A8_SRGB", block_w: 1, block_h: 1, bytes_per_block: 4, gpu_compressed: false },
            44 => Self { format_name: "B8G8R8A8_UNORM", block_w: 1, block_h: 1, bytes_per_block: 4, gpu_compressed: false },
            50 => Self { format_name: "B8G8R8A8_SRGB", block_w: 1, block_h: 1, bytes_per_block: 4, gpu_compressed: false },
            97 => Self { format_name: "R16G16B16A16_SFLOAT", block_w: 1, block_h: 1, bytes_per_block: 8, gpu_compressed: false },
            109 => Self { format_name: "R32G32B32A32_SFLOAT", block_w: 1, block_h: 1, bytes_per_block: 16, gpu_compressed: false },
            // BCn GPU block-compressed formats (4x4 blocks)
            131..=134 => Self { format_name: "BC1", block_w: 4, block_h: 4, bytes_per_block: 8, gpu_compressed: true },
            135 | 136 => Self { format_name: "BC2", block_w: 4, block_h: 4, bytes_per_block: 16, gpu_compressed: true },
            137 | 138 => Self { format_name: "BC3", block_w: 4, block_h: 4, bytes_per_block: 16, gpu_compressed: true },
            139 | 140 => Self { format_name: "BC4", block_w: 4, block_h: 4, bytes_per_block: 8, gpu_compressed: true },
            141 | 142 => Self { format_name: "BC5", block_w: 4, block_h: 4, bytes_per_block: 16, gpu_compressed: true },
            143 | 144 => Self { format_name: "BC6H", block_w: 4, block_h: 4, bytes_per_block: 16, gpu_compressed: true },
            145 => Self { format_name: "BC7_UNORM", block_w: 4, block_h: 4, bytes_per_block: 16, gpu_compressed: true },
            146 => Self { format_name: "BC7_SRGB", block_w: 4, block_h: 4, bytes_per_block: 16, gpu_compressed: true },
            // ASTC GPU block-compressed formats
            157 => Self { format_name: "ASTC_4x4_UNORM", block_w: 4, block_h: 4, bytes_per_block: 16, gpu_compressed: true },
            158 => Self { format_name: "ASTC_4x4_SRGB", block_w: 4, block_h: 4, bytes_per_block: 16, gpu_compressed: true },
            161 | 162 => Self { format_name: "ASTC_5x5", block_w: 5, block_h: 5, bytes_per_block: 16, gpu_compressed: true },
            165 | 166 => Self { format_name: "ASTC_6x6", block_w: 6, block_h: 6, bytes_per_block: 16, gpu_compressed: true },
            171 | 172 => Self { format_name: "ASTC_8x8", block_w: 8, block_h: 8, bytes_per_block: 16, gpu_compressed: true },
            // Basis Universal UASTC / ETC1S (vkFormat == 0) -> transcodes to 4x4 16-byte BC7/ASTC4x4 on GPU
            0 => Self { format_name: "BASIS_UASTC_4x4", block_w: 4, block_h: 4, bytes_per_block: 16, gpu_compressed: true },
            _ => Self { format_name: "UNKNOWN_RGBA8", block_w: 1, block_h: 1, bytes_per_block: 4, gpu_compressed: false },
        }
    }

    pub const fn rgba8() -> Self {
        Self { format_name: "RGBA8", block_w: 1, block_h: 1, bytes_per_block: 4, gpu_compressed: false }
    }
}

/// Decoded texture footprint metadata (disk bytes + GPU VRAM bytes across mip chain).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextureInfo {
    pub path: String,
    pub kind: TextureFormatKind,
    pub width: u32,
    pub height: u32,
    pub depth: u32,
    pub layers: u32,
    pub faces: u32,
    pub mip_levels: u32,
    pub expected_full_mips: u32,
    pub vk_format: Option<u32>,
    pub format_name: String,
    pub gpu_compressed: bool,
    pub disk_bytes: u64,
    pub gpu_vram_bytes: u64,
    pub uncompressed_rgba8_vram_bytes: u64,
}

/// Decoded WAV audio footprint metadata.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WavInfo {
    pub path: String,
    pub channels: u16,
    pub sample_rate: u32,
    pub bits_per_sample: u16,
    pub data_bytes: u64,
    pub disk_bytes: u64,
    pub duration_secs: f64,
}

/// Estimated VRAM footprint for one shared surface in `assets/surfaces/*.surface.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SurfaceLibraryEntry {
    pub name: String,
    pub texture_size: u32,
    pub map_count: u32,
    pub cooked_vram_bytes: u64,
    pub uncompressed_vram_bytes: u64,
}

/// Full mip-chain level count for a `w × h` image (`floor(log2(max(w, h))) + 1`).
pub fn full_mip_count(w: u32, h: u32) -> u32 {
    let m = w.max(h).max(1);
    32 - m.leading_zeros()
}

/// Computes exact GPU memory bytes across `levels` mip levels for a given block layout.
pub fn compute_mip_chain_bytes(
    width: u32,
    height: u32,
    depth: u32,
    layers: u32,
    faces: u32,
    levels: u32,
    layout: PixelLayout,
) -> u64 {
    let n_levels = levels.max(1);
    let slices = u64::from(layers.max(1)) * u64::from(faces.max(1));
    let mut total = 0u64;
    let mut lw = width.max(1);
    let mut lh = height.max(1);
    let mut ld = depth.max(1);
    let bw = u64::from(layout.block_w.max(1));
    let bh = u64::from(layout.block_h.max(1));
    let bpb = u64::from(layout.bytes_per_block);

    for _ in 0..n_levels {
        let bx = u64::from(lw).div_ceil(bw);
        let by = u64::from(lh).div_ceil(bh);
        total = total.saturating_add(bx * by * u64::from(ld) * bpb * slices);
        if lw == 1 && lh == 1 && ld == 1 {
            break;
        }
        lw = (lw / 2).max(1);
        lh = (lh / 2).max(1);
        ld = (ld / 2).max(1);
    }
    total
}

fn read_u32_le(bytes: &[u8], off: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(off..off + 4)?.try_into().ok()?))
}

fn read_u32_be(bytes: &[u8], off: usize) -> Option<u32> {
    Some(u32::from_be_bytes(bytes.get(off..off + 4)?.try_into().ok()?))
}

fn read_u16_le(bytes: &[u8], off: usize) -> Option<u16> {
    Some(u16::from_le_bytes(bytes.get(off..off + 2)?.try_into().ok()?))
}

fn read_u16_be(bytes: &[u8], off: usize) -> Option<u16> {
    Some(u16::from_be_bytes(bytes.get(off..off + 2)?.try_into().ok()?))
}

/// Parse a binary KTX2 header from bytes.
pub fn parse_ktx2_bytes(path_label: &str, bytes: &[u8]) -> Result<TextureInfo, BudgetError> {
    if bytes.len() < 80 || bytes[..12] != KTX2_MAGIC {
        return Err(BudgetError::InvalidMedia {
            path: path_label.to_owned(),
            reason: "not a valid KTX2 header (< 80 bytes or bad magic)".to_owned(),
        });
    }
    let vk_format = read_u32_le(bytes, 12).unwrap_or(0);
    let width = read_u32_le(bytes, 20).unwrap_or(0);
    let height = read_u32_le(bytes, 24).unwrap_or(0);
    let depth = read_u32_le(bytes, 28).unwrap_or(0).max(1);
    let layers = read_u32_le(bytes, 32).unwrap_or(0).max(1);
    let faces = read_u32_le(bytes, 36).unwrap_or(0).max(1);
    let raw_levels = read_u32_le(bytes, 40).unwrap_or(0);
    let mip_levels = raw_levels.max(1);
    if width == 0 || height == 0 {
        return Err(BudgetError::InvalidMedia {
            path: path_label.to_owned(),
            reason: format!("KTX2 has zero dimensions ({width}x{height})"),
        });
    }
    let layout = PixelLayout::from_vk_format(vk_format);
    let expected_full_mips = full_mip_count(width, height);
    let gpu_vram_bytes = compute_mip_chain_bytes(width, height, depth, layers, faces, mip_levels, layout);
    let uncompressed_rgba8_vram_bytes =
        compute_mip_chain_bytes(width, height, depth, layers, faces, mip_levels, PixelLayout::rgba8());

    Ok(TextureInfo {
        path: path_label.to_owned(),
        kind: TextureFormatKind::Ktx2,
        width,
        height,
        depth,
        layers,
        faces,
        mip_levels,
        expected_full_mips,
        vk_format: Some(vk_format),
        format_name: layout.format_name.to_owned(),
        gpu_compressed: layout.gpu_compressed,
        disk_bytes: bytes.len() as u64,
        gpu_vram_bytes,
        uncompressed_rgba8_vram_bytes,
    })
}

/// Parse PNG IHDR dimensions and uncompressed RGBA8 GPU VRAM footprint.
pub fn parse_png_bytes(path_label: &str, bytes: &[u8]) -> Result<TextureInfo, BudgetError> {
    if bytes.len() < 33 || bytes[..8] != PNG_MAGIC || &bytes[12..16] != b"IHDR" {
        return Err(BudgetError::InvalidMedia {
            path: path_label.to_owned(),
            reason: "not a valid PNG IHDR header".to_owned(),
        });
    }
    let width = read_u32_be(bytes, 16).unwrap_or(0);
    let height = read_u32_be(bytes, 20).unwrap_or(0);
    if width == 0 || height == 0 {
        return Err(BudgetError::InvalidMedia {
            path: path_label.to_owned(),
            reason: format!("PNG has zero dimensions ({width}x{height})"),
        });
    }
    let expected_full_mips = full_mip_count(width, height);
    let vram = compute_mip_chain_bytes(width, height, 1, 1, 1, 1, PixelLayout::rgba8());
    Ok(TextureInfo {
        path: path_label.to_owned(),
        kind: TextureFormatKind::Png,
        width,
        height,
        depth: 1,
        layers: 1,
        faces: 1,
        mip_levels: 1,
        expected_full_mips,
        vk_format: None,
        format_name: "PNG_RGBA8".to_owned(),
        gpu_compressed: false,
        disk_bytes: bytes.len() as u64,
        gpu_vram_bytes: vram,
        uncompressed_rgba8_vram_bytes: vram,
    })
}

/// Parse JPEG SOF0..SOF3 dimensions and uncompressed GPU VRAM footprint.
pub fn parse_jpeg_bytes(path_label: &str, bytes: &[u8]) -> Result<TextureInfo, BudgetError> {
    if bytes.len() < 4 || bytes[0] != 0xFF || bytes[1] != 0xD8 {
        return Err(BudgetError::InvalidMedia {
            path: path_label.to_owned(),
            reason: "not a valid JPEG SOI header".to_owned(),
        });
    }
    let mut pos = 2usize;
    while pos + 4 <= bytes.len() {
        while pos < bytes.len() && bytes[pos] != 0xFF {
            pos += 1;
        }
        while pos < bytes.len() && bytes[pos] == 0xFF {
            pos += 1;
        }
        if pos >= bytes.len() {
            break;
        }
        let marker = bytes[pos];
        pos += 1;
        // Standalone markers with no length payload.
        if marker == 0x01 || (0xD0..=0xD9).contains(&marker) {
            if marker == 0xD9 {
                break;
            }
            continue;
        }
        let Some(seg_len) = read_u16_be(bytes, pos) else { break };
        if seg_len < 2 || pos + usize::from(seg_len) > bytes.len() {
            break;
        }
        // SOF0, SOF1, SOF2, SOF3 (baseline / progressive / lossless frame headers)
        if matches!(marker, 0xC0 | 0xC1 | 0xC2 | 0xC3) && seg_len >= 9 {
            let height = u32::from(read_u16_be(bytes, pos + 3).unwrap_or(0));
            let width = u32::from(read_u16_be(bytes, pos + 5).unwrap_or(0));
            if width > 0 && height > 0 {
                let expected_full_mips = full_mip_count(width, height);
                let vram = compute_mip_chain_bytes(width, height, 1, 1, 1, 1, PixelLayout::rgba8());
                return Ok(TextureInfo {
                    path: path_label.to_owned(),
                    kind: TextureFormatKind::Jpeg,
                    width,
                    height,
                    depth: 1,
                    layers: 1,
                    faces: 1,
                    mip_levels: 1,
                    expected_full_mips,
                    vk_format: None,
                    format_name: "JPEG_RGBA8".to_owned(),
                    gpu_compressed: false,
                    disk_bytes: bytes.len() as u64,
                    gpu_vram_bytes: vram,
                    uncompressed_rgba8_vram_bytes: vram,
                });
            }
        }
        pos += usize::from(seg_len);
    }
    Err(BudgetError::InvalidMedia {
        path: path_label.to_owned(),
        reason: "JPEG missing SOF dimensions".to_owned(),
    })
}

/// Parse WebP (`VP8 `, `VP8L`, `VP8X`) dimensions and uncompressed GPU VRAM footprint.
pub fn parse_webp_bytes(path_label: &str, bytes: &[u8]) -> Result<TextureInfo, BudgetError> {
    if bytes.len() < 30 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WEBP" {
        return Err(BudgetError::InvalidMedia {
            path: path_label.to_owned(),
            reason: "not a valid RIFF/WEBP header".to_owned(),
        });
    }
    let chunk = &bytes[12..16];
    let (width, height) = if chunk == b"VP8X" {
        let w = 1 + (u32::from(bytes[24]) | (u32::from(bytes[25]) << 8) | (u32::from(bytes[26]) << 16));
        let h = 1 + (u32::from(bytes[27]) | (u32::from(bytes[28]) << 8) | (u32::from(bytes[29]) << 16));
        (w, h)
    } else if chunk == b"VP8 " {
        // Keyframe start code 0x9D 0x01 0x2A at offset 23..26
        if bytes.len() < 30 || bytes[23..26] != [0x9D, 0x01, 0x2A] {
            return Err(BudgetError::InvalidMedia {
                path: path_label.to_owned(),
                reason: "WebP VP8 missing keyframe signature".to_owned(),
            });
        }
        let w = u32::from(read_u16_le(bytes, 26).unwrap_or(0) & 0x3FFF);
        let h = u32::from(read_u16_le(bytes, 28).unwrap_or(0) & 0x3FFF);
        (w, h)
    } else if chunk == b"VP8L" {
        if bytes.len() < 25 || bytes[20] != 0x2F {
            return Err(BudgetError::InvalidMedia {
                path: path_label.to_owned(),
                reason: "WebP VP8L missing signature byte 0x2F".to_owned(),
            });
        }
        let bits = read_u32_le(bytes, 21).unwrap_or(0);
        let w = (bits & 0x3FFF) + 1;
        let h = ((bits >> 14) & 0x3FFF) + 1;
        (w, h)
    } else {
        return Err(BudgetError::InvalidMedia {
            path: path_label.to_owned(),
            reason: format!("unsupported WebP chunk `{}`", String::from_utf8_lossy(chunk)),
        });
    };

    if width == 0 || height == 0 {
        return Err(BudgetError::InvalidMedia {
            path: path_label.to_owned(),
            reason: format!("WebP has zero dimensions ({width}x{height})"),
        });
    }
    let expected_full_mips = full_mip_count(width, height);
    let vram = compute_mip_chain_bytes(width, height, 1, 1, 1, 1, PixelLayout::rgba8());
    Ok(TextureInfo {
        path: path_label.to_owned(),
        kind: TextureFormatKind::Webp,
        width,
        height,
        depth: 1,
        layers: 1,
        faces: 1,
        mip_levels: 1,
        expected_full_mips,
        vk_format: None,
        format_name: "WEBP_RGBA8".to_owned(),
        gpu_compressed: false,
        disk_bytes: bytes.len() as u64,
        gpu_vram_bytes: vram,
        uncompressed_rgba8_vram_bytes: vram,
    })
}

/// Parse a texture blob by sniffing its magic header (supports KTX2, PNG, JPEG, WebP).
pub fn parse_texture_auto(path_label: &str, bytes: &[u8]) -> Result<TextureInfo, BudgetError> {
    if bytes.len() >= 12 && bytes[..12] == KTX2_MAGIC {
        parse_ktx2_bytes(path_label, bytes)
    } else if bytes.len() >= 8 && bytes[..8] == PNG_MAGIC {
        parse_png_bytes(path_label, bytes)
    } else if bytes.len() >= 2 && bytes[0] == 0xFF && bytes[1] == 0xD8 {
        parse_jpeg_bytes(path_label, bytes)
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        parse_webp_bytes(path_label, bytes)
    } else {
        Err(BudgetError::InvalidMedia {
            path: path_label.to_owned(),
            reason: "unrecognized texture magic header".to_owned(),
        })
    }
}

/// Parse a binary RIFF/WAVE header for audio channel/rate/duration/footprint reporting.
pub fn parse_wav_bytes(path_label: &str, bytes: &[u8]) -> Result<WavInfo, BudgetError> {
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err(BudgetError::InvalidMedia {
            path: path_label.to_owned(),
            reason: "not a valid RIFF/WAVE header".to_owned(),
        });
    }
    let mut pos = 12usize;
    let mut channels = 0u16;
    let mut sample_rate = 0u32;
    let mut bits_per_sample = 0u16;
    let mut data_bytes = 0u64;
    let mut found_fmt = false;
    let mut found_data = false;

    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let size = read_u32_le(bytes, pos + 4).unwrap_or(0) as usize;
        pos += 8;
        if pos + size > bytes.len() {
            break;
        }
        if id == b"fmt " && size >= 16 {
            channels = read_u16_le(bytes, pos + 2).unwrap_or(0);
            sample_rate = read_u32_le(bytes, pos + 4).unwrap_or(0);
            bits_per_sample = read_u16_le(bytes, pos + 14).unwrap_or(0);
            found_fmt = true;
        } else if id == b"data" {
            data_bytes = size as u64;
            found_data = true;
        }
        pos += size + (size & 1);
    }
    if !found_fmt || !found_data || channels == 0 || sample_rate == 0 || bits_per_sample == 0 {
        return Err(BudgetError::InvalidMedia {
            path: path_label.to_owned(),
            reason: "WAV missing valid `fmt ` or `data` chunks".to_owned(),
        });
    }
    let bytes_per_sec = f64::from(sample_rate) * f64::from(channels) * (f64::from(bits_per_sample) / 8.0);
    Ok(WavInfo {
        path: path_label.to_owned(),
        channels,
        sample_rate,
        bits_per_sample,
        data_bytes,
        disk_bytes: bytes.len() as u64,
        duration_secs: (data_bytes as f64) / bytes_per_sec.max(1.0),
    })
}

/// Parse an `assets/surfaces/<name>.surface.json` descriptor to estimate cooked GPU surface VRAM.
pub fn parse_surface_json(path: &Path) -> Result<SurfaceLibraryEntry, BudgetError> {
    let text = std::fs::read_to_string(path).map_err(|source| BudgetError::Io {
        path: path.display().to_string(),
        source,
    })?;
    let val: serde_json::Value = serde_json::from_str(&text).map_err(|e| BudgetError::InvalidMedia {
        path: path.display().to_string(),
        reason: e.to_string(),
    })?;
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("unknown")
        .trim_end_matches(".surface.json")
        .to_owned();
    let texture_size = val.get("textureSize").and_then(|v| v.as_u64()).unwrap_or(1024) as u32;
    let mips = full_mip_count(texture_size, texture_size);
    // Each shared surface cooks 3 maps (color, normal, orm) in 16-byte 4x4 BC7/ASTC blocks.
    let bc7 = PixelLayout::from_vk_format(145);
    let per_map_cooked = compute_mip_chain_bytes(texture_size, texture_size, 1, 1, 1, mips, bc7);
    let per_map_uncomp = compute_mip_chain_bytes(texture_size, texture_size, 1, 1, 1, mips, PixelLayout::rgba8());
    Ok(SurfaceLibraryEntry {
        name,
        texture_size,
        map_count: 3,
        cooked_vram_bytes: per_map_cooked * 3,
        uncompressed_vram_bytes: per_map_uncomp * 3,
    })
}
