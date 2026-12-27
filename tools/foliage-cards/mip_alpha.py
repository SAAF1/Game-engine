#!/usr/bin/env python3
"""
mip_alpha.py — Coverage-preserving mipmap pyramid for alpha-cutout foliage sheets.

Standard box-filter mipmapping averages thin grass blades, marram tips, heather
twigs, and pine needles with surrounding alpha=0 pixels, causing alpha-tested
foliage to thin out and vanish at distance. This module implements:
  1. Linear-light sRGB 2x2 box downsampling for RGB (prevents dark mip drift).
  2. Per-sprig (or global) coverage-preserving alpha rescaling at each mip level
     (1/2, 1/4, 1/8, 1/16) via binary search so `mean(alpha >= cutoff)` stays
     equal to full-resolution coverage for EVERY species (especially thin grass!).
  3. Naive box-filter mipmap baseline for explicit damaged-mipmap negative tests.
"""
from __future__ import annotations

from typing import Dict, List, Optional, Tuple

import numpy as np


def _srgb_to_linear(x: np.ndarray) -> np.ndarray:
    return np.where(x <= 0.04045, x / 12.92, np.power((x + 0.055) / 1.055, 2.4))


def _linear_to_srgb(x: np.ndarray) -> np.ndarray:
    x = np.clip(x, 0.0, 1.0)
    return np.where(x <= 0.0031308, x * 12.92, 1.055 * np.power(x, 1.0 / 2.4) - 0.055)


def downsample_box2x_rgba_linear(rgba_u8: np.ndarray) -> Tuple[np.ndarray, np.ndarray]:
    """2x2 box downsample: linear-light RGB, linear alpha (returned as float32 [0,1])."""
    h, w, _ = rgba_u8.shape
    nh, nw = h // 2, w // 2
    cropped = rgba_u8[: nh * 2, : nw * 2].astype(np.float32) / 255.0
    rgb_lin = _srgb_to_linear(cropped[:, :, :3])
    alpha = cropped[:, :, 3]

    rgb_lin = rgb_lin.reshape(nh, 2, nw, 2, 3).mean(axis=(1, 3))
    alpha_box = alpha.reshape(nh, 2, nw, 2).mean(axis=(1, 3))
    rgb_srgb = _linear_to_srgb(rgb_lin)
    return rgb_srgb, alpha_box


def solve_alpha_coverage_scale(
    alpha_f: np.ndarray,
    target_coverage: float,
    cutoff: float = 0.50,
    max_scale: float = 6.0,
) -> Tuple[float, np.ndarray]:
    """
    Binary-search scalar multiplier `k` in [0.4, max_scale] so that
    `mean(clip(alpha_f * k, 0, 1) >= cutoff)` matches `target_coverage`.
    """
    if target_coverage <= 0.0 or float(alpha_f.max()) <= 1e-6:
        return 1.0, alpha_f.copy()
    lo, hi = 0.4, max_scale
    for _ in range(28):
        mid = 0.5 * (lo + hi)
        cov = float(np.mean((alpha_f * mid) >= cutoff))
        if cov < target_coverage:
            lo = mid
        else:
            hi = mid
    k = 0.5 * (lo + hi)
    return k, np.clip(alpha_f * k, 0.0, 1.0)


def build_coverage_preserving_mips(
    rgba_u8: np.ndarray,
    atlas_meta: Optional[dict] = None,
    levels: int = 5,
    cutoff: float = 0.50,
    preserve_coverage: bool = True,
) -> Tuple[List[np.ndarray], List[dict]]:
    """
    Build mip pyramid `levels` deep (2048, 1024, 512, 256, 128).
    When `preserve_coverage=True` and `atlas_meta` is provided, preserves exact
    alpha-tested coverage (`alpha >= cutoff`) independently inside every sprig's
    bounding box (so thin grass blades AND broad moss cushions BOTH keep exact
    covered area at every distance!).
    When `preserve_coverage=False`, builds naive box-filtered mips (which thin
    out thin grass/heather/pine needles at distance — used for negative tests).
    """
    cur = rgba_u8.copy()
    a0_f = cur[:, :, 3].astype(np.float32) / 255.0
    target_cov_global = float(np.mean(a0_f >= cutoff))
    base_w = int(cur.shape[1])

    sprig_targets: List[Tuple[int, int, int, int, float]] = []
    if atlas_meta is not None:
        for sp in atlas_meta.get("sprigs", []):
            x, y, rw, rh = sp["pixel_rect"]
            cov_s = float(np.mean(a0_f[y : y + rh, x : x + rw] >= cutoff))
            sprig_targets.append((x, y, rw, rh, cov_s))

    mips: List[np.ndarray] = [cur]
    stats: List[dict] = [
        {
            "level": 0,
            "size": [int(cur.shape[1]), int(cur.shape[0])],
            "mean_alpha_scale": 1.0,
            "coverage": round(target_cov_global, 5),
            "rel_error": 0.0,
        }
    ]

    box_cur = rgba_u8.copy()
    for lvl in range(1, levels):
        rgb_srgb, alpha_box = downsample_box2x_rgba_linear(box_cur)
        box_u8 = np.zeros((rgb_srgb.shape[0], rgb_srgb.shape[1], 4), dtype=np.uint8)
        box_u8[:, :, :3] = np.clip(np.round(rgb_srgb * 255.0), 0, 255).astype(np.uint8)
        box_u8[:, :, 3] = np.clip(np.round(alpha_box * 255.0), 0, 255).astype(np.uint8)
        box_cur = box_u8

        if preserve_coverage:
            if sprig_targets:
                alpha_adj = alpha_box.copy()
                scale_factor = float(box_u8.shape[1]) / float(base_w)
                scales = []
                for x, y, rw, rh, t_cov in sprig_targets:
                    mx0 = max(0, int(round(x * scale_factor)))
                    my0 = max(0, int(round(y * scale_factor)))
                    mx1 = min(box_u8.shape[1], max(mx0 + 1, int(round((x + rw) * scale_factor))))
                    my1 = min(box_u8.shape[0], max(my0 + 1, int(round((y + rh) * scale_factor))))
                    k_s, patch_adj = solve_alpha_coverage_scale(
                        alpha_box[my0:my1, mx0:mx1], t_cov, cutoff=cutoff
                    )
                    alpha_adj[my0:my1, mx0:mx1] = patch_adj
                    scales.append(k_s)
                mean_k = float(np.mean(scales))
            else:
                mean_k, alpha_adj = solve_alpha_coverage_scale(alpha_box, target_cov_global, cutoff=cutoff)
        else:
            mean_k = 1.0
            alpha_adj = alpha_box

        out_mip = box_u8.copy()
        out_mip[:, :, 3] = np.clip(np.round(alpha_adj * 255.0), 0, 255).astype(np.uint8)
        cov = float(np.mean((out_mip[:, :, 3].astype(np.float32) / 255.0) >= cutoff))
        rel_err = abs(cov - target_cov_global) / max(target_cov_global, 1e-6)

        mips.append(out_mip)
        stats.append(
            {
                "level": lvl,
                "size": [int(out_mip.shape[1]), int(out_mip.shape[0])],
                "mean_alpha_scale": round(mean_k, 4),
                "coverage": round(cov, 5),
                "rel_error": round(rel_err, 5),
            }
        )

    return mips, stats


def measure_per_species_mip_coverage(
    mips: List[np.ndarray],
    atlas_meta: dict,
    cutoff: float = 0.50,
) -> Dict[str, List[float]]:
    """Measure alpha >= cutoff coverage per species across all mip levels."""
    base_w = atlas_meta["atlas_size"][0]
    species_rects: Dict[str, List[Tuple[int, int, int, int]]] = {}
    for sp in atlas_meta["sprigs"]:
        species_rects.setdefault(sp["species"], []).append(tuple(sp["pixel_rect"]))

    report: Dict[str, List[float]] = {}
    for species, rects in species_rects.items():
        covs = []
        for mip in mips:
            scale = mip.shape[1] / float(base_w)
            hits = 0
            total = 0
            a = mip[:, :, 3].astype(np.float32) / 255.0
            for x, y, rw, rh in rects:
                mx0 = max(0, int(round(x * scale)))
                my0 = max(0, int(round(y * scale)))
                mx1 = min(mip.shape[1], max(mx0 + 1, int(round((x + rw) * scale))))
                my1 = min(mip.shape[0], max(my0 + 1, int(round((y + rh) * scale))))
                patch = a[my0:my1, mx0:mx1]
                hits += int(np.sum(patch >= cutoff))
                total += patch.size
            covs.append(round(hits / max(total, 1), 4))
        report[species] = covs
    return report
