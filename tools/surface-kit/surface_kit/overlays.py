"""Masked sail overlay generation (sail_seam, sail_reef, sail_patch) + foam mask export.

Seams, reef bands, and patches must NOT repeat every meter; each produces:
  - <name>_diff.webp  (delighted RGB color)
  - <name>_nor.webp   (OpenGL tangent-space normal, flat outside mask)
  - <name>_arm.webp   (AO, roughness, metal)
  - <name>_mask.webp  (8-bit grayscale mask: 255 on feature, 0 on bare canvas)
  - <name>.overlay.json (placement mode, repeat axes, physical size, UV bounds)
"""

from __future__ import annotations

import cv2
import numpy as np

from .color import delight_linear, linear_luminance, linear_to_u8
from .height import _blur, _local_norm_highpass, _morph_blackhat, _norm01, height_to_ao, height_to_normal, pack_arm
from .tiling import tile_overlay_axis


def _feather_box_mask(h: int, w: int, x0: int, x1: int, y0: int, y1: int, feather: float) -> np.ndarray:
    m = np.zeros((h, w), dtype=np.float32)
    m[max(0, y0) : min(h, y1), max(0, x0) : min(w, x1)] = 1.0
    if feather > 0.5:
        m = cv2.GaussianBlur(m, (0, 0), sigmaX=feather, sigmaY=feather, borderType=cv2.BORDER_CONSTANT)
    return np.clip(m, 0.0, 1.0)


def _detect_seam_strip_mask(rgb_lin: np.ndarray) -> tuple[np.ndarray, dict]:
    """Vertical double-felled seam down the center of sail_seam.jpg."""
    h, w, _ = rgb_lin.shape
    lum = linear_luminance(rgb_lin)
    # Strong vertical edge/valley response down the sewn lap & stitch rows
    col_var = np.std(lum - _blur(lum, 6.0, wrap_x=False, wrap_y=True), axis=0)
    col_var_s = cv2.GaussianBlur(col_var[None, :], (0, 0), sigmaX=6.0)[0]
    # Center search near middle 40%
    mid_lo, mid_hi = int(w * 0.30), int(w * 0.70)
    cx = mid_lo + int(np.argmax(col_var_s[mid_lo:mid_hi]))
    # Find extent around cx where seam/stitches stand above background canvas variance
    bg_var = float(np.median(np.concatenate([col_var_s[: int(w * 0.25)], col_var_s[int(w * 0.75) :]])))
    thr = bg_var + 0.22 * (float(col_var_s[cx]) - bg_var)
    left = cx
    while left > int(w * 0.20) and col_var_s[left] > thr:
        left -= 1
    right = cx
    while right < int(w * 0.80) and col_var_s[right] > thr:
        right += 1
    # Add modest padding for the stitched lap ridge + soft feather
    pad = max(16, int(round(w * 0.018)))
    x0 = max(int(w * 0.20), left - pad)
    x1 = min(int(w * 0.80), right + pad)

    xs = np.arange(w, dtype=np.float32)[None, :]
    feather = 18.0
    left_ramp = np.clip((xs - (x0 - feather)) / feather, 0.0, 1.0)
    right_ramp = np.clip(((x1 + feather) - xs) / feather, 0.0, 1.0)
    mask = np.broadcast_to(np.minimum(left_ramp, right_ramp), (h, w)).copy()
    bounds = {"u": [round((x0 - feather) / w, 4), round((x1 + feather) / w, 4)], "v": [0.0, 1.0]}
    return mask.astype(np.float32), bounds


def _detect_reef_band_mask(rgb_lin: np.ndarray) -> tuple[np.ndarray, dict]:
    """Horizontal sewn reef reinforcing band + eyelets + dangling knotted reef points."""
    h, w, _ = rgb_lin.shape
    lum = linear_luminance(rgb_lin)
    # Compute deviation from bare canvas at top/bottom 20%
    bg_rows = np.concatenate([lum[: int(h * 0.20)], lum[int(h * 0.80) :]], axis=0)
    bg_mean = float(np.median(bg_rows))
    bg_std = float(np.std(bg_rows)) + 1e-4

    # High local contrast & darkness mark the band stitching, eyelets, and cords
    local_dev = np.abs(lum - bg_mean) / bg_std
    grad = np.hypot(
        cv2.Sobel(lum, cv2.CV_32F, 1, 0, ksize=3, borderType=cv2.BORDER_REFLECT_101),
        cv2.Sobel(lum, cv2.CV_32F, 0, 1, ksize=3, borderType=cv2.BORDER_REFLECT_101),
    )
    grad_bg = float(np.percentile(np.concatenate([grad[: int(h * 0.20)], grad[int(h * 0.80) :]], axis=0), 90.0)) + 1e-4
    feat = np.maximum(local_dev * 0.45, grad / grad_bg * 0.65)
    row_prof = np.percentile(feat, 85.0, axis=1).astype(np.float32)
    row_s = cv2.GaussianBlur(row_prof[:, None], (1, 15), 0.0, sigmaY=3.0)[:, 0]

    # Locate the central horizontal reef band & cord tips
    mid_lo, mid_hi = int(h * 0.25), int(h * 0.78)
    peak_y = mid_lo + int(np.argmax(row_s[mid_lo:mid_hi]))
    bg_level = float(np.median(np.concatenate([row_s[: int(h * 0.20)], row_s[int(h * 0.80) :]])))
    thr = bg_level + 0.16 * (float(row_s[peak_y]) - bg_level)

    top = peak_y
    while top > int(h * 0.22) and row_s[top] > thr:
        top -= 1
    bot = peak_y
    while bot < int(h * 0.80) and row_s[bot] > thr:
        bot += 1
    pad = max(14, int(round(h * 0.015)))
    y0 = max(int(h * 0.20), top - pad)
    y1 = min(int(h * 0.82), bot + pad)

    ys = np.arange(h, dtype=np.float32)[:, None]
    feather = 18.0
    top_ramp = np.clip((ys - (y0 - feather)) / feather, 0.0, 1.0)
    bot_ramp = np.clip(((y1 + feather) - ys) / feather, 0.0, 1.0)
    mask = np.broadcast_to(np.minimum(top_ramp, bot_ramp), (h, w)).copy()
    bounds = {"u": [0.0, 1.0], "v": [round((y0 - feather) / h, 4), round((y1 + feather) / h, 4)]}
    return mask.astype(np.float32), bounds


def _detect_patch_decal_mask(rgb_lin: np.ndarray) -> tuple[np.ndarray, dict]:
    """Isolated central rectangular sewn canvas repair patch (non-repeating decal)."""
    h, w, _ = rgb_lin.shape
    lum = linear_luminance(rgb_lin)
    # Blanket-stitch borders of the central patch have very strong local gradient & dark stitch valleys!
    bth = _morph_blackhat(lum, 5, wrap=False)
    grad = np.hypot(
        cv2.Sobel(lum, cv2.CV_32F, 1, 0, ksize=3, borderType=cv2.BORDER_REFLECT_101),
        cv2.Sobel(lum, cv2.CV_32F, 0, 1, ksize=3, borderType=cv2.BORDER_REFLECT_101),
    )
    edge_score = _norm01(bth, 50.0, 99.2) * 0.65 + _norm01(grad, 50.0, 99.2) * 0.35

    # Restrict search to central region [0.18..0.82] so outer stains/canvas folds aren't mistaken for patch box
    y_lo, y_hi = int(h * 0.20), int(h * 0.80)
    x_lo, x_hi = int(w * 0.18), int(w * 0.82)
    sub = edge_score[y_lo:y_hi, x_lo:x_hi]

    # Project rows and cols to locate the 4 stitched edges of the rectangle cleanly
    row_e = sub.mean(axis=1)
    col_e = sub.mean(axis=0)
    cy = len(row_e) // 2
    cx = len(col_e) // 2
    top_edge = y_lo + int(np.argmax(row_e[:cy]))
    bot_edge = y_lo + cy + int(np.argmax(row_e[cy:]))
    left_edge = x_lo + int(np.argmax(col_e[:cx]))
    right_edge = x_lo + cx + int(np.argmax(col_e[cx:]))

    # Sanity guard in case of unusual crop
    if bot_edge - top_edge < h * 0.15:
        top_edge, bot_edge = int(h * 0.34), int(h * 0.66)
    if right_edge - left_edge < w * 0.18:
        left_edge, right_edge = int(w * 0.30), int(w * 0.70)

    # Pad tightly outside the blanket stitches + crisp feather to zero
    pad = max(8, int(round(w * 0.010)))
    x0, x1 = max(24, left_edge - pad), min(w - 24, right_edge + pad)
    y0, y1 = max(24, top_edge - pad), min(h - 24, bot_edge + pad)

    feather = 8.0
    mask = _feather_box_mask(h, w, x0, x1, y0, y1, feather=feather)
    # Zero out outer 24px margin strictly so decal never bleeds across UV border
    border_clear = 24
    mask[:border_clear, :] = 0.0
    mask[-border_clear:, :] = 0.0
    mask[:, :border_clear] = 0.0
    mask[:, -border_clear:] = 0.0
    bounds = {
        "u": [round(max(0.0, (x0 - feather) / w), 4), round(min(1.0, (x1 + feather) / w), 4)],
        "v": [round(max(0.0, (y0 - feather) / h), 4), round(min(1.0, (y1 + feather) / h), 4)],
    }
    return mask.astype(np.float32), bounds


def process_overlay(rgb_lin_raw: np.ndarray, spec: dict) -> dict:
    """Build delighted diff, structure normal, ARM, grayscale mask, and metadata for one sail overlay."""
    mode = spec["overlay_mode"]
    h, w, _ = rgb_lin_raw.shape
    wrap_x = mode == "strip_h"
    wrap_y = mode == "strip_v"

    # 1. Detect initial feature mask on raw photo to separate bare canvas background
    if mode == "strip_v":
        mask, bounds = _detect_seam_strip_mask(rgb_lin_raw)
    elif mode == "strip_h":
        mask, bounds = _detect_reef_band_mask(rgb_lin_raw)
    elif mode == "decal":
        mask, bounds = _detect_patch_decal_mask(rgb_lin_raw)
    else:
        raise ValueError(f"Unknown overlay_mode: {mode}")

    bg_mask = np.clip(1.0 - mask, 0.0, 1.0)

    # 2. Delight using background canvas pixels so the surround matches base sailcloth evenly
    delighted = delight_linear(rgb_lin_raw, mode="overlay_plane", sigma=96.0, bg_mask=bg_mask)

    # 3. Tile along the repeating strip axis (Y for sail_seam, X for sail_reef; none for sail_patch)
    if mode == "strip_v":
        delighted = tile_overlay_axis(delighted, axis="y")
        mask, bounds = _detect_seam_strip_mask(delighted)
    elif mode == "strip_h":
        delighted = tile_overlay_axis(delighted, axis="x")
        mask, bounds = _detect_reef_band_mask(delighted)

    # 4. Structure-driven height for sewn cloth features:
    #    raised cloth lap/band/patch + raised stitch threads + deep eyelet holes & fold creases
    lum = linear_luminance(delighted)
    crevices = _norm01(_morph_blackhat(lum, 6, wrap=False), 48.0, 99.2)
    fine_hp = _local_norm_highpass(lum, 3.5, 14.0, wrap_x=wrap_x, wrap_y=wrap_y)
    med_hp = _local_norm_highpass(lum, 14.0, 36.0, wrap_x=wrap_x, wrap_y=wrap_y)

    # Base raised thickness under the sewn feature (smoothly follows mask so lip edges catch raking sun!)
    layer_lift = np.clip(mask * 1.15, 0.0, 1.0)
    raw_h = 0.50 + 0.24 * layer_lift + 0.16 * med_hp * mask + 0.14 * fine_hp * mask - 0.42 * crevices * mask
    height = np.clip(raw_h, 0.0, 1.0).astype(np.float32)
    # Flatten height outside mask to exact 0.50 so normal map is neutral (128, 128, 255) outside mask
    height = 0.50 * (1.0 - mask) + height * mask

    nor_u8 = height_to_normal(height, strength=float(spec.get("normal_strength", 2.8)), wrap_x=wrap_x, wrap_y=wrap_y)
    ao = height_to_ao(
        height,
        strength=float(spec.get("ao_strength", 0.60)),
        wrap_x=wrap_x,
        wrap_y=wrap_y,
        extra_cavity=crevices * mask,
    )
    # Outside mask, AO is neutral 1.0
    ao = 1.0 * (1.0 - mask) + ao * mask

    r_lo, r_hi = float(spec["roughness_range"][0]), float(spec["roughness_range"][1])
    roughness = (r_lo + (r_hi - r_lo) * np.clip(0.40 + 0.45 * crevices * mask + 0.15 * (1.0 - height), 0.0, 1.0)).astype(
        np.float32
    )
    arm_u8 = pack_arm(ao, roughness, metal=0.0)
    diff_u8 = linear_to_u8(delighted)
    mask_u8 = np.clip(np.rint(mask * 255.0), 0.0, 255.0).astype(np.uint8)

    meta = {
        "about": spec["about"],
        "overlay": spec["name"],
        "mode": mode,
        "repeat": {"u": bool(wrap_x), "v": bool(wrap_y)},
        "size": float(spec["size"]),
        "textureSize": int(spec.get("textureSize", w)),
        "activeBounds": bounds,
        "files": {
            "diff": f"{spec['name']}_diff.webp",
            "nor": f"{spec['name']}_nor.webp",
            "arm": f"{spec['name']}_arm.webp",
            "mask": f"{spec['name']}_mask.webp",
        },
        "blend": {
            "color": "alpha_over",
            "normal": "reoriented_rnm",
            "arm": "alpha_over",
        },
    }
    return {
        "diff": diff_u8,
        "nor": nor_u8,
        "arm": arm_u8,
        "mask": mask_u8,
        "meta": meta,
    }


def extract_foam_mask(rgb_lin_tiled: np.ndarray) -> np.ndarray:
    """Extract clean 8-bit opacity mask from tiled foam_lace (white foam web on black)."""
    lum = linear_luminance(rgb_lin_tiled)
    # Soft noise floor removal on black water holes
    mask = np.clip((lum - 0.015) / max(float(np.percentile(lum, 99.0)) - 0.015, 0.1), 0.0, 1.0)
    return np.clip(np.rint(np.power(mask, 0.80) * 255.0), 0.0, 255.0).astype(np.uint8)
