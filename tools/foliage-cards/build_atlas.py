#!/usr/bin/env python3
"""
build_atlas.py — Automated botanical sprig segmentation, alpha matting, RGB bleed,
tangent-space normal & ARM synthesis, and 2048x2048 atlas packing from G18 cutout sheets.

Also synthesizes a seamless 512x512 Scots pine / woody coastal bark PBR set
(bark_diff.webp, bark_nor.webp, bark_arm.webp) for opaque trunks and stems.

Deterministic across runs: fixed sort order, exact math, no wall-clock metadata.
"""
from __future__ import annotations

import argparse
import json
import math
from dataclasses import dataclass
from pathlib import Path
from typing import Dict, List, Tuple

import cv2
import numpy as np
from PIL import Image
from scipy.ndimage import distance_transform_edt, gaussian_filter

DEFAULT_G18_DIR = Path("/home/antigravity/SAAF1/worktrees/gemini-photos/photos/G18")
DEFAULT_OUT_DIR = Path(__file__).resolve().parent / "atlas"

ATLAS_SIZE = 2048
BLEED_PAD_PX = 18  # >= 16 px margin between sprites -> >= 18 px bleed guarantee

# Species definitions matching G18/README.md (50 specimens total)
SPECIES_CONFIG = [
    ("grass", "grass.jpg", 8, 2, 0.90),
    ("marram", "marram.jpg", 6, 2, 1.00),
    ("heather", "heather.jpg", 6, 2, 0.98),
    ("gorse", "gorse.jpg", 6, 2, 1.04),
    ("pine", "pine.jpg", 6, 2, 1.12),       # Hero tree boughs get extra texel density
    ("bracken", "bracken.jpg", 6, 2, 1.04),
    ("kelp", "kelp.jpg", 6, 2, 0.96),
    ("ivy_moss", "ivy_moss.jpg", 6, 2, 0.96),
]

# Per-species botanical shading & normal-synthesis parameters
# (macro_dome_radius, macro_weight, micro_weight, normal_strength, base_rough, rough_span)
SPECIES_PBR = {
    "grass":    (5.0,  0.35, 0.65, 1.85, 0.54, 0.24),
    "marram":   (4.5,  0.35, 0.65, 1.95, 0.56, 0.24),
    "heather":  (5.5,  0.40, 0.60, 2.25, 0.76, 0.14),
    "gorse":    (6.0,  0.38, 0.62, 2.40, 0.56, 0.24),
    "pine":     (5.0,  0.36, 0.64, 2.35, 0.54, 0.28),
    "bracken":  (7.5,  0.48, 0.52, 2.20, 0.68, 0.18),
    "kelp":     (14.0, 0.58, 0.42, 2.55, 0.22, 0.16),  # Wet glossy seaweed
    "ivy_moss": (14.0, 0.55, 0.45, 2.45, 0.58, 0.34),
}


@dataclass
class SprigData:
    sprig_id: str
    species: str
    index: int
    variant: str
    src_file: str
    src_bbox: Tuple[int, int, int, int]
    rgba: np.ndarray        # H x W x 4 uint8 (with de-contaminated fringe)
    normal: np.ndarray      # H x W x 3 uint8 (OpenGL +Y)
    arm: np.ndarray         # H x W x 3 uint8 (R=AO, G=Roughness, B=0)
    pivot_x_norm: float     # [0, 1] stem root X within sprig bbox
    pivot_y_norm: float     # [0, 1] stem root Y from bottom (near 0)
    priority_scale: float
    opaque_coverage: float


def classify_variant(species: str, idx: int, rgb: np.ndarray, alpha: np.ndarray) -> str:
    """Deterministic botanical subtype tag used by 3D plant builders."""
    mask = alpha > 140
    if not np.any(mask):
        return "default"
    r = rgb[mask, 0].astype(np.float32)
    g = rgb[mask, 1].astype(np.float32)
    b = rgb[mask, 2].astype(np.float32)

    if species == "grass":
        # Wide tufts vs narrow single-blade pairs
        h, w = alpha.shape
        return "tuft" if (w / max(h, 1)) > 0.50 else "blade"
    if species == "marram":
        return f"tussock_{idx}"
    if species == "heather":
        # Flowering heather has lilac/pink petals (higher B & R relative to G)
        lilac_frac = float(np.mean((b > 95) & (r > 95) & ((r + b) > 1.85 * g)))
        return "flowering" if lilac_frac > 0.04 else "olive"
    if species == "gorse":
        # Flowering gorse has bright golden-yellow petals (high R & G, low B)
        yellow_frac = float(np.mean((r > 155) & (g > 115) & (b < 75) & ((r - b) > 95)))
        return "flowering" if yellow_frac > 0.035 else "spiny"
    if species == "pine":
        # Classify fuller green boughs vs sparser twiggy/russet boughs
        green_frac = float(np.mean((g > r * 1.03) & (g > 55)))
        return "lush" if green_frac > 0.36 else "weathered"
    if species == "bracken":
        # Green -> ochre -> autumn rust progression (matches G18 6 fronds)
        # Green fronds have G > R; ochre fronds have high G/R ratio (~0.68..0.85); rust has lower G/R (<0.68)
        mean_r = float(np.mean(r))
        mean_g = float(np.mean(g))
        if mean_g >= mean_r * 0.96:
            return "green"
        if mean_g >= mean_r * 0.67:
            return "ochre"
        return "rust"
    if species == "kelp":
        h, w = alpha.shape
        return "bladderwrack" if (w / max(h, 1)) > 0.65 else "frond"
    if species == "ivy_moss":
        # Row 0 (indices 0,1,2) = ivy creepers; Row 1 (indices 3,4,5) = moss cushions
        return "ivy" if idx < 3 else "moss"
    return "default"


def compute_alpha_and_decontaminate(
    rgb: np.ndarray,
    comp_region_mask: np.ndarray,
) -> Tuple[np.ndarray, np.ndarray]:
    """
    Build a clean, soft-edged botanical alpha matte on pure #000000 black,
    protect dark woody stems from holes, and remove black background halo
    contamination from anti-aliased fringe pixels.
    """
    rgb_f = rgb.astype(np.float32)
    mx = rgb_f.max(axis=2)
    mn = rgb_f.min(axis=2)
    chroma = mx - mn
    # Combine max-channel luminance and chromatic signal so dark brownish/green
    # woody stems stay solid while pure black (#000000 +/- JPEG noise <= 7) is 0.
    signal = np.maximum(mx, 1.35 * chroma)

    lo, hi = 8.0, 24.0
    alpha_f = np.clip((signal - lo) / (hi - lo), 0.0, 1.0)
    # Constrain to this sprig's connected territory (dilated generously so tips aren't clipped)
    dil_kernel = cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (11, 11))
    territory = cv2.dilate(comp_region_mask.astype(np.uint8), dil_kernel)
    alpha_f *= territory.astype(np.float32)

    # Protect tiny dark bark crevices strictly inside solid stems (3x3 closing)
    solid = (alpha_f >= 0.72).astype(np.uint8)
    close_k = cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (3, 3))
    closed_solid = cv2.morphologyEx(solid, cv2.MORPH_CLOSE, close_k)
    pinhole = (closed_solid > 0) & (solid == 0) & (mx >= 6.0)
    alpha_f = np.where(pinhole, np.maximum(alpha_f, 0.88), alpha_f)

    # Gentle anti-aliased edge smoothing (0.45 px) preserving needle sharpness
    alpha_smooth = gaussian_filter(alpha_f, sigma=0.4)
    # Keep solid core untouched, soften only the 1-2px transition band
    edge_band = (alpha_f > 0.01) & (alpha_f < 0.96)
    alpha_f = np.where(edge_band, np.clip(alpha_smooth, 0.0, 1.0), alpha_f)
    alpha_f = np.where(alpha_f < 0.03, 0.0, alpha_f)

    # Nearest-solid-foreground Voronoi color map for black-fringe decontamination
    solid_core = alpha_f >= 0.78
    if not np.any(solid_core):
        solid_core = alpha_f >= 0.35
    _, indices = distance_transform_edt(~solid_core, return_indices=True)
    nearest_rgb = rgb_f[indices[0], indices[1]]

    # On black background, observed pixel C_obs = alpha * C_true.
    # For semi-transparent edge pixels (0 < alpha < 0.88), un-premultiply gently
    # and blend toward nearest solid leaf/stem color so ZERO black halo survives!
    decontam = rgb_f.copy()
    fringe = (alpha_f > 0.0) & (alpha_f < 0.88)
    if np.any(fringe):
        a = alpha_f[fringe, None]
        unpremult = np.clip(rgb_f[fringe] / np.maximum(a, 0.32), 0.0, 255.0)
        # Weight toward nearest solid color as alpha drops (prevents amplifying JPEG noise)
        w_unp = np.clip((a - 0.35) / 0.53, 0.0, 1.0)
        # Never allow fringe pixel to be darker than 75% of nearest solid leaf color
        blended = w_unp * unpremult + (1.0 - w_unp) * nearest_rgb[fringe]
        decontam[fringe] = np.maximum(blended, 0.78 * nearest_rgb[fringe])

    # Transparent pixels (alpha == 0) already get exact nearest-solid RGB here
    zero_mask = alpha_f <= 0.0
    decontam[zero_mask] = nearest_rgb[zero_mask]

    alpha_u8 = np.clip(np.round(alpha_f * 255.0), 0, 255).astype(np.uint8)
    rgb_u8 = np.clip(np.round(decontam), 0, 255).astype(np.uint8)
    rgba = np.dstack([rgb_u8, alpha_u8])
    return rgba, alpha_f


def synthesize_botanical_normal_and_arm(
    rgb: np.ndarray,
    alpha_f: np.ndarray,
    species: str,
    variant: str,
) -> Tuple[np.ndarray, np.ndarray]:
    """
    Generate genuine botanical OpenGL (+Y) tangent-space normal map and ARM map
    (R=AO, G=Roughness, B=0 Metallic) combining macro cross-section dome curvature
    (via distance transform) and multi-scale micro relief (veins, needle ridges,
    gorse spines, kelp air bladders, moss dome tufts).
    """
    dome_r, w_macro, w_micro, strength, base_rough, rough_span = SPECIES_PBR[species]
    if species == "ivy_moss":
        if variant == "moss":
            dome_r, w_macro, w_micro, strength, base_rough, rough_span = (
                22.0, 0.62, 0.38, 2.75, 0.84, 0.12
            )
        else:
            dome_r, w_macro, w_micro, strength, base_rough, rough_span = (
                10.0, 0.48, 0.52, 2.25, 0.42, 0.16
            )

    # 1) Macro cross-section curvature from distance to silhouette edge
    fg = alpha_f >= 0.45
    dist = distance_transform_edt(fg).astype(np.float32)
    norm_d = np.clip(dist / dome_r, 0.0, 1.0)
    # Hemispherical pillow profile sqrt(1 - (1 - d)^2), smoothed cleanly
    h_macro = np.sqrt(np.clip(1.0 - (1.0 - norm_d) ** 2, 0.0, 1.0))
    h_macro = gaussian_filter(h_macro, sigma=1.15)

    # 2) Micro botanical height from edge-preserving denoised luminance
    # Use decontaminated RGB so silhouette edge doesn't create false cliff gradient!
    rgb_u8 = rgb[:, :, :3].astype(np.uint8)
    denoised = cv2.bilateralFilter(rgb_u8, d=5, sigmaColor=22, sigmaSpace=3.0).astype(np.float32)
    luma = (0.2126 * denoised[:, :, 0] + 0.7152 * denoised[:, :, 1] + 0.0722 * denoised[:, :, 2]) / 255.0

    # Local high-pass + mid-pass detail (captures veins, spines, needle ridges, kelp bladders)
    luma_low = gaussian_filter(luma, sigma=7.5)
    luma_mid = gaussian_filter(luma, sigma=1.6)
    luma_fine = gaussian_filter(luma, sigma=0.7)
    h_micro = 0.65 * (luma_mid - luma_low) + 0.35 * (luma_fine - luma_mid)
    # Normalize micro range cleanly
    if np.any(fg):
        p95 = float(np.percentile(np.abs(h_micro[fg]), 95)) + 1e-4
        h_micro = np.clip(h_micro / (2.2 * p95), -0.5, 0.5) + 0.5
    else:
        h_micro = np.full_like(h_macro, 0.5)

    height = w_macro * h_macro + w_micro * h_micro

    # OpenGL +Y tangent-space derivatives:
    # u = +x -> nx = -dH/dx
    # v = -y -> ny = -dH/dv = +dH/dy
    gx = cv2.Sobel(height, cv2.CV_32F, 1, 0, ksize=3) / 4.0
    gy = cv2.Sobel(height, cv2.CV_32F, 0, 1, ksize=3) / 4.0

    nx = -gx * strength
    ny = +gy * strength
    nz = np.ones_like(nx, dtype=np.float32)
    inv_len = 1.0 / np.sqrt(nx * nx + ny * ny + nz * nz + 1e-8)
    nx *= inv_len
    ny *= inv_len
    nz *= inv_len

    # Inside non-fg pixels, nearest-solid bleed happens at atlas level, but initialize cleanly
    nor = np.zeros((rgb.shape[0], rgb.shape[1], 3), dtype=np.uint8)
    nor[:, :, 0] = np.clip(np.round((nx * 0.5 + 0.5) * 255.0), 0, 255).astype(np.uint8)
    nor[:, :, 1] = np.clip(np.round((ny * 0.5 + 0.5) * 255.0), 0, 255).astype(np.uint8)
    nor[:, :, 2] = np.clip(np.round((nz * 0.5 + 0.5) * 255.0), 128, 255).astype(np.uint8)

    # 3) ARM map: R=AO, G=Roughness, B=0 (Metallic)
    # AO: brighter on tips/exposed surfaces, darker in deep crevices
    luma_rel = np.clip(0.60 + 0.70 * luma, 0.52, 1.0)
    cavity_ao = np.clip(0.75 + 0.25 * h_micro, 0.58, 1.0)
    ao = np.clip(0.55 * luma_rel + 0.45 * cavity_ao, 0.50, 1.0)

    # Species-calibrated roughness: dry straw / woody stems rougher; wet kelp & glossy petals smoother
    r_ch = denoised[:, :, 0] / 255.0
    g_ch = denoised[:, :, 1] / 255.0
    b_ch = denoised[:, :, 2] / 255.0
    dry_brown = np.clip((r_ch - g_ch) * 2.2 + 0.35, 0.0, 1.0)
    rough = np.clip(base_rough + rough_span * (0.55 * dry_brown + 0.45 * (1.0 - luma)), 0.14, 0.96)
    if species == "gorse":
        # Bright yellow petals slightly smoother than woody spines
        petal = (r_ch > 0.60) & (g_ch > 0.45) & (b_ch < 0.30)
        rough = np.where(petal, np.clip(rough - 0.14, 0.35, 0.60), rough)
    elif species == "kelp":
        # Specular wet highlights on bladderwrack vesicles
        rough = np.clip(base_rough + 0.16 * (1.0 - h_macro), 0.14, 0.42)

    arm = np.zeros((rgb.shape[0], rgb.shape[1], 3), dtype=np.uint8)
    arm[:, :, 0] = np.clip(np.round(ao * 255.0), 0, 255).astype(np.uint8)
    arm[:, :, 1] = np.clip(np.round(rough * 255.0), 0, 255).astype(np.uint8)
    arm[:, :, 2] = 0  # Strictly dielectric (metallic = 0)
    return nor, arm


def detect_root_pivot(alpha_u8: np.ndarray) -> Tuple[float, float]:
    """Find stem base horizontal centroid in bottom 10% of the sprig alpha mask."""
    h, w = alpha_u8.shape
    ys, xs = np.where(alpha_u8 >= 96)
    if len(ys) == 0:
        return 0.5, 0.02
    y_max = int(ys.max())
    y_min = int(ys.min())
    band_top = max(y_min, y_max - max(6, int(0.09 * (y_max - y_min + 1))))
    root_sel = ys >= band_top
    pivot_x = float(np.median(xs[root_sel])) / max(w - 1, 1)
    # Normalized from bottom edge (0 = bottom, 1 = top)
    pivot_y_from_bottom = float((h - 1) - y_max) / max(h - 1, 1)
    return round(float(np.clip(pivot_x, 0.08, 0.92)), 4), round(float(np.clip(pivot_y_from_bottom, 0.0, 0.15)), 4)


def extract_sheet_sprigs(
    g18_dir: Path,
    species: str,
    filename: str,
    expected_count: int,
    rows: int,
    priority_scale: float,
) -> List[SprigData]:
    """Segment a single G18 sheet into its individual botanical sprigs."""
    path = g18_dir / filename
    if not path.exists():
        raise FileNotFoundError(f"Missing G18 cutout sheet: {path}")
    bgr = cv2.imread(str(path), cv2.IMREAD_COLOR)
    if bgr is None:
        raise ValueError(f"Failed to decode image: {path}")
    rgb = cv2.cvtColor(bgr, cv2.COLOR_BGR2RGB)
    h, w = rgb.shape[:2]

    mx = rgb.max(axis=2)
    mask = (mx > 12).astype(np.uint8)
    kernel = cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (9, 9))
    closed = cv2.morphologyEx(mask, cv2.MORPH_CLOSE, kernel)

    num_labels, labels, stats, _ = cv2.connectedComponentsWithStats(closed, connectivity=8)
    comps = []
    for lbl in range(1, num_labels):
        area = int(stats[lbl, cv2.CC_STAT_AREA])
        if area < 1500:
            continue
        x = int(stats[lbl, cv2.CC_STAT_LEFT])
        y = int(stats[lbl, cv2.CC_STAT_TOP])
        cw = int(stats[lbl, cv2.CC_STAT_WIDTH])
        ch = int(stats[lbl, cv2.CC_STAT_HEIGHT])
        cy = y + ch * 0.5
        row_idx = int(cy * rows // h)
        comps.append((row_idx, x, lbl, x, y, cw, ch))

    if len(comps) != expected_count:
        raise RuntimeError(
            f"{filename}: expected {expected_count} separated sprigs, found {len(comps)}"
        )

    # Sort deterministically: top row left->right, then bottom row left->right
    comps.sort(key=lambda t: (t[0], t[1]))

    results: List[SprigData] = []
    margin = 4
    for idx, (_, _, lbl, x, y, cw, ch) in enumerate(comps):
        x0 = max(0, x - margin)
        y0 = max(0, y - margin)
        x1 = min(w, x + cw + margin)
        y1 = min(h, y + ch + margin)

        crop_rgb = rgb[y0:y1, x0:x1]
        comp_mask = (labels[y0:y1, x0:x1] == lbl)

        rgba, alpha_f = compute_alpha_and_decontaminate(crop_rgb, comp_mask)

        # Tight crop around non-zero alpha with 2px safety margin
        ys, xs = np.where(rgba[:, :, 3] > 0)
        if len(ys) == 0:
            raise RuntimeError(f"{species}_{idx}: empty alpha after segmentation")
        ty0 = max(0, int(ys.min()) - 2)
        ty1 = min(rgba.shape[0], int(ys.max()) + 3)
        tx0 = max(0, int(xs.min()) - 2)
        tx1 = min(rgba.shape[1], int(xs.max()) + 3)

        rgba = rgba[ty0:ty1, tx0:tx1]
        alpha_f = alpha_f[ty0:ty1, tx0:tx1]

        variant = classify_variant(species, idx, rgba[:, :, :3], rgba[:, :, 3])
        nor, arm = synthesize_botanical_normal_and_arm(rgba[:, :, :3], alpha_f, species, variant)
        px_norm, py_norm = detect_root_pivot(rgba[:, :, 3])
        opaque_cov = float(np.mean(rgba[:, :, 3] >= 128))

        results.append(
            SprigData(
                sprig_id=f"{species}_{idx:02d}",
                species=species,
                index=idx,
                variant=variant,
                src_file=filename,
                src_bbox=(x0 + tx0, y0 + ty0, tx1 - tx0, ty1 - ty0),
                rgba=rgba,
                normal=nor,
                arm=arm,
                pivot_x_norm=px_norm,
                pivot_y_norm=py_norm,
                priority_scale=priority_scale,
                opaque_coverage=round(opaque_cov, 4),
            )
        )
    return results


def try_pack_shelves(
    items: List[Tuple[str, int, int]],
    atlas_size: int,
    pad: int,
) -> Dict[str, Tuple[int, int, int, int]] | None:
    """
    Deterministic Guillotine / MaxRects-style best-short-side-fit packer.
    Every placed rect gets `pad` clear pixels on all sides (no overlap,
    and at least `pad` pixels between outer edge and atlas border so RGB bleed
    never wraps or clips).
    """
    # Place largest-height, then largest-width first for tight packing
    ordered = sorted(items, key=lambda t: (-t[2], -t[1], t[0]))
    free_rects: List[Tuple[int, int, int, int]] = [
        (pad, pad, atlas_size - 2 * pad, atlas_size - 2 * pad)
    ]
    placements: Dict[str, Tuple[int, int, int, int]] = {}

    for item_id, iw, ih in ordered:
        rw = iw + pad
        rh = ih + pad
        best_idx = -1
        best_score = (10**9, 10**9)
        for i, (fx, fy, fw, fh) in enumerate(free_rects):
            if iw <= fw and ih <= fh:
                short_rem = min(fw - iw, fh - ih)
                long_rem = max(fw - iw, fh - ih)
                score = (short_rem, long_rem)
                if score < best_score:
                    best_score = score
                    best_idx = i
        if best_idx < 0:
            return None

        fx, fy, fw, fh = free_rects.pop(best_idx)
        placements[item_id] = (fx, fy, iw, ih)

        # Split remaining space (guillotine split minimizing fragmentation)
        right_w = fw - rw
        bottom_h = fh - rh
        if right_w > 0 and bottom_h > 0:
            if right_w < bottom_h:
                # Horizontal split
                free_rects.append((fx + rw, fy, right_w, min(rh, fh)))
                free_rects.append((fx, fy + rh, fw, bottom_h))
            else:
                # Vertical split
                free_rects.append((fx + rw, fy, right_w, fh))
                free_rects.append((fx, fy + rh, min(rw, fw), bottom_h))
        elif right_w > 0:
            free_rects.append((fx + rw, fy, right_w, fh))
        elif bottom_h > 0:
            free_rects.append((fx, fy + rh, fw, bottom_h))

    return placements


def pack_atlas(
    sprigs: List[SprigData],
    atlas_size: int = ATLAS_SIZE,
    pad: int = BLEED_PAD_PX,
) -> Tuple[np.ndarray, np.ndarray, np.ndarray, dict]:
    """
    Binary-search maximum scale that fits all 50 sprigs into ONE 2048x2048 sheet
    with >= pad px separation, composite alpha/RGB/normal/ARM, and apply full-atlas
    Voronoi RGB bleed (>= 16 px outward into transparent pixels) so mipmaps and
    alpha-testing NEVER produce dark black halos!
    """
    lo, hi = 0.25, 1.35
    best_scale = lo
    best_layout = None

    for _ in range(28):
        mid = 0.5 * (lo + hi)
        items = []
        for s in sprigs:
            sh, sw = s.rgba.shape[:2]
            sc = mid * s.priority_scale
            nw = max(16, int(round(sw * sc)))
            nh = max(16, int(round(sh * sc)))
            items.append((s.sprig_id, nw, nh))
        layout = try_pack_shelves(items, atlas_size, pad)
        if layout is not None:
            best_scale = mid
            best_layout = layout
            lo = mid
        else:
            hi = mid

    if best_layout is None:
        raise RuntimeError("Failed to pack all 50 sprigs into 2048x2048 atlas")

    diff_rgb = np.zeros((atlas_size, atlas_size, 3), dtype=np.uint8)
    diff_a = np.zeros((atlas_size, atlas_size), dtype=np.uint8)
    nor_atlas = np.zeros((atlas_size, atlas_size, 3), dtype=np.uint8)
    nor_atlas[:, :] = (128, 128, 255)
    arm_atlas = np.zeros((atlas_size, atlas_size, 3), dtype=np.uint8)
    arm_atlas[:, :, 0] = 220
    arm_atlas[:, :, 1] = 160
    arm_atlas[:, :, 2] = 0

    # Track solid foreground pixels across entire atlas for exact Voronoi bleed
    solid_fg = np.zeros((atlas_size, atlas_size), dtype=bool)
    records = []

    for s in sprigs:
        x, y, nw, nh = best_layout[s.sprig_id]
        # Resize RGB (already decontaminated!), Alpha, Normal, ARM with AREA/LANCZOS
        interp = cv2.INTER_AREA if nw < s.rgba.shape[1] else cv2.INTER_CUBIC
        res_rgb = cv2.resize(s.rgba[:, :, :3], (nw, nh), interpolation=interp)
        res_a = cv2.resize(s.rgba[:, :, 3], (nw, nh), interpolation=interp)
        res_nor = cv2.resize(s.normal, (nw, nh), interpolation=interp)
        res_arm = cv2.resize(s.arm, (nw, nh), interpolation=interp)

        # Re-normalize normal map after resize so every vector stays unit length
        nf = (res_nor.astype(np.float32) / 255.0) * 2.0 - 1.0
        nlen = np.sqrt(np.sum(nf * nf, axis=2, keepdims=True) + 1e-8)
        nf = nf / nlen
        res_nor = np.clip(np.round((nf * 0.5 + 0.5) * 255.0), 0, 255).astype(np.uint8)
        res_arm[:, :, 2] = 0  # Guarantee metallic = 0

        diff_rgb[y:y + nh, x:x + nw] = res_rgb
        diff_a[y:y + nh, x:x + nw] = res_a
        nor_atlas[y:y + nh, x:x + nw] = res_nor
        arm_atlas[y:y + nh, x:x + nw] = res_arm
        solid_fg[y:y + nh, x:x + nw] = (res_a >= 190) & (res_rgb.max(axis=2) >= 24)

        # UV coordinates in glTF/OpenGL bottom-left origin (v=0 bottom, v=1 top)
        # Inset by 0.5 px for UV clamp safety
        u0 = (x + 0.5) / atlas_size
        u1 = (x + nw - 0.5) / atlas_size
        v_top = 1.0 - (y + 0.5) / atlas_size
        v_bot = 1.0 - (y + nh - 0.5) / atlas_size

        pivot_u = u0 + s.pivot_x_norm * (u1 - u0)
        pivot_v = v_bot + s.pivot_y_norm * (v_top - v_bot)

        records.append({
            "id": s.sprig_id,
            "species": s.species,
            "index": s.index,
            "variant": s.variant,
            "source": s.src_file,
            "pixel_rect": [x, y, nw, nh],
            "uv_rect": [round(u0, 6), round(v_bot, 6), round(u1, 6), round(v_top, 6)],
            "pivot_x_norm": s.pivot_x_norm,
            "pivot_y_norm": s.pivot_y_norm,
            "pivot_uv": [round(pivot_u, 6), round(pivot_v, 6)],
            "aspect": round(nw / max(nh, 1), 4),
            "opaque_coverage": s.opaque_coverage,
        })

    # Full-atlas Euclidean Voronoi RGB/Normal/ARM color bleed outward from every solid
    # foliage pixel across ALL transparent pixels! This guarantees >= 18px (actually
    # infinite Voronoi territory!) bleed with ZERO black background anywhere in RGB!
    dist_outside, idx = distance_transform_edt(~solid_fg, return_indices=True)
    bled_rgb = diff_rgb[idx[0], idx[1]].astype(np.float32)
    bled_nor = nor_atlas[idx[0], idx[1]].astype(np.float32)
    bled_arm = arm_atlas[idx[0], idx[1]].astype(np.float32)

    # Smooth far-bled pixels slightly (> 4 px outside edge) for ultra-clean mipmaps
    # without softening the 0..4 px immediate edge bleed
    far_rgb = gaussian_filter(bled_rgb, sigma=(2.0, 2.0, 0))
    far_w = np.clip((dist_outside - 3.0) / 8.0, 0.0, 1.0)[:, :, None]
    final_bled_rgb = bled_rgb * (1.0 - far_w) + far_rgb * far_w

    # Keep exact original RGB on solid foreground, smooth transition on fringe,
    # pure bled RGB on transparent exterior
    alpha_norm = diff_a.astype(np.float32) / 255.0
    keep_orig = np.clip((alpha_norm - 0.55) / 0.35, 0.0, 1.0)[:, :, None]
    out_rgb = diff_rgb.astype(np.float32) * keep_orig + final_bled_rgb * (1.0 - keep_orig)
    out_rgb_u8 = np.clip(np.round(out_rgb), 0, 255).astype(np.uint8)

    # Normal bleed: keep exact normals inside fg, bleed nearby normals outward then
    # relax smoothly toward flat (128,128,255) beyond 14 px
    flat_n = np.array([128.0, 128.0, 255.0], dtype=np.float32)
    relax = np.clip((dist_outside - 10.0) / 14.0, 0.0, 1.0)[:, :, None]
    bled_nor_relaxed = bled_nor * (1.0 - relax) + flat_n * relax
    fg_mask_3 = (diff_a >= 96)[:, :, None]
    out_nor = np.where(fg_mask_3, nor_atlas.astype(np.float32), bled_nor_relaxed)
    # Re-normalize final normal map
    nf = (out_nor / 255.0) * 2.0 - 1.0
    nlen = np.sqrt(np.sum(nf * nf, axis=2, keepdims=True) + 1e-8)
    nf /= nlen
    out_nor_u8 = np.clip(np.round((nf * 0.5 + 0.5) * 255.0), 0, 255).astype(np.uint8)

    out_arm = np.where(fg_mask_3, arm_atlas.astype(np.float32), bled_arm)
    # Quantize ARM lightly (8-unit step ~3% precision) so lossless WebP stays lean (~450 KB)
    # while guaranteeing Metallic (B) == 0 EXACTLY everywhere!
    out_arm_u8 = (np.clip(np.round(out_arm / 8.0) * 8.0, 0, 255)).astype(np.uint8)
    out_arm_u8[:, :, 2] = 0

    diff_rgba = np.dstack([out_rgb_u8, diff_a])

    # Compute packing stats + coverage-preserving mipmap pyramid stats (1x -> 1/16)
    import mip_alpha as _mip_alpha

    packed_area = sum(r["pixel_rect"][2] * r["pixel_rect"][3] for r in records)
    atlas_meta = {
        "schema": "foliage-cards-atlas/v1",
        "atlas_size": [atlas_size, atlas_size],
        "bleed_padding_px": pad,
        "base_pack_scale": round(best_scale, 5),
        "rect_utilization": round(packed_area / float(atlas_size * atlas_size), 4),
        "opaque_pixel_fraction": round(float(np.mean(diff_a >= 128)), 4),
        "normal_convention": "OpenGL +Y",
        "target_view_distance_m": 3.0,
        "textures": {
            "diff": "foliage_diff.webp",
            "nor": "foliage_nor.webp",
            "arm": "foliage_arm.webp",
        },
        "sprig_count": len(records),
        "species_counts": {sp: sum(1 for r in records if r["species"] == sp) for sp, *_ in SPECIES_CONFIG},
        "sprigs": records,
    }
    p_mips, p_stats = _mip_alpha.build_coverage_preserving_mips(
        diff_rgba, atlas_meta=atlas_meta, levels=5, cutoff=0.50, preserve_coverage=True
    )
    n_mips, n_stats = _mip_alpha.build_coverage_preserving_mips(
        diff_rgba, atlas_meta=atlas_meta, levels=5, cutoff=0.50, preserve_coverage=False
    )
    atlas_meta["mip_coverage"] = {
        "cutoff": 0.50,
        "preserved_levels": p_stats,
        "preserved_per_species": _mip_alpha.measure_per_species_mip_coverage(p_mips, atlas_meta, 0.50),
        "naive_box_levels": n_stats,
        "naive_box_per_species": _mip_alpha.measure_per_species_mip_coverage(n_mips, atlas_meta, 0.50),
    }
    return diff_rgba, out_nor_u8, out_arm_u8, atlas_meta


def _tileable_fbm(size: int, freq_x: int, freq_y: int, octaves: int, seed: int) -> np.ndarray:
    """Deterministic periodic value noise (seamless on [0, size) x [0, size))."""
    rng = np.random.default_rng(seed)
    acc = np.zeros((size, size), dtype=np.float32)
    amp = 1.0
    amp_sum = 0.0
    fx, fy = freq_x, freq_y
    yy, xx = np.mgrid[0:size, 0:size].astype(np.float32) / size

    for _ in range(octaves):
        grid = rng.random((fy, fx), dtype=np.float32)
        u = xx * fx
        v = yy * fy
        x0 = np.floor(u).astype(np.int32) % fx
        y0 = np.floor(v).astype(np.int32) % fy
        x1 = (x0 + 1) % fx
        y1 = (y0 + 1) % fy
        tx = u - np.floor(u)
        ty = v - np.floor(v)
        sx = tx * tx * (3.0 - 2.0 * tx)
        sy = ty * ty * (3.0 - 2.0 * ty)
        c00 = grid[y0, x0]
        c10 = grid[y0, x1]
        c01 = grid[y1, x0]
        c11 = grid[y1, x1]
        val = (c00 * (1 - sx) + c10 * sx) * (1 - sy) + (c01 * (1 - sx) + c11 * sx) * sy
        acc += val * amp
        amp_sum += amp
        amp *= 0.52
        fx *= 2
        fy *= 2
    return acc / amp_sum


def _sample_periodic(field: np.ndarray, u: np.ndarray, v: np.ndarray) -> np.ndarray:
    """Bilinear periodic lookup on a [0,1)^2 field."""
    h, w = field.shape
    x = (u % 1.0) * w
    y = (v % 1.0) * h
    x0 = np.floor(x).astype(np.int32) % w
    y0 = np.floor(y).astype(np.int32) % h
    x1 = (x0 + 1) % w
    y1 = (y0 + 1) % h
    tx = x - np.floor(x)
    ty = y - np.floor(y)
    return (
        (field[y0, x0] * (1 - tx) + field[y0, x1] * tx) * (1 - ty)
        + (field[y1, x0] * (1 - tx) + field[y1, x1] * tx) * ty
    )


def synthesize_pine_bark(size: int = 512) -> Tuple[np.ndarray, np.ndarray, np.ndarray]:
    """
    Generate a photo-real seamless 512x512 coastal Scots pine bark PBR texture set:
    strongly domain-warped deep vertical bark fissures, rugged broken longitudinal
    bark ridges, fine fibrous wood grain, muted weathered grey-brown & warm umber
    bark plates, and subtle coastal lichen.
    """
    yy, xx = np.mgrid[0:size, 0:size].astype(np.float32) / size

    # Multi-scale domain warp for organic, gnarled bark fissures
    wx = (_tileable_fbm(size, 6, 4, 4, seed=421) - 0.5) * 0.14
    wy = (_tileable_fbm(size, 6, 4, 4, seed=422) - 0.5) * 0.08
    u_w = (xx + wx) % 1.0
    v_w = (yy + wy) % 1.0

    # Primary deep ridged furrows (sharp valleys from |f - 0.5|)
    base_furrow = _sample_periodic(_tileable_fbm(size, 18, 4, 5, seed=423), u_w, v_w)
    furrow1 = np.power(np.clip(np.abs(base_furrow - 0.5) * 2.15, 0.0, 1.0), 0.52)

    # Secondary staggered vertical bark plates & flaking breaks
    base_furrow2 = _sample_periodic(_tileable_fbm(size, 32, 7, 4, seed=424), u_w, (v_w + 0.37) % 1.0)
    furrow2 = np.power(np.clip(np.abs(base_furrow2 - 0.5) * 2.1, 0.0, 1.0), 0.62)

    # Horizontal bark scale fractures (breaks vertical ridges into Scots pine plates)
    h_crack = _sample_periodic(_tileable_fbm(size, 8, 22, 4, seed=425), u_w, v_w)
    h_notch = np.clip(np.abs(h_crack - 0.5) * 3.8, 0.0, 1.0)

    # Fine vertical fibrous bark grain & micro roughness grit
    fibers = _sample_periodic(_tileable_fbm(size, 96, 18, 4, seed=426), xx + wx * 0.3, yy)
    grit = _tileable_fbm(size, 128, 128, 3, seed=427)
    warmth = _tileable_fbm(size, 5, 4, 4, seed=428)
    lichen = _tileable_fbm(size, 10, 10, 4, seed=429)

    # Combine ridges, horizontal scale breaks, and fibrous grain into crisp bark height
    macro_h = np.minimum(furrow1, 0.25 + 0.75 * furrow2) * (0.62 + 0.38 * h_notch)
    height = np.clip(0.68 * macro_h + 0.20 * fibers + 0.12 * grit, 0.0, 1.0)

    # Realistic northern Scots pine bark color ramp (natural muted weathered tones):
    # dark espresso crevices -> weathered grey-umber -> subtle warm cinnamon-brown under-bark
    crevice_col = np.array([26.0, 21.0, 18.0], dtype=np.float32)
    umber_col = np.array([76.0, 62.0, 50.0], dtype=np.float32)
    silver_col = np.array([98.0, 89.0, 78.0], dtype=np.float32)
    rust_col = np.array([112.0, 70.0, 48.0], dtype=np.float32)
    lichen_col = np.array([124.0, 134.0, 108.0], dtype=np.float32)

    t_ridge = np.clip((macro_h - 0.14) / 0.62, 0.0, 1.0)[:, :, None]
    t_rust = np.clip((warmth - 0.42) * 2.2, 0.0, 1.0)[:, :, None] * np.clip((macro_h - 0.20) * 2.0, 0.0, 1.0)[:, :, None]
    t_silver = np.clip((macro_h - 0.64) / 0.32, 0.0, 1.0)[:, :, None]

    base_col = crevice_col * (1.0 - t_ridge) + umber_col * t_ridge
    base_col = base_col * (1.0 - 0.48 * t_rust) + rust_col * (0.48 * t_rust)
    base_col = base_col * (1.0 - 0.38 * t_silver) + silver_col * (0.38 * t_silver)
    base_col *= (0.78 + 0.42 * fibers[:, :, None]) * (0.90 + 0.20 * grit[:, :, None])

    lichen_mask = np.clip((lichen - 0.71) * 7.0, 0.0, 1.0) * np.clip((macro_h - 0.52) * 3.0, 0.0, 1.0)
    base_col = base_col * (1.0 - 0.45 * lichen_mask[:, :, None]) + lichen_col * (0.45 * lichen_mask[:, :, None])
    diff_u8 = np.clip(np.round(base_col), 0, 255).astype(np.uint8)

    # Periodic central differences for 100% seamless OpenGL +Y normal map
    dx = (np.roll(height, -1, axis=1) - np.roll(height, 1, axis=1)) * 0.5
    dy = (np.roll(height, -1, axis=0) - np.roll(height, 1, axis=0)) * 0.5
    strength = 12.0
    nx = -dx * strength
    ny = +dy * strength
    nz = np.ones_like(nx)
    inv = 1.0 / np.sqrt(nx * nx + ny * ny + nz * nz + 1e-8)
    nor_u8 = np.zeros((size, size, 3), dtype=np.uint8)
    nor_u8[:, :, 0] = np.clip(np.round((nx * inv * 0.5 + 0.5) * 255.0), 0, 255).astype(np.uint8)
    nor_u8[:, :, 1] = np.clip(np.round((ny * inv * 0.5 + 0.5) * 255.0), 0, 255).astype(np.uint8)
    nor_u8[:, :, 2] = np.clip(np.round((nz * inv * 0.5 + 0.5) * 255.0), 128, 255).astype(np.uint8)

    # ARM: deep fissure AO, high bark roughness (0.80 - 0.96), metallic = 0 exactly
    ao = np.clip(0.30 + 0.70 * macro_h, 0.25, 1.0)
    rough = np.clip(0.95 - 0.12 * macro_h + 0.05 * grit, 0.78, 0.96)
    arm_u8 = np.zeros((size, size, 3), dtype=np.uint8)
    arm_u8[:, :, 0] = (np.clip(np.round(ao * 255.0 / 8.0) * 8.0, 0, 255)).astype(np.uint8)
    arm_u8[:, :, 1] = (np.clip(np.round(rough * 255.0 / 8.0) * 8.0, 0, 255)).astype(np.uint8)
    arm_u8[:, :, 2] = 0
    return diff_u8, nor_u8, arm_u8


def build_all(g18_dir: Path, out_dir: Path) -> dict:
    out_dir.mkdir(parents=True, exist_ok=True)
    all_sprigs: List[SprigData] = []
    for species, filename, count, rows, prio in SPECIES_CONFIG:
        sprigs = extract_sheet_sprigs(g18_dir, species, filename, count, rows, prio)
        all_sprigs.extend(sprigs)
        variants = {}
        for s in sprigs:
            variants[s.variant] = variants.get(s.variant, 0) + 1
        print(f"  {species:9s}: {len(sprigs):2d} sprigs extracted -> {variants}")

    diff_rgba, nor_rgb, arm_rgb, meta = pack_atlas(all_sprigs, ATLAS_SIZE, BLEED_PAD_PX)

    # Save WebP with exact=True so libwebp NEVER zeros RGB under transparent pixels!
    Image.fromarray(diff_rgba, mode="RGBA").save(
        out_dir / "foliage_diff.webp",
        format="WEBP",
        quality=90,
        alpha_quality=96,
        exact=True,
        method=6,
    )
    Image.fromarray(nor_rgb, mode="RGB").save(
        out_dir / "foliage_nor.webp",
        format="WEBP",
        quality=92,
        method=6,
    )
    # Lossless ARM guarantees Metallic (B) == 0 with zero YUV chroma bleed
    Image.fromarray(arm_rgb, mode="RGB").save(
        out_dir / "foliage_arm.webp",
        format="WEBP",
        lossless=True,
        method=6,
    )

    # Save seamless pine/woody bark PBR maps
    bark_diff, bark_nor, bark_arm = synthesize_pine_bark(512)
    Image.fromarray(bark_diff, mode="RGB").save(
        out_dir / "bark_diff.webp", format="WEBP", quality=92, method=6
    )
    Image.fromarray(bark_nor, mode="RGB").save(
        out_dir / "bark_nor.webp", format="WEBP", quality=92, method=6
    )
    Image.fromarray(bark_arm, mode="RGB").save(
        out_dir / "bark_arm.webp", format="WEBP", lossless=True, method=6
    )

    with open(out_dir / "foliage.atlas.json", "w", encoding="utf-8") as f:
        json.dump(meta, f, indent=2, sort_keys=False)
        f.write("\n")

    print(
        f"Packed {meta['sprig_count']} sprigs into {ATLAS_SIZE}x{ATLAS_SIZE} "
        f"(scale={meta['base_pack_scale']:.3f}, util={meta['rect_utilization']*100:.1f}%, "
        f"opaque={meta['opaque_pixel_fraction']*100:.1f}%)"
    )
    return meta


def main() -> None:
    ap = argparse.ArgumentParser(description="Build G18 botanical foliage card atlas")
    ap.add_argument("--g18-dir", type=Path, default=DEFAULT_G18_DIR)
    ap.add_argument("--out-dir", type=Path, default=DEFAULT_OUT_DIR)
    args = ap.parse_args()
    build_all(args.g18_dir, args.out_dir)


if __name__ == "__main__":
    main()
