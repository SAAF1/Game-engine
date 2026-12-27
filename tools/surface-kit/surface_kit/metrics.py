"""Quantitative quality metrics for generated surfaces and masked overlays."""

from __future__ import annotations

import numpy as np


def border_seam_metrics(img_u8: np.ndarray) -> dict[str, float]:
    """Measure border wrap-around step vs interior adjacent-neighbor step (L1 in [0, 1]).

    A seamless tile satisfies `ratio_x <= 1.0` and `ratio_y <= 1.0`.
    """
    a = img_u8.astype(np.float32) / 255.0
    if a.ndim == 2:
        a = a[..., None]
    interior_x = float(np.abs(a[:, 1:, :] - a[:, :-1, :]).mean())
    interior_y = float(np.abs(a[1:, :, :] - a[:-1, :, :]).mean())
    edge_x = float(np.abs(a[:, 0, :] - a[:, -1, :]).mean())
    edge_y = float(np.abs(a[0, :, :] - a[-1, :, :]).mean())
    ratio_x = edge_x / max(interior_x, 1e-6)
    ratio_y = edge_y / max(interior_y, 1e-6)
    return {
        "edge_x": round(edge_x, 6),
        "interior_x": round(interior_x, 6),
        "ratio_x": round(ratio_x, 4),
        "edge_y": round(edge_y, 6),
        "interior_y": round(interior_y, 6),
        "ratio_y": round(ratio_y, 4),
    }


def low_freq_drift_metrics(rgb_u8: np.ndarray, preserve_y: bool = False) -> dict[str, float]:
    """Measure slow illumination drift across the tile via 4x4 macro-cell luminance spread & low-k FFT energy."""
    lum = (
        0.2126 * rgb_u8[..., 0].astype(np.float32)
        + 0.7152 * rgb_u8[..., 1].astype(np.float32)
        + 0.0722 * rgb_u8[..., 2].astype(np.float32)
    ) / 255.0
    h, w = lum.shape
    # 4x4 grid block averages (or 1x4 horizontal blocks when vertical band profile is intentional)
    if preserve_y:
        blocks = lum.reshape(h, 4, w // 4).mean(axis=(0, 2))
    else:
        blocks = lum.reshape(4, h // 4, 4, w // 4).mean(axis=(1, 3)).ravel()
    block_std = float(blocks.std())
    block_range = float(blocks.max() - blocks.min())

    # Periodic FFT energy in low frequencies (1 <= |k| <= 2) vs total AC energy
    F = np.abs(np.fft.fft2(lum - float(lum.mean()))) ** 2
    fy = np.fft.fftfreq(h) * h
    fx = np.fft.fftfreq(w) * w
    ky, kx = np.meshgrid(fy, fx, indexing="ij")
    if preserve_y:
        low_mask = (np.abs(kx) >= 1.0) & (np.abs(kx) <= 2.5) & (np.abs(ky) <= 2.5)
    else:
        r = np.hypot(kx, ky)
        low_mask = (r >= 0.5) & (r <= 2.5)
    total_ac = float(F.sum()) - float(F[0, 0])
    low_share = float(F[low_mask].sum()) / max(total_ac, 1e-8)
    return {
        "macro_block_std": round(block_std, 5),
        "macro_block_range": round(block_range, 5),
        "low_k_energy_share": round(low_share, 5),
    }


def normal_map_metrics(nor_u8: np.ndarray, height_f32: np.ndarray | None = None) -> dict[str, float]:
    """Validate unit normal length, +Z hemisphere, and OpenGL +Y-up green-channel convention."""
    n = (nor_u8.astype(np.float32) / 255.0) * 2.0 - 1.0
    length = np.linalg.norm(n, axis=2)
    out = {
        "len_mean": round(float(length.mean()), 4),
        "len_min": round(float(length.min()), 4),
        "len_max": round(float(length.max()), 4),
        "z_mean": round(float(n[..., 2].mean()), 4),
        "z_min": round(float(n[..., 2].min()), 4),
    }
    if height_f32 is not None:
        dh_dx = np.diff(height_f32.astype(np.float32), axis=1)
        dh_dy = np.diff(height_f32.astype(np.float32), axis=0)
        nx = n[:, :-1, 0]
        ny = n[:-1, :, 1]
        if float(dh_dx.std()) > 1e-6 and float(nx.std()) > 1e-6:
            out["corr_dhdx_r"] = round(float(np.corrcoef(dh_dx.ravel(), nx.ravel())[0, 1]), 4)
        else:
            out["corr_dhdx_r"] = 0.0
        if float(dh_dy.std()) > 1e-6 and float(ny.std()) > 1e-6:
            out["corr_dhdy_g"] = round(float(np.corrcoef(dh_dy.ravel(), ny.ravel())[0, 1]), 4)
        else:
            out["corr_dhdy_g"] = 0.0
    return out


def overlay_mask_metrics(mask_u8: np.ndarray, mode: str, diff_u8: np.ndarray | None = None) -> dict[str, float]:
    """Check that masked overlay cleanly fades to 0 on non-repeating borders and covers the feature."""
    m = mask_u8.astype(np.float32) / 255.0
    coverage = float((m > 0.5).mean())
    left_max = float(m[:, :4].max())
    right_max = float(m[:, -4:].max())
    top_max = float(m[:4, :].max())
    bot_max = float(m[-4:, :].max())

    target = diff_u8 if diff_u8 is not None else mask_u8
    if mode == "strip_v":
        non_repeat_border_max = max(left_max, right_max)
        seam = border_seam_metrics(target)
        repeat_ratio = seam["ratio_y"]
    elif mode == "strip_h":
        non_repeat_border_max = max(top_max, bot_max)
        seam = border_seam_metrics(target)
        repeat_ratio = seam["ratio_x"]
    else:
        non_repeat_border_max = max(left_max, right_max, top_max, bot_max)
        repeat_ratio = 0.0

    return {
        "coverage": round(coverage, 4),
        "non_repeat_border_max": round(non_repeat_border_max, 4),
        "repeat_axis_ratio": round(repeat_ratio, 4),
    }


def tiling_periodicity_metrics(rgb_u8: np.ndarray) -> dict[str, float]:
    """Detect artificial half-period cloning / checkerboard periodicity spikes in organic tiles.

    Computes the normalized luminance autocorrelation at half-tile offsets `(H/2, 0)`, `(0, W/2)`,
    and `(H/2, W/2)`. A genuine single-period natural photo tile has near-zero correlation at
    half-tile shift, whereas a naive center-cloned or 2x-tiled image spikes sharply positive.
    """
    lum = (
        0.2126 * rgb_u8[..., 0].astype(np.float32)
        + 0.7152 * rgb_u8[..., 1].astype(np.float32)
        + 0.0722 * rgb_u8[..., 2].astype(np.float32)
    ) / 255.0
    z = lum - float(lum.mean())
    denom = float(np.sum(z * z)) + 1e-8
    h, w = z.shape

    def shift_corr(dy: int, dx: int) -> float:
        return float(np.sum(z * np.roll(np.roll(z, dy, axis=0), dx, axis=1)) / denom)

    cx = shift_corr(0, w // 2)
    cy = shift_corr(h // 2, 0)
    cd = shift_corr(h // 2, w // 2)
    return {
        "half_shift_corr_x": round(cx, 4),
        "half_shift_corr_y": round(cy, 4),
        "half_shift_corr_diag": round(cd, 4),
        "max_half_shift_corr": round(max(cx, cy, cd), 4),
    }
