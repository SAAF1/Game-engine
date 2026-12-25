#!/usr/bin/env python3
"""Generate 2048x1024 hair and beard card atlases from real 3D strands in headless Blender.

Outputs per set (`head`, `beard`, or external `--npz`):
  - `<name>_shade.png`: 2048x1024 RGBA (sRGB greyscale shade in RGB, linear coverage in A)
  - `<name>_data.png`:  2048x1024 RGBA (linear: R=tx*0.5+0.5, G=ty*0.5+0.5, B=root/inter-strand AO, A=strand ID 1..255)

Layout matches `tools/characters/man/hair.py::strand_picture()`:
  - 8 columns (256 px wide each): cols 0-2 dense, 3-4 medium, 5-6 sparse, 7 single hair
  - Roots at top (y = 0), tips toward bottom
  - 4 clear pixels (alpha == 0) at each column's left and right sides
  - Physical scale for cols 0-6: 2.5 mm card width = 256 px (102.4 px/mm)
"""

import argparse
import hashlib
import math
import os
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import bpy
import cv2
import numpy as np
from PIL import Image, ImageDraw, ImageFont
from scipy.interpolate import PchipInterpolator
from scipy.ndimage import distance_transform_edt

KINDS = 8
CARD_WIDTH_M = 0.0025  # 2.5 mm per column
ATLAS_WIDTH_M = CARD_WIDTH_M * KINDS  # 20.0 mm across 8 columns
ATLAS_HEIGHT_M = ATLAS_WIDTH_M * 0.5  # 10.0 mm tall (2:1 aspect -> 2048x1024)
CLEAR_BORDER_PX = 4

# Reference mean alpha coverage (%) of tools/characters/man/hair.py::strand_picture(2048, seed=5)
BASELINE_COVERAGE_PCT = (42.40, 37.30, 38.19, 27.35, 21.53, 13.98, 9.23, 16.91)


def _unit(v: np.ndarray, eps: float = 1e-12) -> np.ndarray:
    n = np.linalg.norm(v, axis=-1, keepdims=True)
    return v / np.maximum(n, eps)


def _to_srgb(c: np.ndarray) -> np.ndarray:
    c = np.clip(c, 0.0, 1.0)
    return np.where(c <= 0.0031308, c * 12.92, 1.055 * np.power(np.maximum(c, 1e-12), 1.0 / 2.4) - 0.055)


def _to_linear(c: np.ndarray) -> np.ndarray:
    c = np.clip(c, 0.0, 1.0)
    return np.where(c <= 0.04045, c / 12.92, np.power((c + 0.055) / 1.055, 2.4))


def _pad_rgb(rgb: np.ndarray, mask: np.ndarray, max_dist_px: int = 16, ramp_px: float = 2.0, bg_fill=(0.6, 0.6, 0.6)) -> np.ndarray:
    """Bleed valid RGB values into transparent neighbors so mipmaps/filtering never pick up black halos,
    while keeping far empty space uniform for clean lossless PNG compression."""
    valid = mask.astype(bool)
    if not np.any(valid):
        out = np.empty_like(rgb)
        out[..., 0], out[..., 1], out[..., 2] = bg_fill
        return out
    dist, indices = distance_transform_edt(~valid, return_indices=True)
    nearest = rgb[indices[0], indices[1]]
    out = np.where(valid[..., None], rgb, nearest)
    if max_dist_px is not None and max_dist_px > 0:
        far = dist > max_dist_px
        fill = np.array(bg_fill, dtype=rgb.dtype)
        if ramp_px > 0:
            w = np.clip((dist - max_dist_px) / float(ramp_px), 0.0, 1.0)[..., None]
            out = np.where(far[..., None], out * (1.0 - w) + fill * w, out)
        else:
            out = np.where(far[..., None], fill, out)
    return out


def _save_rgba_png(arr_u8: np.ndarray, path: Path) -> None:
    """Save 8-bit RGBA PNG losslessly using the smaller of OpenCV and Pillow encoders."""
    import io

    path.parent.mkdir(parents=True, exist_ok=True)
    bgra = cv2.cvtColor(arr_u8, cv2.COLOR_RGBA2BGRA)
    ok, cv_buf = cv2.imencode(".png", bgra, [cv2.IMWRITE_PNG_COMPRESSION, 9])
    pil_buf = io.BytesIO()
    Image.fromarray(arr_u8, mode="RGBA").save(pil_buf, format="PNG", compress_level=6)
    pil_bytes = pil_buf.getvalue()
    if ok and len(cv_buf) < len(pil_bytes):
        path.write_bytes(cv_buf.tobytes())
    else:
        path.write_bytes(pil_bytes)


def _compute_tangents_2d(points: np.ndarray) -> np.ndarray:
    """Compute unit 3D tangent along each strand (root-to-tip), projected to atlas image coordinates:
    tx = +X (right / +u), ty = -Z (down / +v, root-to-tip), tz = +Y (depth into card).
    Returns shape (N, P, 3) with components (tx, ty, tz)."""
    # Finite differences along strand points (root=0 -> tip=-1)
    d = np.empty_like(points)
    d[:, 1:-1] = points[:, 2:] - points[:, :-2]
    d[:, 0] = points[:, 1] - points[:, 0]
    d[:, -1] = points[:, -1] - points[:, -2]
    t3 = _unit(d)
    # Image +u is +X, image +v (down from root at top) is -Z
    tx = t3[..., 0]
    ty = -t3[..., 2]
    tz = t3[..., 1]
    return np.stack([tx, ty, tz], axis=-1).astype(np.float32)


def _assign_strand_ids(n_strands: int, rng: np.random.Generator) -> np.ndarray:
    """Assign distinct integer IDs in 1..255 (0 reserved for empty background/borders)."""
    # Distribute across 1..255 using a deterministic permutation so adjacent strands contrast well
    pool = np.arange(1, 256, dtype=np.int32)
    rng.shuffle(pool)
    ids = pool[np.arange(n_strands) % len(pool)]
    return ids


def generate_head_strands(seed: int = 5, n_pts: int = 32) -> dict:
    """Generate realistic 3D wavy head-hair tufts in meters across 8 atlas columns.

    Physical scale: 2.5 mm card width per column (cols 0-6), individual hair diameter
    0.068-0.094 mm (within 0.06-0.10 mm). Column 7 holds one wider single strand
    matching the narrow single-hair card width of strand_picture().
    """
    rng = np.random.default_rng(seed)
    # Strand counts tuned to match strand_picture() per-column coverage within ~2-3 pp
    col_counts = (34, 28, 30, 19, 14, 9, 5, 1)

    all_pts = []
    all_rad = []
    all_tone = []
    all_col = []
    all_root_t = []

    t = np.linspace(0.0, 1.0, n_pts, dtype=np.float64)

    for k, count in enumerate(col_counts):
        x_left = -ATLAS_WIDTH_M * 0.5 + k * CARD_WIDTH_M
        x_center = x_left + CARD_WIDTH_M * 0.5
        one = count == 1

        # Sub-clump attractors for organic wavy locks (cols 0-4)
        n_clumps = 3 if k <= 2 else (2 if k <= 4 else 1)
        clump_x = x_left + CARD_WIDTH_M * np.linspace(0.24, 0.76, n_clumps) + rng.uniform(-0.00012, 0.00012, n_clumps)
        clump_freq = rng.uniform(1.1, 1.9, n_clumps) * 2.0 * math.pi
        clump_phase = rng.uniform(0.0, 2.0 * math.pi, n_clumps)
        clump_amp_x = rng.uniform(0.00009, 0.00017, n_clumps)
        clump_amp_y = rng.uniform(0.00007, 0.00014, n_clumps)

        # Safe lateral margin so hairs stay well clear of the 4-px (0.039 mm) column border
        margin_m = 0.00013 if not one else 0.00038

        for i in rng.permutation(count):
            if one:
                x0 = x_center
                z_start = ATLAS_HEIGHT_M * (0.5 - 0.004)
                z_end = ATLAS_HEIGHT_M * (0.5 - 0.985)
                # Gentle natural S-curve so even the single hair looks like a real 3D strand
                wave_x = 0.000045 * np.sin(t * 1.4 * math.pi + 0.3) * t
                wave_y = -0.00012 * np.sin(t * math.pi) + 0.00004 * np.cos(t * 2.0 * math.pi)
                x = np.full(n_pts, x0) + wave_x
                y = wave_y
                z = z_start + t * (z_end - z_start)
                # Match old col 7 width (~58 px -> 0.566 mm diameter -> 0.283 mm radius)
                base_r = 0.000282
                profile = np.minimum(1.0, 0.52 + t * 6.0) * (1.0 - 0.88 * np.maximum(t - 0.45, 0.0) / 0.55)
                r = np.maximum(base_r * profile, 0.000015)
                tone = 0.64
            else:
                u0 = 0.075 + 0.85 * (i + rng.uniform(0.05, 0.95)) / count
                x0 = x_left + u0 * CARD_WIDTH_M
                # Staggered roots & feathery tips (no scissor-cut line at top or bottom)
                start_frac = rng.uniform(0.005, 0.21)
                end_frac = 1.0 - 0.52 * (rng.uniform(0.0, 1.0) ** 1.55) - 0.012
                z_start = ATLAS_HEIGHT_M * (0.5 - start_frac)
                z_end = ATLAS_HEIGHT_M * (0.5 - end_frac)

                # Assign to nearest sub-clump (with ~16% looser flyaway strands)
                flyaway = rng.random() < 0.16
                cid = int(np.argmin(np.abs(clump_x - x0)))
                pull_strength = rng.uniform(-0.08, 0.15) if flyaway else rng.uniform(0.18, 0.52)
                pull_target = x_center if k >= 5 else clump_x[cid]

                # Coherent clump wave + individual strand shimmer/offset
                c_wave_x = clump_amp_x[cid] * np.sin(t * clump_freq[cid] + clump_phase[cid]) * (t ** 0.85)
                c_wave_y = clump_amp_y[cid] * np.cos(t * clump_freq[cid] + clump_phase[cid]) * (t ** 0.85)

                s_freq = rng.uniform(2.0, 4.5) * math.pi
                s_phase = rng.uniform(0.0, 2.0 * math.pi)
                s_amp = rng.uniform(0.00005, 0.00013) if flyaway else rng.uniform(0.00002, 0.000065)
                s_wave_x = s_amp * np.sin(t * s_freq + s_phase) * t
                s_wave_y = s_amp * 0.8 * np.cos(t * s_freq + s_phase) * t

                x = x0 + (pull_target - x0) * pull_strength * (t ** 1.35) + c_wave_x * (0.45 if flyaway else 1.0) + s_wave_x
                x = np.clip(x, x_left + margin_m, x_left + CARD_WIDTH_M - margin_m)

                # 3D depth: roots tuck subtly toward +Y (scalp), mid-shaft arches slightly toward -Y (camera)
                y0 = rng.uniform(-0.00032, 0.00034)
                arch_y = 0.00018 * np.exp(-t * 5.0) - 0.00009 * np.sin(t * math.pi)
                y = y0 + arch_y + c_wave_y + s_wave_y
                z = z_start + t * (z_end - z_start)

                # Physical head hair diameter: 0.068 to 0.094 mm -> radius 0.034 to 0.047 mm
                diam_m = rng.uniform(0.000068, 0.000094)
                base_r = diam_m * 0.5
                # Smooth follicle emergence, subtle shaft caliber variation, tapered feathery tip
                caliber = 1.0 + 0.04 * np.sin(t * rng.uniform(4.0, 9.0) + rng.uniform(0.0, 6.28))
                root_taper = np.minimum(1.0, 0.48 + t * 6.5)
                tip_start = rng.uniform(0.48, 0.65)
                tip_taper = 1.0 - 0.86 * np.maximum(t - tip_start, 0.0) / (1.0 - tip_start)
                r = np.maximum(base_r * caliber * root_taper * tip_taper, 0.000004)

                # Natural per-strand tonal variation (like G06 close-up)
                tone = float(np.clip(rng.normal(0.58, 0.16), 0.24, 0.96))

            pts = np.stack([x, y, z], axis=-1).astype(np.float32)
            all_pts.append(pts)
            all_rad.append(r.astype(np.float32))
            all_tone.append(tone)
            all_col.append(k)
            all_root_t.append(t.astype(np.float32))

    points = np.stack(all_pts, axis=0)
    radii = np.stack(all_rad, axis=0)
    tones = np.array(all_tone, dtype=np.float32)
    cols = np.array(all_col, dtype=np.int32)
    root_t = np.stack(all_root_t, axis=0)
    ids = _assign_strand_ids(len(points), rng)
    tangents = _compute_tangents_2d(points)
    return dict(points=points, radius=radii, tone=tones, column=cols, strand_id=ids, tangent=tangents, root_t=root_t)


def generate_beard_strands(seed: int = 5, n_pts: int = 32) -> dict:
    """Generate realistic 3D beard-hair tufts in meters across 8 atlas columns.

    Inspired by G07 (full & stubble): coarser hairs (0.095-0.144 mm, strictly <= 0.15 mm),
    stronger 3D curl/kink, looser wilder flow, uneven blunt/chiseled/tapered tips,
    and stronger strand-to-strand tonal contrast.
    """
    rng = np.random.default_rng(seed + 101)
    # Fewer strands per column than head because coarse beard hairs are ~1.5x thicker and curl laterally
    col_counts = (21, 18, 19, 13, 10, 6, 4, 1)

    all_pts = []
    all_rad = []
    all_tone = []
    all_col = []
    all_root_t = []

    t = np.linspace(0.0, 1.0, n_pts, dtype=np.float64)

    for k, count in enumerate(col_counts):
        x_left = -ATLAS_WIDTH_M * 0.5 + k * CARD_WIDTH_M
        x_center = x_left + CARD_WIDTH_M * 0.5
        one = count == 1
        margin_m = 0.00016 if not one else 0.00038

        # Slight shared direction drift per column, much looser than combed head hair
        col_curl_dir = rng.choice([-1.0, 1.0])

        for i in rng.permutation(count):
            if one:
                # Single coarse beard strand for narrow card: match old col 7 width (~57 px) & coverage (~17%)
                x0 = x_center
                z_start = ATLAS_HEIGHT_M * (0.5 - 0.008)
                z_end = ATLAS_HEIGHT_M * (0.5 - 0.965)
                # Subtle organic beard curl/kink while staying centered inside column
                curl_x = 0.00013 * np.sin(t * 2.8 * math.pi + 0.5) * (t ** 0.7) + 0.00005 * np.sin(t * 6.2 * math.pi)
                curl_y = 0.00014 * np.cos(t * 2.8 * math.pi + 0.5) * (t ** 0.7)
                x = np.clip(x0 + curl_x, x_left + margin_m, x_left + CARD_WIDTH_M - margin_m)
                y = curl_y
                z = z_start + t * (z_end - z_start)
                # Coarse shaft that stays slightly fuller toward a chiseled/uneven tip
                base_r = 0.000275
                profile = np.minimum(1.0, 0.60 + t * 5.0) * (1.0 - 0.72 * np.maximum(t - 0.55, 0.0) / 0.45)
                # Abrupt beveled end at very tip
                bevel = np.where(t > 0.94, 1.0 - (t - 0.94) / 0.06 * 0.75, 1.0)
                r = np.maximum(base_r * profile * bevel, 0.000025)
                tone = 0.62
            else:
                u0 = 0.09 + 0.82 * (i + rng.uniform(0.05, 0.95)) / count
                x0 = x_left + u0 * CARD_WIDTH_M
                # Uneven beard growth: mix of shorter bristles and longer wiry hairs
                start_frac = rng.uniform(0.006, 0.25)
                end_frac = 1.0 - 0.60 * (rng.uniform(0.0, 1.0) ** 1.35) - 0.015
                if end_frac - start_frac < 0.22:
                    end_frac = min(0.985, start_frac + rng.uniform(0.25, 0.48))
                z_start = ATLAS_HEIGHT_M * (0.5 - start_frac)
                z_end = ATLAS_HEIGHT_M * (0.5 - end_frac)

                # Stronger 3D helical curl + wiry kinks (characteristic of facial hair in G07)
                curl_freq = rng.uniform(2.0, 4.4) * math.pi
                curl_phase = rng.uniform(0.0, 2.0 * math.pi)
                curl_amp_x = rng.uniform(0.00014, 0.00032)
                curl_amp_y = rng.uniform(0.00014, 0.00028)

                # Smooth random kink walk along the strand
                kink_knots = np.linspace(0.0, 1.0, 7)
                kink_x = np.interp(t, kink_knots, np.cumsum(rng.normal(0.0, 0.00011, 7))) * (t ** 0.6)
                kink_y = np.interp(t, kink_knots, np.cumsum(rng.normal(0.0, 0.00010, 7))) * (t ** 0.6)
                kink_x -= kink_x[0]
                kink_y -= kink_y[0]

                # Slight lateral splay/curl drift
                drift = col_curl_dir * rng.uniform(-0.00016, 0.00026) * (t ** 1.4)
                pull = (x_center - x0) * rng.uniform(-0.12, 0.28) * (t ** 1.2)

                x = x0 + pull + drift + curl_amp_x * np.sin(t * curl_freq + curl_phase) * (t ** 0.7) + kink_x
                x = np.clip(x, x_left + margin_m, x_left + CARD_WIDTH_M - margin_m)

                y0 = rng.uniform(-0.00042, 0.00042)
                arch_y = 0.00022 * np.exp(-t * 4.5) - 0.00010 * np.sin(t * math.pi)
                y = y0 + arch_y + curl_amp_y * np.cos(t * curl_freq + curl_phase) * (t ** 0.7) + kink_y

                # Curly path foreshortens Z slightly at strong curl crests
                z_wiggle = 0.00006 * np.sin(t * curl_freq * 2.0 + curl_phase) * t * (1.0 - t)
                z = z_start + t * (z_end - z_start) + z_wiggle

                # Coarse beard hair diameter: 0.098 to 0.142 mm (strictly <= 0.15 mm!)
                diam_m = rng.uniform(0.000098, 0.000142)
                base_r = diam_m * 0.5
                # Slight irregular elliptical/wiry thickness modulation along shaft
                caliber = 1.0 + 0.08 * np.sin(t * rng.uniform(6.0, 14.0) + rng.uniform(0.0, 6.28))
                root_taper = np.minimum(1.0, 0.80 + t * 5.0)

                # Uneven tip profiles: 45% blunt/trimmed, 35% chiseled/weathered, 20% tapered
                tip_roll = rng.random()
                if tip_roll < 0.45:
                    # Blunt / razor-trimmed tip: stays coarse nearly to the end then bevels sharply
                    cut = rng.uniform(0.86, 0.94)
                    tip_taper = np.where(t <= cut, 1.0 - 0.12 * t, (1.0 - 0.12 * cut) * np.maximum(0.22, 1.0 - 0.78 * (t - cut) / (1.0 - cut)))
                elif tip_roll < 0.80:
                    # Chiseled / worn uneven tip
                    cut = rng.uniform(0.68, 0.84)
                    tip_taper = np.where(t <= cut, 1.0 - 0.15 * t, (1.0 - 0.15 * cut) * (1.0 - 0.65 * (t - cut) / (1.0 - cut)))
                else:
                    # Natural tapered uncut beard hair
                    cut = rng.uniform(0.50, 0.68)
                    tip_taper = 1.0 - 0.84 * np.maximum(t - cut, 0.0) / (1.0 - cut)

                r = np.maximum(base_r * caliber * root_taper * tip_taper, 0.000006)
                # Stronger strand-to-strand variation (including occasional bright coarse/grey bristles like G07)
                if rng.random() < 0.12:
                    tone = float(np.clip(rng.normal(0.86, 0.08), 0.70, 0.98))
                else:
                    tone = float(np.clip(rng.normal(0.56, 0.17), 0.22, 0.92))

            pts = np.stack([x, y, z], axis=-1).astype(np.float32)
            all_pts.append(pts)
            all_rad.append(r.astype(np.float32))
            all_tone.append(tone)
            all_col.append(k)
            all_root_t.append(t.astype(np.float32))

    points = np.stack(all_pts, axis=0)
    radii = np.stack(all_rad, axis=0)
    tones = np.array(all_tone, dtype=np.float32)
    cols = np.array(all_col, dtype=np.int32)
    root_t = np.stack(all_root_t, axis=0)
    ids = _assign_strand_ids(len(points), rng)
    tangents = _compute_tangents_2d(points)
    return dict(points=points, radius=radii, tone=tones, column=cols, strand_id=ids, tangent=tangents, root_t=root_t)


def _tones_from_linear_color(color_arr: np.ndarray) -> np.ndarray:
    """Map per-point or per-strand linear RGB colors (e.g. public_man_*.npz) to neutral greyscale
    strand tones in [0.24, 0.96] centered around 0.60, preserving natural dark/light strand contrast."""
    c = np.asarray(color_arr, dtype=np.float64)
    if c.ndim == 3 and c.shape[2] >= 3:
        lum = 0.2126 * c[..., 0] + 0.7152 * c[..., 1] + 0.0722 * c[..., 2]
        strand_lum = lum.mean(axis=1)
    elif c.ndim == 2 and c.shape[1] >= 3:
        strand_lum = 0.2126 * c[:, 0] + 0.7152 * c[:, 1] + 0.0722 * c[:, 2]
    else:
        return np.full(len(c), 0.60, dtype=np.float32)
    log_l = np.log(np.maximum(strand_lum, 1e-5))
    med = float(np.median(log_l))
    std = float(np.std(log_l))
    z = (log_l - med) / max(std, 0.15)
    return np.clip(0.60 + 0.15 * z, 0.24, 0.96).astype(np.float32)


def _resample_strand_pchip(pts: np.ndarray, rad: np.ndarray, target_pts: int = 24) -> tuple[np.ndarray, np.ndarray]:
    """Shape-preserving monotone cubic upsampling so 4-7 point external strands render smoothly in 3D."""
    n_pts = len(pts)
    if n_pts >= target_pts or n_pts < 2:
        return pts, rad
    seg = np.linalg.norm(np.diff(pts, axis=0), axis=-1)
    s = np.concatenate([[0.0], np.cumsum(seg)])
    total = float(s[-1])
    if total < 1e-9:
        u_in = np.linspace(0.0, 1.0, n_pts)
    else:
        # Ensure strictly increasing knot values for PchipInterpolator
        u_in = s / total
        for i in range(1, len(u_in)):
            if u_in[i] <= u_in[i - 1]:
                u_in[i] = u_in[i - 1] + 1e-7
        u_in /= u_in[-1]
    u_out = np.linspace(0.0, 1.0, target_pts)
    pts_out = PchipInterpolator(u_in, pts, axis=0)(u_out)
    rad_out = np.maximum(PchipInterpolator(u_in, rad)(u_out), 1e-7)
    return pts_out, rad_out


def _extract_local_strand(pts: np.ndarray, rad: np.ndarray) -> tuple[np.ndarray, np.ndarray, np.ndarray, float, np.ndarray]:
    """Decompose one 3D strand into root-to-tip chord coordinate + transverse wave/curl offsets."""
    q = pts - pts[0]
    chord = q[-1] - q[0]
    chord_len = float(np.linalg.norm(chord))
    if chord_len < 1e-6:
        chord = np.diff(q, axis=0).mean(axis=0)
        chord_len = max(float(np.linalg.norm(chord)), 1e-6)
    e_down = chord / chord_len
    q_perp = q - np.outer(q @ e_down, e_down)
    _, sv, vt = np.linalg.svd(q_perp, full_matrices=False)
    if sv[0] > 1e-7:
        e_side = vt[0]
        e_side = e_side - (e_side @ e_down) * e_down
        e_side = e_side / max(float(np.linalg.norm(e_side)), 1e-9)
    else:
        ref = np.array([1.0, 0.0, 0.0]) if abs(e_down[0]) < 0.9 else np.array([0.0, 1.0, 0.0])
        e_side = np.cross(e_down, ref)
        e_side /= np.linalg.norm(e_side)
    e_depth = np.cross(e_side, e_down)
    e_depth /= max(float(np.linalg.norm(e_depth)), 1e-9)

    along = (q @ e_down) / chord_len
    lat = q @ e_side
    dep = q @ e_depth
    return along, lat, dep, chord_len, rad


def load_npz_strands(npz_path: str | Path, seed: int = 5, raw: bool = False) -> dict:
    """Load external 3D strands from `.npz` containing:
      - `points`: (strands, points, 3) float, meters, root first
      - `radius`: (strands, points) float, meters (or (strands,))
    Optional keys:
      - `color`:  (strands, points, 3) linear RGB per point (as in public_man_*.npz)
      - `column`: (strands,) int 0..7
      - `tone`:   (strands,) float 0..1

    Unless `raw=True`, arbitrary head-space 3D strands are sampled and packed into the 8-column
    atlas layout while preserving each strand's true 3D curvature/curl, physical radius (meters)
    for columns 0-6, and tonal variation from `color`/`tone` (scaling column 7's single hair to
    match the narrow single-hair card).
    """
    data = np.load(npz_path)
    if "points" not in data or "radius" not in data:
        raise ValueError(f"{npz_path} must contain 'points' and 'radius' arrays; got {list(data.keys())}")
    pts_in = np.asarray(data["points"], dtype=np.float64)
    rad_in = np.asarray(data["radius"], dtype=np.float64)
    if pts_in.ndim != 3 or pts_in.shape[2] != 3:
        raise ValueError(f"Expected points shape (N, P, 3), got {pts_in.shape}")
    n_in, n_pts, _ = pts_in.shape
    if rad_in.ndim == 1 and len(rad_in) == n_in:
        rad_in = np.broadcast_to(rad_in[:, None], (n_in, n_pts)).copy()
    elif rad_in.ndim == 0:
        rad_in = np.full((n_in, n_pts), float(rad_in), dtype=np.float64)
    elif rad_in.shape != (n_in, n_pts):
        raise ValueError(f"Expected radius shape ({n_in}, {n_pts}), got {rad_in.shape}")

    # Filter out degenerate zero-length strands (vectorized: fast even on 80k+ strands)
    seg_len = np.linalg.norm(np.diff(pts_in, axis=1), axis=-1).sum(axis=1)
    valid = (seg_len > 1e-6) & (rad_in.max(axis=1) > 1e-7)
    pts_in = pts_in[valid]
    rad_in = rad_in[valid]
    if len(pts_in) == 0:
        raise ValueError(f"No valid non-degenerate strands found in {npz_path}")

    rng = np.random.default_rng(seed)

    tone_in = None
    if "tone" in data:
        tone_in = np.asarray(data["tone"][valid], dtype=np.float32)
    elif "color" in data:
        tone_in = _tones_from_linear_color(data["color"][valid])
    col_in = np.asarray(data["column"][valid], dtype=np.int32) if "column" in data else None

    if raw:
        tones = tone_in if tone_in is not None else np.clip(rng.normal(0.62, 0.14, len(pts_in)), 0.25, 0.96).astype(np.float32)
        cols = col_in if col_in is not None else np.clip(((pts_in[:, 0, 0] + ATLAS_WIDTH_M * 0.5) / CARD_WIDTH_M).astype(np.int32), 0, KINDS - 1)
        points = pts_in.astype(np.float32)
        radii = rad_in.astype(np.float32)
        t_raw = np.linspace(0.0, 1.0, n_pts, dtype=np.float32)
        root_t = np.broadcast_to(t_raw[None, :], (len(points), n_pts)).copy()
        ids = _assign_strand_ids(len(points), rng)
        tangents = _compute_tangents_2d(points)
        return dict(points=points, radius=radii, tone=tones, column=cols, strand_id=ids, tangent=tangents, root_t=root_t)

    # Compute median shaft diameter (root..2/3) to adapt strand counts per column so coverage stays on target
    mid_end = max(2, (n_pts * 2) // 3)
    med_diam = float(np.median(rad_in[:, :mid_end]) * 2.0)
    # Reference head diameter ~0.080 mm -> calibrated counts matching strand_picture() coverage
    width_scale = np.clip(0.000080 / max(med_diam, 0.00002), 0.45, 1.8)
    base_counts = (34, 28, 30, 19, 14, 9, 5, 1)
    col_counts = tuple(1 if k == 7 else max(2, int(round(c * width_scale))) for k, c in enumerate(base_counts))

    target_pts = max(n_pts, 24)
    t_out = np.linspace(0.0, 1.0, target_pts, dtype=np.float32)

    all_pts, all_rad, all_tone, all_col, all_root_t = [], [], [], [], []
    order = rng.permutation(len(pts_in))
    cursor = 0

    for k, count in enumerate(col_counts):
        x_left = -ATLAS_WIDTH_M * 0.5 + k * CARD_WIDTH_M
        x_center = x_left + CARD_WIDTH_M * 0.5
        one = count == 1
        margin_m = 0.00014 if not one else 0.00038

        if col_in is not None and np.any(col_in == k):
            pool_idx = np.where(col_in == k)[0]
            picks = rng.choice(pool_idx, size=count, replace=len(pool_idx) < count)
        else:
            picks = [int(order[(cursor + j) % len(order)]) for j in range(count)]
            cursor += count

        for i, idx in enumerate(picks):
            s_pts, s_rad = _resample_strand_pchip(pts_in[idx], rad_in[idx], target_pts=target_pts)
            along, lat, dep, chord_len, rad = _extract_local_strand(s_pts, s_rad)
            if one:
                start_frac, end_frac = 0.004, 0.985
                card_len = (end_frac - start_frac) * ATLAS_HEIGHT_M
                scale_lat = min(card_len / max(chord_len, 1e-5), 1.0) * 0.35
                x = np.clip(x_center + lat * scale_lat, x_left + margin_m, x_left + CARD_WIDTH_M - margin_m)
                y = dep * scale_lat
                z = ATLAS_HEIGHT_M * (0.5 - start_frac) - along * card_len
                # Scale col 7 single hair peak radius to ~0.28 mm (58 px) preserving input taper profile
                peak_r = max(float(np.percentile(rad, 90)), 1e-6)
                r = rad * (0.000280 / peak_r)
                r = np.maximum(r, 0.000015)
            else:
                u0 = 0.08 + 0.84 * (i + rng.uniform(0.05, 0.95)) / count
                x0 = x_left + u0 * CARD_WIDTH_M
                start_frac = rng.uniform(0.005, 0.22)
                end_frac = 1.0 - 0.52 * (rng.uniform(0.0, 1.0) ** 1.55) - 0.012
                card_len = (end_frac - start_frac) * ATLAS_HEIGHT_M
                # Preserve curl aspect ratio relative to card height, capped softly inside card width
                scale_lat = card_len / max(chord_len, 1e-5)
                lat_scaled = lat * scale_lat
                max_lat = float(np.max(np.abs(lat_scaled)))
                if max_lat > 0.00045:
                    lat_scaled = lat_scaled * (0.00045 / max_lat)
                dep_scaled = dep * scale_lat
                max_dep = float(np.max(np.abs(dep_scaled)))
                if max_dep > 0.00035:
                    dep_scaled = dep_scaled * (0.00035 / max_dep)

                pull = (x_center - x0) * rng.uniform(-0.05, 0.32) * (np.clip(along, 0.0, 1.0) ** 1.4)
                x = np.clip(x0 + pull + lat_scaled, x_left + margin_m, x_left + CARD_WIDTH_M - margin_m)
                y = rng.uniform(-0.00032, 0.00032) + dep_scaled
                z = ATLAS_HEIGHT_M * (0.5 - start_frac) - along * card_len
                # Preserve exact physical radius from .npz in meters
                r = np.maximum(rad.copy(), 0.000004)

            tone = float(tone_in[idx]) if tone_in is not None else float(np.clip(rng.normal(0.62, 0.14), 0.25, 0.96))
            all_pts.append(np.stack([x, y, z], axis=-1).astype(np.float32))
            all_rad.append(r.astype(np.float32))
            all_tone.append(tone)
            all_col.append(k)
            all_root_t.append(t_out.copy())

    points = np.stack(all_pts, axis=0)
    radii = np.stack(all_rad, axis=0)
    tones = np.array(all_tone, dtype=np.float32)
    cols = np.array(all_col, dtype=np.int32)
    root_t = np.stack(all_root_t, axis=0)
    ids = _assign_strand_ids(len(points), rng)
    tangents = _compute_tangents_2d(points)
    return dict(points=points, radius=radii, tone=tones, column=cols, strand_id=ids, tangent=tangents, root_t=root_t)


def _build_hair_curves_object(name: str, strands: dict) -> bpy.types.Object:
    """Create a Blender 5.3 `Curves` (`hair_curves`) object with per-point radius, tangent, root_t,
    and per-curve tone and strand_id attributes."""
    pts = strands["points"]  # (N, P, 3)
    rad = strands["radius"]  # (N, P)
    tan = strands["tangent"]  # (N, P, 3)
    root_t = strands["root_t"]  # (N, P)
    tone = strands["tone"]  # (N,)
    sids = strands["strand_id"]  # (N,) int 1..255

    n_strands, n_pts, _ = pts.shape
    hc = bpy.data.hair_curves.new(name)
    hc.add_curves([n_pts] * n_strands)
    hc.position_data.foreach_set("vector", pts.reshape(-1))

    a_rad = hc.attributes.new("radius", "FLOAT", "POINT")
    a_rad.data.foreach_set("value", rad.reshape(-1))

    a_tan = hc.attributes.new("strand_tan", "FLOAT_VECTOR", "POINT")
    a_tan.data.foreach_set("vector", tan.reshape(-1))

    a_rt = hc.attributes.new("root_t", "FLOAT", "POINT")
    a_rt.data.foreach_set("value", root_t.reshape(-1))

    a_tone = hc.attributes.new("strand_tone", "FLOAT", "CURVE")
    a_tone.data.foreach_set("value", tone.reshape(-1))

    a_id = hc.attributes.new("strand_id", "FLOAT", "CURVE")
    a_id.data.foreach_set("value", (sids.astype(np.float32) / 255.0).reshape(-1))

    obj = bpy.data.objects.new(name, hc)
    return obj


def _setup_cycles_scene(width: int, height: int, seed: int, samples: int) -> bpy.types.Scene:
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = samples
    scene.cycles.use_adaptive_sampling = True
    scene.cycles.adaptive_threshold = 0.03
    scene.cycles.adaptive_min_samples = min(4, samples)
    scene.cycles.use_denoising = False
    scene.cycles.seed = seed
    scene.cycles.use_animated_seed = False
    scene.cycles.max_bounces = 1
    scene.cycles.diffuse_bounces = 1
    scene.cycles.glossy_bounces = 1
    scene.cycles.transmission_bounces = 0
    scene.cycles.volume_bounces = 0
    scene.cycles.transparent_max_bounces = 4
    scene.cycles.use_light_tree = False
    scene.cycles.sample_clamp_direct = 4.0
    scene.cycles.sample_clamp_indirect = 2.0
    scene.cycles_curves.shape = "THICK"
    scene.cycles_curves.subdivisions = 1

    scene.render.film_transparent = True
    scene.render.resolution_x = width
    scene.render.resolution_y = height
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = "OPEN_EXR"
    scene.render.image_settings.color_mode = "RGBA"
    scene.render.image_settings.color_depth = "32"
    scene.view_settings.view_transform = "Raw"
    scene.view_settings.look = "None"
    return scene


def _add_ortho_camera(scene: bpy.types.Scene) -> bpy.types.Object:
    cam_data = bpy.data.cameras.new("AtlasCam")
    cam_data.type = "ORTHO"
    cam_data.ortho_scale = ATLAS_WIDTH_M
    cam_data.clip_start = 0.001
    cam_data.clip_end = 1.0
    cam = bpy.data.objects.new("AtlasCam", cam_data)
    cam.location = (0.0, -0.05, 0.0)
    cam.rotation_euler = (math.pi * 0.5, 0.0, 0.0)
    scene.collection.objects.link(cam)
    scene.camera = cam
    return cam


def _add_studio_lights(scene: bpy.types.Scene):
    """Balanced soft studio lighting for neutral greyscale 3D hair shading:
    wide-angle soft SUN lights + neutral ambient World give smooth cylindrical shading,
    subtle longitudinal hair sheen, and real inter-strand self-shadowing cleanly at low sample counts."""
    world = bpy.data.worlds.new("StudioWorld")
    nt = world.node_tree
    nt.nodes.clear()
    bg = nt.nodes.new("ShaderNodeBackground")
    bg.inputs["Color"].default_value = (1.0, 1.0, 1.0, 1.0)
    bg.inputs["Strength"].default_value = 0.42
    wout = nt.nodes.new("ShaderNodeOutputWorld")
    nt.links.new(bg.outputs["Background"], wout.inputs["Surface"])
    scene.world = world

    def add_sun(name, rot_deg, energy, angle_deg):
        ld = bpy.data.lights.new(name, type="SUN")
        ld.energy = energy
        ld.angle = math.radians(angle_deg)
        ld.color = (1.0, 1.0, 1.0)
        lo = bpy.data.objects.new(name, ld)
        lo.rotation_euler = tuple(math.radians(a) for a in rot_deg)
        scene.collection.objects.link(lo)
        return lo

    # Top-front soft key: casts soft depth shadows between overlapping 3D layers & reveals round cross-section
    add_sun("KeyTopFront", (50.0, 0.0, 12.0), energy=2.3, angle_deg=34.0)
    # Soft front-lower fill: keeps cylindrical undersides readable without flattening contrast
    add_sun("FillFront", (108.0, 0.0, -20.0), energy=0.45, angle_deg=55.0)


def _add_root_occluder(scene: bpy.types.Scene) -> bpy.types.Object:
    """Smoothly receding curved scalp surface behind the roots (invisible to camera & direct shadow rays)
    so ambient occlusion smoothly darkens roots where strands emerge, with zero horizontal edge band."""
    mesh = bpy.data.meshes.new("ScalpOccluder")
    hx = ATLAS_WIDTH_M * 0.55
    n_rows = 24
    zs = np.linspace(0.0056, -0.0052, n_rows)
    verts = []
    faces = []
    for i, z in enumerate(zs):
        frac = max(0.0, (0.0052 - z) / ATLAS_HEIGHT_M)
        # Hugs roots closely (+0.48 mm) at top and smoothly curves back away from tips (+8.5 mm)
        y = 0.00048 + 0.0080 * (frac ** 1.8)
        verts.append((-hx, float(y), float(z)))
        verts.append((hx, float(y), float(z)))
        if i > 0:
            a, b, c, d = (i - 1) * 2, (i - 1) * 2 + 1, i * 2 + 1, i * 2
            faces.append((a, b, c, d))
    mesh.from_pydata(verts, [], faces)
    obj = bpy.data.objects.new("ScalpOccluder", mesh)
    obj.visible_camera = False
    obj.visible_glossy = False
    obj.visible_shadow = False
    mat = bpy.data.materials.new("ScalpMat")
    nt = mat.node_tree
    nt.nodes.clear()
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    bsdf = nt.nodes.new("ShaderNodeBsdfDiffuse")
    bsdf.inputs["Color"].default_value = (0.18, 0.18, 0.18, 1.0)
    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])
    obj.data.materials.append(mat)
    scene.collection.objects.link(obj)
    return obj


def _make_shade_and_data_material(style: str = "head") -> bpy.types.Material:
    """Physically based neutral greyscale hair shader (Principled Hair BSDF Chiang + cylindrical Principled)
    that simultaneously writes the `hair_data` AOV (R=tx*0.5+0.5, G=ty*0.5+0.5, B=3D AO between roots)."""
    mat = bpy.data.materials.new("HairShadeMat")
    nt = mat.node_tree
    nt.nodes.clear()

    out = nt.nodes.new("ShaderNodeOutputMaterial")
    attr_tone = nt.nodes.new("ShaderNodeAttribute")
    attr_tone.attribute_name = "strand_tone"
    attr_rt = nt.nodes.new("ShaderNodeAttribute")
    attr_rt.attribute_name = "root_t"

    # Smooth root-to-tip tonal lift (roots ~0.72x darker, mid/tips ~1.06x)
    rt_map = nt.nodes.new("ShaderNodeMapRange")
    rt_map.inputs["From Min"].default_value = 0.0
    rt_map.inputs["From Max"].default_value = 0.45
    rt_map.inputs["To Min"].default_value = 0.72
    rt_map.inputs["To Max"].default_value = 1.06
    rt_map.clamp = True
    nt.links.new(attr_rt.outputs["Fac"], rt_map.inputs["Value"])

    mul_tone = nt.nodes.new("ShaderNodeMath")
    mul_tone.operation = "MULTIPLY"
    mul_tone.use_clamp = True
    nt.links.new(attr_tone.outputs["Fac"], mul_tone.inputs[0])
    nt.links.new(rt_map.outputs["Result"], mul_tone.inputs[1])

    comb_col = nt.nodes.new("ShaderNodeCombineColor")
    nt.links.new(mul_tone.outputs["Value"], comb_col.inputs["Red"])
    nt.links.new(mul_tone.outputs["Value"], comb_col.inputs["Green"])
    nt.links.new(mul_tone.outputs["Value"], comb_col.inputs["Blue"])

    hair_bsdf = nt.nodes.new("ShaderNodeBsdfHairPrincipled")
    hair_bsdf.parametrization = "COLOR"
    hair_bsdf.model = "CHIANG"
    hair_bsdf.inputs["Roughness"].default_value = 0.34 if style == "head" else 0.44
    hair_bsdf.inputs["Radial Roughness"].default_value = 0.40 if style == "head" else 0.50
    hair_bsdf.inputs["Coat"].default_value = 0.16 if style == "head" else 0.08
    hair_bsdf.inputs["IOR"].default_value = 1.55
    nt.links.new(comb_col.outputs["Color"], hair_bsdf.inputs["Color"])

    diff_bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    diff_bsdf.inputs["Roughness"].default_value = 0.50 if style == "head" else 0.62
    diff_bsdf.inputs["Specular IOR Level"].default_value = 0.30
    nt.links.new(comb_col.outputs["Color"], diff_bsdf.inputs["Base Color"])

    mix = nt.nodes.new("ShaderNodeMixShader")
    mix.inputs["Fac"].default_value = 0.42  # 58% Principled Hair BSDF + 42% cylindrical Principled
    nt.links.new(hair_bsdf.outputs["BSDF"], mix.inputs[1])
    nt.links.new(diff_bsdf.outputs["BSDF"], mix.inputs[2])
    nt.links.new(mix.outputs["Shader"], out.inputs["Surface"])

    # Simultaneous AOV: tangent (R, G) + physical 3D AO & root-pocket darkness (B)
    aov_out = nt.nodes.new("ShaderNodeOutputAOV")
    aov_out.aov_name = "hair_data"

    attr_tan = nt.nodes.new("ShaderNodeAttribute")
    attr_tan.attribute_name = "strand_tan"
    sep = nt.nodes.new("ShaderNodeSeparateXYZ")
    nt.links.new(attr_tan.outputs["Vector"], sep.inputs["Vector"])

    map_x = nt.nodes.new("ShaderNodeMapRange")
    map_x.inputs["From Min"].default_value = -1.0
    map_x.inputs["From Max"].default_value = 1.0
    map_x.inputs["To Min"].default_value = 0.0
    map_x.inputs["To Max"].default_value = 1.0
    nt.links.new(sep.outputs["X"], map_x.inputs["Value"])

    map_y = nt.nodes.new("ShaderNodeMapRange")
    map_y.inputs["From Min"].default_value = -1.0
    map_y.inputs["From Max"].default_value = 1.0
    map_y.inputs["To Min"].default_value = 0.0
    map_y.inputs["To Max"].default_value = 1.0
    nt.links.new(sep.outputs["Y"], map_y.inputs["Value"])

    # 1 AO ray per camera sample -> 12 AO rays/px at 12 samples
    ao = nt.nodes.new("ShaderNodeAmbientOcclusion")
    ao.samples = 1
    ao.inputs["Distance"].default_value = 0.0015

    rt_ao = nt.nodes.new("ShaderNodeMapRange")
    rt_ao.inputs["From Min"].default_value = 0.0
    rt_ao.inputs["From Max"].default_value = 0.45
    rt_ao.inputs["To Min"].default_value = 0.40
    rt_ao.inputs["To Max"].default_value = 1.0
    rt_ao.clamp = True
    nt.links.new(attr_rt.outputs["Fac"], rt_ao.inputs["Value"])

    ao_mul = nt.nodes.new("ShaderNodeMath")
    ao_mul.operation = "MULTIPLY"
    ao_mul.use_clamp = True
    nt.links.new(ao.outputs["AO"], ao_mul.inputs[0])
    nt.links.new(rt_ao.outputs["Result"], ao_mul.inputs[1])

    comb_aov = nt.nodes.new("ShaderNodeCombineColor")
    nt.links.new(map_x.outputs["Result"], comb_aov.inputs["Red"])
    nt.links.new(map_y.outputs["Result"], comb_aov.inputs["Green"])
    nt.links.new(ao_mul.outputs["Value"], comb_aov.inputs["Blue"])
    nt.links.new(comb_aov.outputs["Color"], aov_out.inputs["Color"])
    return mat


def _make_id_material() -> bpy.types.Material:
    """Pure emission material for closest-hit crisp per-strand ID (R)."""
    mat = bpy.data.materials.new("HairIDMat")
    nt = mat.node_tree
    nt.nodes.clear()

    out = nt.nodes.new("ShaderNodeOutputMaterial")
    em = nt.nodes.new("ShaderNodeEmission")

    attr_id = nt.nodes.new("ShaderNodeAttribute")
    attr_id.attribute_name = "strand_id"
    comb = nt.nodes.new("ShaderNodeCombineColor")
    nt.links.new(attr_id.outputs["Fac"], comb.inputs["Red"])
    comb.inputs["Green"].default_value = 0.0
    comb.inputs["Blue"].default_value = 0.0
    nt.links.new(comb.outputs["Color"], em.inputs["Color"])
    nt.links.new(em.outputs["Emission"], out.inputs["Surface"])
    return mat


def _load_exr_topdown(exr_path: str) -> np.ndarray:
    img = bpy.data.images.load(exr_path, check_existing=False)
    w, h = img.size[0], img.size[1]
    arr = np.empty(w * h * 4, dtype=np.float32)
    img.pixels.foreach_get(arr)
    bpy.data.images.remove(img)
    arr = arr.reshape((h, w, 4))
    return arr[::-1].copy()


def _render_to_array(scene: bpy.types.Scene, tmp_path: str) -> np.ndarray:
    """Render scene to EXR and return float32 array shaped (H, W, 4), top-down (y=0 at top)."""
    scene.render.filepath = tmp_path
    bpy.ops.render.render(write_still=True)
    return _load_exr_topdown(tmp_path)


def _enforce_column_borders(alpha: np.ndarray, border: int = CLEAR_BORDER_PX) -> np.ndarray:
    out = alpha.copy()
    w = out.shape[1] // KINDS
    for k in range(KINDS):
        out[:, k * w : k * w + border] = 0
        out[:, (k + 1) * w - border : (k + 1) * w] = 0
    return out


def bake_atlas(
    strands: dict,
    shade_path: Path,
    data_path: Path,
    style: str = "head",
    size: int = 2048,
    seed: int = 5,
    samples: int = 12,
) -> dict:
    """Render 3D strands in headless Blender Cycles CPU and write shade + data PNGs.
    Pass 1 renders Shade RGBA + Tangent/AO AOV simultaneously; Pass 2 renders 1-sample closest-hit strand ID."""
    t0 = time.time()
    width, height = size, size // 2
    scene = _setup_cycles_scene(width, height, seed=seed, samples=samples)
    _add_ortho_camera(scene)
    _add_studio_lights(scene)
    occluder = _add_root_occluder(scene)

    hair_obj = _build_hair_curves_object("HairAtlasStrands", strands)
    scene.collection.objects.link(hair_obj)

    # Register hair_data AOV
    vl = scene.view_layers[0]
    aov = vl.aovs.add()
    aov.name = "hair_data"
    aov.type = "COLOR"

    mat_shade = _make_shade_and_data_material(style=style)
    mat_id = _make_id_material()

    with tempfile.TemporaryDirectory(prefix="hair_atlas_") as tmpdir:
        # Wire compositor File Output to write the hair_data AOV alongside the main shade EXR
        cng = bpy.data.node_groups.new("AtlasComp", "CompositorNodeTree")
        scene.compositing_node_group = cng
        rl = cng.nodes.new("CompositorNodeRLayers")
        fo = cng.nodes.new("CompositorNodeOutputFile")
        fo.directory = tmpdir
        fo.file_name = ""
        fo.format.media_type = "IMAGE"
        fo.format.file_format = "OPEN_EXR"
        fo.format.color_mode = "RGBA"
        fo.format.color_depth = "32"
        fo.file_output_items.clear()
        fo.file_output_items.new("RGBA", "hair_data")
        cng.links.new(rl.outputs["hair_data"], fo.inputs["hair_data"])

        # Pass 1: Physical 3D hair shade + Tangent & 3D AO AOV in a single Cycles pass
        hair_obj.data.materials.clear()
        hair_obj.data.materials.append(mat_shade)
        scene.cycles.samples = samples
        scene.cycles.pixel_filter_type = "BLACKMAN_HARRIS"
        scene.cycles.filter_width = 1.25
        print(f"  [{style}] Pass 1 (Shade + Tangent + 3D AO, {samples} samples)...", flush=True)
        shade_exr = _render_to_array(scene, os.path.join(tmpdir, "shade.exr"))
        aov_files = [f for f in os.listdir(tmpdir) if f.startswith("hair_data") and f.endswith(".exr")]
        ao_exr = _load_exr_topdown(os.path.join(tmpdir, aov_files[0]))
        print(f"  [{style}] Pass 1 done in {time.time() - t0:.1f}s", flush=True)

        # Pass 2: Unblended closest-hit per-strand ID (1 sample, tight box filter, 0 bounces)
        t_p2 = time.time()
        scene.compositing_node_group = None
        hair_obj.data.materials.clear()
        hair_obj.data.materials.append(mat_id)
        occluder.hide_render = True
        scene.cycles.samples = 1
        scene.cycles.use_adaptive_sampling = False
        scene.cycles.max_bounces = 0
        scene.cycles.pixel_filter_type = "BOX"
        scene.cycles.filter_width = 0.01
        id_exr = _render_to_array(scene, os.path.join(tmpdir, "id.exr"))
        print(f"  [{style}] Pass 2 (Strand ID) done in {time.time() - t_p2:.1f}s", flush=True)

    # --- Post-process Shade PNG ---
    alpha = np.clip(shade_exr[..., 3], 0.0, 1.0)
    alpha = _enforce_column_borders(alpha, CLEAR_BORDER_PX)

    # Unpremultiply straight linear RGB from Cycles EXR
    valid_shade = alpha > 0.05
    rgb_lin = np.zeros_like(shade_exr[..., :3])
    nz = alpha > 1e-4
    rgb_lin[nz] = shade_exr[..., :3][nz] / alpha[nz, None]
    # Pure neutral greyscale luminance (Rec.709) calibrated to rich balanced mid-tone matching strand_picture()
    lum = 0.2126 * rgb_lin[..., 0] + 0.7152 * rgb_lin[..., 1] + 0.0722 * rgb_lin[..., 2]
    if np.any(valid_shade):
        cur_mean = float(np.mean(lum[alpha > 0.5])) if np.any(alpha > 0.5) else float(np.mean(lum[valid_shade]))
        target_lin = 0.42  # sRGB mean ~0.68: rich 3D strand contrast with clean highlights & deep crevices
        lum = lum * (target_lin / max(cur_mean, 1e-4))
    lum = np.clip(lum, 0.0, 1.0)
    grey_srgb = _to_srgb(lum).astype(np.float32)
    bg_grey = float(np.median(grey_srgb[alpha > 0.5])) if np.any(alpha > 0.5) else 0.68
    # Pad solid strand interior colors first so edge-preserving filter never blends against black background
    shade_rgb_seed = _pad_rgb(np.repeat(grey_srgb[..., None], 3, axis=-1), alpha > 0.25, max_dist_px=3, ramp_px=2.0, bg_fill=(bg_grey, bg_grey, bg_grey))
    # Gentle edge-preserving bilateral denoise on Shade luminance only (preserves 3D cylindrical edges, cuts MC grain & PNG size)
    grey_clean = cv2.bilateralFilter(shade_rgb_seed[..., 0].astype(np.float32), d=5, sigmaColor=0.07, sigmaSpace=1.2)
    shade_rgb_pad = _pad_rgb(np.repeat(grey_clean[..., None], 3, axis=-1), alpha > 0.15, max_dist_px=3, ramp_px=2.0, bg_fill=(bg_grey, bg_grey, bg_grey))

    shade_u8 = np.empty((height, width, 4), dtype=np.uint8)
    shade_u8[..., :3] = np.clip(shade_rgb_pad * 255.0 + 0.5, 0, 255).astype(np.uint8)
    shade_u8[..., 3] = np.clip(alpha * 255.0 + 0.5, 0, 255).astype(np.uint8)
    shade_u8[..., 3] = _enforce_column_borders(shade_u8[..., 3], CLEAR_BORDER_PX)

    # --- Post-process Data PNG ---
    # R, G = tangent (tx*0.5+0.5, ty*0.5+0.5), B = AO between roots, A = unique strand ID (1..255, 0 empty)
    ao_a = np.clip(shade_exr[..., 3], 0.0, 1.0)
    ao_rgb = np.zeros_like(ao_exr[..., :3])
    ao_nz = ao_a > 0.15
    ao_rgb[ao_nz] = np.clip(ao_exr[..., :3][ao_nz] / ao_a[ao_nz, None], 0.0, 1.0)
    # Renormalize tangent direction where > 1; seed only from solid interior pixels (ao_a > 0.35) to prevent fringe speckles
    tx = ao_rgb[..., 0] * 2.0 - 1.0
    ty = ao_rgb[..., 1] * 2.0 - 1.0
    t_len = np.hypot(tx, ty)
    over = t_len > 1.0
    tx = np.where(over, tx / np.maximum(t_len, 1e-6), tx)
    ty = np.where(over, ty / np.maximum(t_len, 1e-6), ty)
    ao_rgb[..., 0] = np.clip(tx * 0.5 + 0.5, 0.0, 1.0)
    ao_rgb[..., 1] = np.clip(ty * 0.5 + 0.5, 0.0, 1.0)
    ao_rgb[..., 2] = np.clip(ao_rgb[..., 2], 0.0, 1.0)
    # Seed from solid strand interior, gently smooth AO (B) to remove 12-sample AO variance, pad 3 px
    data_seed = _pad_rgb(ao_rgb, ao_a > 0.35, max_dist_px=3, ramp_px=2.0, bg_fill=(0.5, 1.0, 1.0))
    data_seed[..., 2] = cv2.bilateralFilter(data_seed[..., 2].astype(np.float32), d=5, sigmaColor=0.08, sigmaSpace=1.5)
    data_rgb_pad = _pad_rgb(data_seed, ao_a > 0.20, max_dist_px=3, ramp_px=2.0, bg_fill=(0.5, 1.0, 1.0))

    # Crisp per-strand ID in Alpha: closest-hit ID from Pass 2, dilated onto any shade fringe pixel
    id_hit = id_exr[..., 3] > 0.5
    id_u8_raw = np.where(id_hit, np.clip(np.round(id_exr[..., 0] * 255.0), 1, 255), 0).astype(np.uint8)
    if np.any(id_hit):
        _, idx_id = distance_transform_edt(~id_hit, return_indices=True)
        id_nearest = id_u8_raw[idx_id[0], idx_id[1]]
    else:
        id_nearest = id_u8_raw
    has_hair = shade_u8[..., 3] > 0
    id_final = np.where(has_hair, np.where(id_hit, id_u8_raw, id_nearest), 0).astype(np.uint8)
    id_final = _enforce_column_borders(id_final, CLEAR_BORDER_PX)

    data_u8 = np.empty((height, width, 4), dtype=np.uint8)
    data_u8[..., :3] = np.clip(data_rgb_pad * 255.0 + 0.5, 0, 255).astype(np.uint8)
    data_u8[..., 3] = id_final

    _save_rgba_png(shade_u8, shade_path)
    _save_rgba_png(data_u8, data_path)

    elapsed = time.time() - t0
    metrics = measure_atlas(shade_path, data_path)
    metrics["elapsed_s"] = round(elapsed, 2)
    metrics["n_strands"] = int(len(strands["points"]))
    return metrics


def measure_atlas(shade_path: Path, data_path: Path) -> dict:
    """Measure coverage, border clarity, individual hair widths (px & mm), and channel stats directly in PNGs."""
    shade = np.asarray(Image.open(shade_path).convert("RGBA"), dtype=np.uint8)
    data = np.asarray(Image.open(data_path).convert("RGBA"), dtype=np.uint8)
    h, w_tot, _ = shade.shape
    w = w_tot // KINDS
    px_per_mm = w / 2.5  # 102.4 px/mm at 2048 width

    col_stats = []
    isolated_widths_px = []

    for k in range(KINDS):
        s_col = shade[:, k * w : (k + 1) * w, :]
        d_col = data[:, k * w : (k + 1) * w, :]
        a = s_col[..., 3].astype(np.float32) / 255.0
        ids = d_col[..., 3]

        mean_cov = float(a.mean() * 100.0)
        gt05_cov = float((a > 0.5).mean() * 100.0)
        border_max_s = int(max(s_col[:, :CLEAR_BORDER_PX, 3].max(), s_col[:, -CLEAR_BORDER_PX:, 3].max()))
        border_max_d = int(max(d_col[:, :CLEAR_BORDER_PX, 3].max(), d_col[:, -CLEAR_BORDER_PX:, 3].max()))
        delta_pct = mean_cov - BASELINE_COVERAGE_PCT[k]

        # Measure per-strand horizontal widths directly from PNG using unique strand ID runs in mid-shaft rows
        strand_runs = []
        for y in range(int(h * 0.15), int(h * 0.58), 4):
            row_id = ids[y]
            row_a = a[y] > 0.5
            # Contiguous runs of identical non-zero strand ID where alpha > 0.5
            cur_id = 0
            cur_len = 0
            for x in range(w):
                if row_a[x] and row_id[x] > 0:
                    if row_id[x] == cur_id:
                        cur_len += 1
                    else:
                        if cur_id > 0 and cur_len >= 2:
                            strand_runs.append(cur_len)
                        cur_id = int(row_id[x])
                        cur_len = 1
                else:
                    if cur_id > 0 and cur_len >= 2:
                        strand_runs.append(cur_len)
                    cur_id = 0
                    cur_len = 0
            if cur_id > 0 and cur_len >= 2:
                strand_runs.append(cur_len)

        # Also measure pure alpha > 0.5 run lengths on sparse cols (cols 5-6) and col 7
        alpha_runs = []
        for y in range(int(h * 0.18), int(h * 0.55), 4):
            row = (a[y] > 0.5).astype(np.int32)
            diff = np.diff(np.r_[0, row, 0])
            starts = np.where(diff == 1)[0]
            ends = np.where(diff == -1)[0]
            for s, e in zip(starts, ends):
                if e - s >= 2:
                    alpha_runs.append(int(e - s))

        # Per-strand peak/mid width using 75th-90th percentile of single-ID runs (unoccluded shaft cross-sections)
        p50_px = float(np.median(strand_runs)) if strand_runs else 0.0
        p75_px = float(np.percentile(strand_runs, 75)) if strand_runs else 0.0
        p90_px = float(np.percentile(strand_runs, 90)) if strand_runs else 0.0
        if k in (4, 5, 6) and alpha_runs:
            isolated_widths_px.extend(alpha_runs)

        unique_ids = int(len(np.unique(ids[ids > 0])))
        ao_vals = d_col[..., 2][s_col[..., 3] > 128]
        ao_top = d_col[: h // 4, :, 2][s_col[: h // 4, :, 3] > 128]
        ao_bot = d_col[h // 2 :, :, 2][s_col[h // 2 :, :, 3] > 128]

        col_stats.append(
            dict(
                col=k,
                mean_cov_pct=round(mean_cov, 2),
                gt05_cov_pct=round(gt05_cov, 2),
                baseline_pct=BASELINE_COVERAGE_PCT[k],
                delta_pct=round(delta_pct, 2),
                border_max=max(border_max_s, border_max_d),
                unique_ids=unique_ids,
                id_run_p50_px=round(p50_px, 1),
                id_run_p75_px=round(p75_px, 1),
                id_run_p90_px=round(p90_px, 1),
                width_p50_mm=round(p50_px / px_per_mm, 4),
                width_p75_mm=round(p75_px / px_per_mm, 4),
                width_p90_mm=round(p90_px / px_per_mm, 4),
                ao_root_mean=round(float(ao_top.mean() / 255.0), 3) if len(ao_top) else 0.0,
                ao_tip_mean=round(float(ao_bot.mean() / 255.0), 3) if len(ao_bot) else 0.0,
                ao_all_mean=round(float(ao_vals.mean() / 255.0), 3) if len(ao_vals) else 0.0,
            )
        )

    iso_p50_px = float(np.median(isolated_widths_px)) if isolated_widths_px else 0.0
    iso_p25_px = float(np.percentile(isolated_widths_px, 25)) if isolated_widths_px else 0.0
    iso_p75_px = float(np.percentile(isolated_widths_px, 75)) if isolated_widths_px else 0.0
    iso_p90_px = float(np.percentile(isolated_widths_px, 90)) if isolated_widths_px else 0.0

    return dict(
        shade_path=str(shade_path),
        data_path=str(data_path),
        shade_bytes=shade_path.stat().st_size,
        data_bytes=data_path.stat().st_size,
        shade_sha256=hashlib.sha256(shade_path.read_bytes()).hexdigest(),
        data_sha256=hashlib.sha256(data_path.read_bytes()).hexdigest(),
        isolated_px=(round(iso_p25_px, 1), round(iso_p50_px, 1), round(iso_p75_px, 1), round(iso_p90_px, 1)),
        isolated_mm=(
            round(iso_p25_px / px_per_mm, 4),
            round(iso_p50_px / px_per_mm, 4),
            round(iso_p75_px / px_per_mm, 4),
            round(iso_p90_px / px_per_mm, 4),
        ),
        max_abs_delta_pct=round(max(abs(c["delta_pct"]) for c in col_stats), 2),
        max_border_alpha=max(c["border_max"] for c in col_stats),
        columns=col_stats,
    )


def _generate_old_strand_picture(size: int = 2048, seed: int = 5) -> np.ndarray:
    """Reproduce the baseline `tools/characters/man/hair.py::strand_picture()` image for side-by-side comparison.
    Imports directly from `tools/characters` if present in the repository so comparison is exact."""
    repo_root = Path(__file__).resolve().parents[2]
    chars_dir = repo_root / "tools" / "characters"
    if chars_dir.exists():
        sys.path.insert(0, str(chars_dir))
        from man.hair import strand_picture as _sp

        p = _sp(size=size, seed=seed)
        rgb = _to_srgb(np.clip(p[..., :3] * 1.3, 0.0, 1.0))
        rgb = _pad_rgb(rgb, p[..., 3] > 0.02, max_dist_px=12, bg_fill=(0.7, 0.7, 0.7))
        out = np.empty((p.shape[0], p.shape[1], 4), dtype=np.uint8)
        out[..., :3] = np.clip(rgb * 255.0 + 0.5, 0, 255).astype(np.uint8)
        out[..., 3] = np.clip(p[..., 3] * 255.0 + 0.5, 0, 255).astype(np.uint8)
        return out
    raise FileNotFoundError("tools/characters/man/hair.py not found for baseline comparison")


def _build_swatch_cards_mesh(name: str, style: str, seed: int) -> bpy.types.Object:
    """Build realistic overlapping curved 3D hair cards on a curved skin patch for apples-to-apples
    comparison between our new atlas cards and the old strand_picture() cards."""
    rng = np.random.default_rng(seed + (0 if style == "head" else 77))
    n_cards = 320 if style == "head" else 420
    segs = 8
    verts, faces, uvs = [], [], []
    # Curved skin dome: radius R = 0.095 m (human head/cheek curvature), patch ~3.6 cm x 3.6 cm
    R = 0.095

    for c in range(n_cards):
        u_patch = rng.uniform(-0.017, 0.017)
        v_patch = rng.uniform(-0.015, 0.017)
        # Choose column kind matching hair.py usage (dense undercoat + medium/sparse top layers)
        if style == "head":
            kind = int(rng.choice([0, 1, 2, 3, 4, 5], p=[0.16, 0.18, 0.18, 0.22, 0.16, 0.10]))
            card_w = rng.uniform(0.0024, 0.0034)
            card_l = rng.uniform(0.014, 0.022)
            lift0 = rng.uniform(0.0005, 0.0032)
            flow_angle = rng.normal(-0.30, 0.14)  # gently swept wavy lock
            wave_amp = rng.uniform(0.0004, 0.0012)
        else:
            kind = int(rng.choice([3, 4, 5, 6, 7], p=[0.15, 0.20, 0.30, 0.25, 0.10]))
            card_w = 0.00065 if kind == 7 else rng.uniform(0.0018, 0.0028)
            card_l = rng.uniform(0.0065, 0.0125)
            lift0 = rng.uniform(0.0004, 0.0024)
            flow_angle = rng.normal(-0.10, 0.28)  # looser coarse beard direction
            wave_amp = rng.uniform(0.0004, 0.0011)

        flip = rng.random() < 0.5
        u0 = (kind + (0.98 if flip else 0.02)) / KINDS
        u1 = (kind + (0.02 if flip else 0.98)) / KINDS
        roll = rng.normal(0.0, 0.35)
        phase = rng.uniform(0.0, 2.0 * math.pi)
        base_v_idx = len(verts)

        dir_x = math.sin(flow_angle)
        dir_z = -math.cos(flow_angle)
        side_x = math.cos(flow_angle)
        side_z = math.sin(flow_angle)

        for s in range(segs + 1):
            t = s / segs
            px = u_patch + dir_x * (t * card_l) + side_x * wave_amp * math.sin(t * 4.5 + phase) * t
            pz = v_patch + dir_z * (t * card_l) + side_z * wave_amp * math.sin(t * 4.5 + phase) * t
            # Height on curved sphere surface facing -Y (front of sphere at y = -R)
            r2 = px * px + pz * pz
            py_surf = -math.sqrt(max(R * R - r2, 1e-6)) + R
            lift = lift0 * (0.25 + 0.85 * math.sin(math.pi * min(t * 0.9, 1.0)) + 0.2 * t)
            py = py_surf - lift

            # Card width profile (matching hair.py cards())
            hw = 0.5 * card_w * (0.75 + 0.35 * math.sin(math.pi * min(t * 1.15, 1.0)) - 0.5 * (t ** 3))
            nx = side_x * math.cos(roll)
            ny = math.sin(roll) * 0.45
            nz = side_z * math.cos(roll)
            verts.append((px - nx * hw, py - ny * hw, pz - nz * hw))
            verts.append((px + nx * hw, py + ny * hw, pz + nz * hw))
            v_uv = 1.0 - (t * 0.99 + 0.005)  # Blender UV v=1 is top (roots)
            uvs.append((u0, v_uv))
            uvs.append((u1, v_uv))

        for s in range(segs):
            a = base_v_idx + s * 2
            b = a + 1
            c_idx = a + 3
            d = a + 2
            faces.append((a, b, c_idx, d))

    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(verts, [], faces)
    uv_layer = mesh.uv_layers.new(name="UVMap")
    for poly in mesh.polygons:
        for li in poly.loop_indices:
            vi = mesh.loops[li].vertex_index
            uv_layer.data[li].uv = uvs[vi]
    for p in mesh.polygons:
        p.use_smooth = True
    return bpy.data.objects.new(name, mesh)


def _build_swatch_3d_strands(name: str, style: str, seed: int) -> bpy.types.Object:
    """Grow thousands of real 3D hair/beard strands directly on the same curved skin dome."""
    rng = np.random.default_rng(seed + (10 if style == "head" else 99))
    R = 0.095
    n_strands = 3400 if style == "head" else 2200
    n_pts = 16
    t = np.linspace(0.0, 1.0, n_pts, dtype=np.float64)

    pts = np.zeros((n_strands, n_pts, 3), dtype=np.float32)
    rad = np.zeros((n_strands, n_pts), dtype=np.float32)
    tones = np.zeros(n_strands, dtype=np.float32)

    # Create clump guides for head hair
    n_guides = 120 if style == "head" else 80
    gx = rng.uniform(-0.019, 0.019, n_guides)
    gz = rng.uniform(-0.017, 0.019, n_guides)
    g_ang = rng.normal(-0.30 if style == "head" else -0.10, 0.14 if style == "head" else 0.25, n_guides)
    g_ph = rng.uniform(0.0, 2.0 * math.pi, n_guides)

    for i in range(n_strands):
        gi = i % n_guides
        spread = 0.0022 if style == "head" else 0.0032
        u0 = gx[gi] + rng.normal(0.0, spread)
        v0 = gz[gi] + rng.normal(0.0, spread)
        if style == "head":
            ang = g_ang[gi] + rng.normal(0.0, 0.08)
            ln = rng.uniform(0.013, 0.022)
            lift0 = rng.uniform(0.0005, 0.0032)
            w_amp = rng.uniform(0.0004, 0.0011)
            w_freq = rng.uniform(3.0, 5.5)
            d_m = rng.uniform(0.000072, 0.000095)
            prof = np.minimum(1.0, 0.72 + t * 4.5) * (1.0 - 0.85 * np.maximum(t - 0.55, 0.0) / 0.45)
            tones[i] = float(np.clip(rng.normal(0.62, 0.15), 0.25, 0.98))
        else:
            ang = g_ang[gi] + rng.normal(0.0, 0.30)
            ln = rng.uniform(0.0055, 0.0125)
            lift0 = rng.uniform(0.0006, 0.0028)
            w_amp = rng.uniform(0.0005, 0.0014)
            w_freq = rng.uniform(5.0, 10.5)
            d_m = rng.uniform(0.000100, 0.000142)
            cut = rng.uniform(0.75, 0.92)
            prof = np.where(t <= cut, 1.0, np.maximum(0.25, 1.0 - 0.75 * (t - cut) / (1.0 - cut)))
            tones[i] = float(np.clip(rng.normal(0.88 if rng.random() < 0.12 else 0.56, 0.17), 0.22, 0.98))

        dx, dz = math.sin(ang), -math.cos(ang)
        sx, sz = math.cos(ang), math.sin(ang)
        ph = g_ph[gi] + rng.normal(0.0, 0.5 if style == "head" else 1.8)
        px = u0 + dx * (t * ln) + sx * w_amp * np.sin(t * w_freq + ph) * (t ** 0.8)
        pz = v0 + dz * (t * ln) + sz * w_amp * np.sin(t * w_freq + ph) * (t ** 0.8)
        r2 = px * px + pz * pz
        py_surf = -np.sqrt(np.maximum(R * R - r2, 1e-6)) + R
        lift = lift0 * (0.15 + 0.90 * np.sin(math.pi * np.minimum(t * 0.9, 1.0)) + 0.15 * t)
        py = py_surf - lift + w_amp * 0.35 * np.cos(t * w_freq + ph) * t

        pts[i, :, 0] = px
        pts[i, :, 1] = py
        pts[i, :, 2] = pz
        rad[i] = np.maximum(0.5 * d_m * prof, 0.000008)

    hc = bpy.data.hair_curves.new(name)
    hc.add_curves([n_pts] * n_strands)
    hc.position_data.foreach_set("vector", pts.reshape(-1))
    hc.attributes.new("radius", "FLOAT", "POINT").data.foreach_set("value", rad.reshape(-1))
    hc.attributes.new("strand_tone", "FLOAT", "CURVE").data.foreach_set("value", tones.reshape(-1))
    return bpy.data.objects.new(name, hc)


def _render_compare_panel(
    mode: str,
    style: str,
    shade_path: Path | None,
    data_path: Path | None,
    old_path: Path | None,
    seed: int = 5,
    panel_size: int = 384,
    samples: int = 40,
) -> np.ndarray:
    """Render one panel of compare.png in identical studio lighting & camera."""
    scene = _setup_cycles_scene(panel_size, panel_size, seed=seed, samples=samples)
    scene.render.film_transparent = False
    scene.view_settings.view_transform = "AgX"
    scene.cycles.transparent_max_bounces = 24
    scene.cycles.max_bounces = 8

    # Neutral light-grey studio backdrop matching G06/G07
    world = bpy.data.worlds.new("CompareWorld")
    nt = world.node_tree
    nt.nodes.clear()
    bg = nt.nodes.new("ShaderNodeBackground")
    bg.inputs["Color"].default_value = (0.58, 0.58, 0.58, 1.0)
    bg.inputs["Strength"].default_value = 0.85
    nt.links.new(bg.outputs["Background"], nt.nodes.new("ShaderNodeOutputWorld").inputs["Surface"])
    scene.world = world

    # Identical studio 3-point light setup for all 3 rendered panels
    def add_area(name, loc, rot_deg, energy, sx, sy, color=(1.0, 1.0, 1.0)):
        ld = bpy.data.lights.new(name, type="AREA")
        ld.shape = "RECTANGLE"
        ld.size, ld.size_y = sx, sy
        ld.energy = energy
        ld.color = color
        lo = bpy.data.objects.new(name, ld)
        lo.location = loc
        lo.rotation_euler = tuple(math.radians(a) for a in rot_deg)
        scene.collection.objects.link(lo)

    add_area("Key", (0.06, -0.09, 0.08), (52.0, 0.0, 32.0), energy=0.38, sx=0.09, sy=0.07, color=(1.0, 0.98, 0.95))
    add_area("Fill", (-0.08, -0.09, 0.01), (84.0, 0.0, -40.0), energy=0.14, sx=0.12, sy=0.09, color=(0.94, 0.97, 1.0))
    add_area("Rim", (-0.01, 0.05, 0.07), (-130.0, 0.0, 0.0), energy=0.16, sx=0.10, sy=0.05, color=(1.0, 1.0, 1.0))

    # Camera: close-up macro view matching G06/G07 bottom-right crop scale (~3.4 cm field of view)
    cam_d = bpy.data.cameras.new("CompCam")
    cam_d.lens = 85.0
    cam_d.clip_start = 0.005
    cam = bpy.data.objects.new("CompCam", cam_d)
    cam.location = (0.008, -0.092, 0.006)
    direction = np.array([0.0, 0.0, 0.0]) - np.array(cam.location)
    # Point camera cleanly at origin
    rot_z = math.atan2(-direction[0], direction[1])
    rot_x = math.atan2(direction[2], math.hypot(direction[0], direction[1])) + math.pi * 0.5
    cam.rotation_euler = (rot_x, 0.0, rot_z)
    scene.collection.objects.link(cam)
    scene.camera = cam

    # Curved skin dome underneath
    bpy.ops.mesh.primitive_uv_sphere_add(segments=48, ring_count=32, radius=0.095, location=(0.0, 0.095, 0.0))
    skin_obj = bpy.context.active_object
    skin_mat = bpy.data.materials.new("SkinMat")
    snt = skin_mat.node_tree
    bsdf = snt.nodes["Principled BSDF"]
    # Natural warm skin tone (slightly darker scalp/beard under-shade matching hair.py)
    bsdf.inputs["Base Color"].default_value = (0.28, 0.16, 0.11, 1.0) if style == "head" else (0.38, 0.22, 0.15, 1.0)
    bsdf.inputs["Roughness"].default_value = 0.58
    bsdf.inputs["Subsurface Weight"].default_value = 0.15
    skin_obj.data.materials.append(skin_mat)

    # Shared natural brown hair tint (matching G06 short_wavy & G07 full beard)
    base_tint = (0.085, 0.055, 0.036) if style == "head" else (0.11, 0.068, 0.040)

    if mode == "strands":
        obj = _build_swatch_3d_strands("CompareStrands", style, seed)
        scene.collection.objects.link(obj)
        mat = bpy.data.materials.new("StrandsCompMat")
        nt = mat.node_tree
        nt.nodes.clear()
        out = nt.nodes.new("ShaderNodeOutputMaterial")
        attr = nt.nodes.new("ShaderNodeAttribute")
        attr.attribute_name = "strand_tone"
        mix_c = nt.nodes.new("ShaderNodeMix")
        mix_c.data_type = "RGBA"
        mix_c.blend_type = "MULTIPLY"
        mix_c.inputs["Factor"].default_value = 1.0
        mix_c.inputs["A"].default_value = (*base_tint, 1.0)
        comb = nt.nodes.new("ShaderNodeCombineColor")
        # Slight boost so strand_tone ~0.62 maps cleanly to base_tint
        scale = nt.nodes.new("ShaderNodeMath")
        scale.operation = "MULTIPLY"
        scale.inputs[1].default_value = 1.65
        nt.links.new(attr.outputs["Fac"], scale.inputs[0])
        for ch in ("Red", "Green", "Blue"):
            nt.links.new(scale.outputs["Value"], comb.inputs[ch])
        nt.links.new(comb.outputs["Color"], mix_c.inputs["B"])
        hair_bsdf = nt.nodes.new("ShaderNodeBsdfHairPrincipled")
        hair_bsdf.parametrization = "COLOR"
        hair_bsdf.model = "CHIANG"
        hair_bsdf.inputs["Roughness"].default_value = 0.34 if style == "head" else 0.44
        hair_bsdf.inputs["Radial Roughness"].default_value = 0.42 if style == "head" else 0.52
        hair_bsdf.inputs["Coat"].default_value = 0.16 if style == "head" else 0.10
        nt.links.new(mix_c.outputs["Result"], hair_bsdf.inputs["Color"])
        nt.links.new(hair_bsdf.outputs["BSDF"], out.inputs["Surface"])
        obj.data.materials.append(mat)
    else:
        obj = _build_swatch_cards_mesh(f"CompareCards_{mode}", style, seed)
        scene.collection.objects.link(obj)
        tex_path = shade_path if mode == "new_cards" else old_path
        mat = bpy.data.materials.new(f"CardsMat_{mode}")
        nt = mat.node_tree
        nt.nodes.clear()
        out = nt.nodes.new("ShaderNodeOutputMaterial")
        tex = nt.nodes.new("ShaderNodeTexImage")
        tex.image = bpy.data.images.load(str(tex_path), check_existing=False)
        tex.image.colorspace_settings.name = "sRGB"

        # Multiply card greyscale shade by the identical hair tint
        tint_node = nt.nodes.new("ShaderNodeMix")
        tint_node.data_type = "RGBA"
        tint_node.blend_type = "MULTIPLY"
        tint_node.inputs["Factor"].default_value = 1.0
        tint_node.inputs["A"].default_value = (base_tint[0] * 1.45, base_tint[1] * 1.45, base_tint[2] * 1.45, 1.0)
        nt.links.new(tex.outputs["Color"], tint_node.inputs["B"])

        color_out = tint_node.outputs["Result"]
        if mode == "new_cards" and data_path is not None and data_path.exists():
            # Use the new Data PNG: B channel (root/inter-strand AO) darkens deep roots; A channel adds subtle per-strand variety
            dtex = nt.nodes.new("ShaderNodeTexImage")
            dtex.image = bpy.data.images.load(str(data_path), check_existing=False)
            dtex.image.colorspace_settings.name = "Non-Color"
            sep = nt.nodes.new("ShaderNodeSeparateColor")
            nt.links.new(dtex.outputs["Color"], sep.inputs["Color"])
            ao_mix = nt.nodes.new("ShaderNodeMix")
            ao_mix.data_type = "RGBA"
            ao_mix.blend_type = "MULTIPLY"
            ao_mix.inputs["Factor"].default_value = 0.55
            nt.links.new(color_out, ao_mix.inputs["A"])
            nt.links.new(sep.outputs["Blue"], ao_mix.inputs["B"])
            color_out = ao_mix.outputs["Result"]

        bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
        bsdf.inputs["Roughness"].default_value = 0.42 if style == "head" else 0.50
        bsdf.inputs["Specular IOR Level"].default_value = 0.45
        bsdf.inputs["Anisotropic"].default_value = 0.65
        nt.links.new(color_out, bsdf.inputs["Base Color"])
        nt.links.new(tex.outputs["Alpha"], bsdf.inputs["Alpha"])
        nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])
        obj.data.materials.append(mat)

    with tempfile.TemporaryDirectory(prefix="hair_cmp_") as tmpdir:
        out_png = os.path.join(tmpdir, "panel.png")
        scene.render.image_settings.file_format = "PNG"
        scene.render.image_settings.color_mode = "RGB"
        scene.render.image_settings.color_depth = "8"
        scene.render.filepath = out_png
        bpy.ops.render.render(write_still=True)
        return np.asarray(Image.open(out_png).convert("RGB"), dtype=np.uint8)


def _load_photo_crop(photo_path: Path | None, git_ref_path: str | None, box_frac: tuple, panel_size: int) -> np.ndarray:
    """Load a high-detail hair/beard crop from G06 or G07 photo (either from --photo-* path or git show)."""
    img = None
    if photo_path is not None and photo_path.exists():
        img = Image.open(photo_path).convert("RGB")
    elif git_ref_path is not None:
        repo_root = Path(__file__).resolve().parents[2]
        res = subprocess.run(["git", "show", git_ref_path], cwd=str(repo_root), capture_output=True)
        if res.returncode == 0 and len(res.stdout) > 1000:
            from io import BytesIO

            img = Image.open(BytesIO(res.stdout)).convert("RGB")
    if img is None:
        arr = np.full((panel_size, panel_size, 3), 180, dtype=np.uint8)
        return arr
    w, h = img.size
    x0, y0, x1, y1 = int(w * box_frac[0]), int(h * box_frac[1]), int(w * box_frac[2]), int(h * box_frac[3])
    crop = img.crop((x0, y0, x1, y1)).resize((panel_size, panel_size), Image.Resampling.LANCZOS)
    return np.asarray(crop, dtype=np.uint8)


def render_comparison(
    out_dir: Path,
    photo_head: Path | None = None,
    photo_beard: Path | None = None,
    seed: int = 5,
    panel_size: int = 340,
    samples: int = 24,
) -> Path:
    """Render tools/hair-atlas/compare.png showing in the exact same studio light:
    3D Strands | New Cards (Ours) | Old strand_picture() Cards | G06 / G07 Photo Crop
    for both Head Hair (top row) and Beard Hair (bottom row)."""
    old_img = _generate_old_strand_picture(size=2048, seed=seed)
    with tempfile.TemporaryDirectory(prefix="hair_old_") as tmpdir:
        old_path = Path(tmpdir) / "old_strand_picture.png"
        Image.fromarray(old_img, mode="RGBA").save(old_path)

        head_panels = [
            _render_compare_panel("strands", "head", None, None, None, seed=seed, panel_size=panel_size, samples=samples),
            _render_compare_panel("new_cards", "head", out_dir / "head_shade.png", out_dir / "head_data.png", None, seed=seed, panel_size=panel_size, samples=samples),
            _render_compare_panel("old_cards", "head", None, None, old_path, seed=seed, panel_size=panel_size, samples=samples),
            # Bottom-right close-up hairline crop of G06/short_wavy.jpg
            _load_photo_crop(photo_head, "origin/claude/relaxed-mccarthy-flg182:collab/gemini/photos/G06/short_wavy.jpg", (0.52, 0.51, 0.99, 0.98), panel_size),
        ]
        beard_panels = [
            _render_compare_panel("strands", "beard", None, None, None, seed=seed, panel_size=panel_size, samples=samples),
            _render_compare_panel("new_cards", "beard", out_dir / "beard_shade.png", out_dir / "beard_data.png", None, seed=seed, panel_size=panel_size, samples=samples),
            _render_compare_panel("old_cards", "beard", None, None, old_path, seed=seed, panel_size=panel_size, samples=samples),
            # Bottom-right close-up beard crop of G07/full.jpg
            _load_photo_crop(photo_beard, "origin/claude/relaxed-mccarthy-flg182:collab/gemini/photos/G07/full.jpg", (0.52, 0.52, 0.99, 0.99), panel_size),
        ]

    pad = 12
    header_h = 38
    row_label_w = 28
    canvas_w = row_label_w + 4 * panel_size + 5 * pad
    canvas_h = header_h + 2 * panel_size + 3 * pad
    canvas = Image.new("RGB", (canvas_w, canvas_h), (28, 30, 34))
    draw = ImageDraw.Draw(canvas)
    try:
        font = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", 16)
        font_sm = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", 14)
    except OSError:
        font = ImageFont.load_default()
        font_sm = font

    titles = ["1. Real 3D Strands", "2. New Cards (Ours)", "3. Old strand_picture()", "4. Photo (G06 / G07)"]
    for ci, title in enumerate(titles):
        x = row_label_w + pad + ci * (panel_size + pad)
        draw.text((x + 6, 10), title, fill=(235, 238, 242), font=font)

    for ri, (label, row_panels) in enumerate((("HEAD", head_panels), ("BEARD", beard_panels))):
        y = header_h + pad + ri * (panel_size + pad)
        # Vertical row label
        lbl_img = Image.new("RGB", (panel_size, row_label_w), (28, 30, 34))
        ldraw = ImageDraw.Draw(lbl_img)
        ldraw.text((panel_size // 2 - 28, 6), label, fill=(205, 212, 222), font=font_sm)
        canvas.paste(lbl_img.rotate(90, expand=True), (2, y))
        for ci, panel in enumerate(row_panels):
            x = row_label_w + pad + ci * (panel_size + pad)
            canvas.paste(Image.fromarray(panel, mode="RGB"), (x, y))

    compare_path = out_dir / "compare.jpg"
    canvas.save(compare_path, format="JPEG", quality=92, subsampling=0, optimize=True)
    return compare_path


def print_metrics(label: str, m: dict):
    print(f"\n=== {label} ({m['elapsed_s']}s, {m['n_strands']} strands) ===", flush=True)
    print(f"  shade: {m['shade_bytes']/1024:.1f} KB  sha256={m['shade_sha256'][:16]}...", flush=True)
    print(f"  data:  {m['data_bytes']/1024:.1f} KB  sha256={m['data_sha256'][:16]}...", flush=True)
    print(f"  isolated strand width (cols 4-6, p25/p50/p75/p90): {m['isolated_px']} px = {m['isolated_mm']} mm", flush=True)
    print(f"  max |coverage delta| vs strand_picture(): {m['max_abs_delta_pct']:.2f} pp  |  max 4px border alpha: {m['max_border_alpha']}", flush=True)
    print("  col | cov%  | base% | delta | >0.5% | bdr | ids | w_p50(px/mm)    | w_p75(px/mm)    | ao(root->tip)", flush=True)
    for c in m["columns"]:
        print(
            f"   {c['col']}  | {c['mean_cov_pct']:5.2f} | {c['baseline_pct']:5.2f} | {c['delta_pct']:+5.2f} | "
            f"{c['gt05_cov_pct']:5.2f} |  {c['border_max']:2d} | {c['unique_ids']:3d} | "
            f"{c['id_run_p50_px']:4.1f}/{c['width_p50_mm']:.4f}mm | {c['id_run_p75_px']:4.1f}/{c['width_p75_mm']:.4f}mm | "
            f"{c['ao_root_mean']:.2f}->{c['ao_tip_mean']:.2f}",
            flush=True,
        )


def main():
    parser = argparse.ArgumentParser(description="Bake hair and beard card atlases from 3D strands in Blender.")
    parser.add_argument("--out", type=Path, default=Path(__file__).resolve().parent, help="Output directory")
    parser.add_argument("--set", dest="hair_set", choices=["both", "head", "beard"], default="both", help="Built-in set to bake")
    parser.add_argument("--seed", type=int, default=5, help="Deterministic RNG & Cycles seed")
    parser.add_argument("--samples", type=int, default=12, help="Cycles CPU samples for shade+AO pass")
    parser.add_argument("--size", type=int, default=2048, help="Atlas width in px (height = size // 2)")
    parser.add_argument("--npz", type=Path, default=None, help="External strands .npz (points: NxPx3 m, radius: NxP m)")
    parser.add_argument("--npz-raw", action="store_true", help="Treat --npz coordinates as already laid out in atlas space")
    parser.add_argument("--name", type=str, default=None, help="Output file prefix for --npz mode")
    parser.add_argument("--compare", action="store_true", help="Also render compare.jpg in same lighting")
    parser.add_argument("--photo-head", type=Path, default=None, help="Path to G06 reference photo for compare.jpg")
    parser.add_argument("--photo-beard", type=Path, default=None, help="Path to G07 reference photo for compare.jpg")
    parser.add_argument("--measure", action="store_true", help="Print detailed measurements")
    args = parser.parse_args()

    t_start = time.time()
    args.out.mkdir(parents=True, exist_ok=True)

    if args.npz is not None:
        prefix = args.name or args.npz.stem
        style = "beard" if args.hair_set == "beard" else "head"
        strands = load_npz_strands(args.npz, seed=args.seed, raw=args.npz_raw)
        m = bake_atlas(
            strands,
            args.out / f"{prefix}_shade.png",
            args.out / f"{prefix}_data.png",
            style=style,
            size=args.size,
            seed=args.seed,
            samples=args.samples,
        )
        print_metrics(f"npz:{prefix}", m)
    else:
        sets = ["head", "beard"] if args.hair_set == "both" else [args.hair_set]
        for s in sets:
            strands = generate_head_strands(seed=args.seed) if s == "head" else generate_beard_strands(seed=args.seed)
            m = bake_atlas(
                strands,
                args.out / f"{s}_shade.png",
                args.out / f"{s}_data.png",
                style=s,
                size=args.size,
                seed=args.seed,
                samples=args.samples,
            )
            print_metrics(s, m)

    if args.compare:
        t_cmp = time.time()
        cmp_path = render_comparison(
            args.out,
            photo_head=args.photo_head,
            photo_beard=args.photo_beard,
            seed=args.seed,
        )
        print(f"\nRendered {cmp_path} ({cmp_path.stat().st_size/1024:.1f} KB) in {time.time() - t_cmp:.1f}s")

    print(f"\nTotal time: {time.time() - t_start:.1f}s")


if __name__ == "__main__":
    main()
