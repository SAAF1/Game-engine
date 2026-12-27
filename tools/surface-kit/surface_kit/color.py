"""Linear-light color conversion and illumination delighting."""

from __future__ import annotations

import cv2
import numpy as np


def srgb_to_linear(rgb: np.ndarray) -> np.ndarray:
    """Convert float32 sRGB [0, 1] to linear light [0, 1] (IEC 61966-2-1)."""
    c = np.clip(rgb.astype(np.float32), 0.0, 1.0)
    return np.where(c <= 0.04045, c / 12.92, np.power((c + 0.055) / 1.055, 2.4)).astype(np.float32)


def linear_to_srgb(rgb: np.ndarray) -> np.ndarray:
    """Convert float32 linear light [0, 1] to sRGB [0, 1] (IEC 61966-2-1)."""
    c = np.clip(rgb.astype(np.float32), 0.0, 1.0)
    return np.where(c <= 0.0031308, c * 12.92, 1.055 * np.power(np.maximum(c, 1e-12), 1.0 / 2.4) - 0.055).astype(
        np.float32
    )


def u8_to_linear(rgb_u8: np.ndarray) -> np.ndarray:
    return srgb_to_linear(rgb_u8.astype(np.float32) / 255.0)


def linear_to_u8(rgb_lin: np.ndarray) -> np.ndarray:
    srgb = linear_to_srgb(rgb_lin)
    return np.clip(np.rint(srgb * 255.0), 0.0, 255.0).astype(np.uint8)


def linear_luminance(rgb_lin: np.ndarray) -> np.ndarray:
    return (0.2126 * rgb_lin[..., 0] + 0.7152 * rgb_lin[..., 1] + 0.0722 * rgb_lin[..., 2]).astype(np.float32)


def _fit_plane(field: np.ndarray, weight: np.ndarray | None = None) -> np.ndarray:
    """Least-squares 2D linear plane fit a*x + b*y + c."""
    h, w = field.shape
    ys = np.linspace(-1.0, 1.0, h, dtype=np.float64)[:, None]
    xs = np.linspace(-1.0, 1.0, w, dtype=np.float64)[None, :]
    x_grid = np.broadcast_to(xs, (h, w)).ravel()
    y_grid = np.broadcast_to(ys, (h, w)).ravel()
    ones = np.ones(h * w, dtype=np.float64)
    A = np.stack([x_grid, y_grid, ones], axis=1)
    b = field.astype(np.float64).ravel()
    if weight is not None:
        w_sqrt = np.sqrt(np.clip(weight.astype(np.float64).ravel(), 0.0, 1.0))
        A = A * w_sqrt[:, None]
        b = b * w_sqrt
    coeffs, _, _, _ = np.linalg.lstsq(A, b, rcond=None)
    plane = coeffs[0] * xs + coeffs[1] * ys + coeffs[2]
    return plane.astype(np.float32)


from .filters import gaussian_blur


def _gaussian(img: np.ndarray, sigma_x: float, sigma_y: float | None = None, wrap: bool = False) -> np.ndarray:
    return gaussian_blur(img, sigma_x=sigma_x, sigma_y=sigma_y, wrap_x=wrap, wrap_y=wrap)


def _periodic_fft_flatten(
    rgb_lin: np.ndarray,
    max_k: float = 3.0,
    strength: float = 0.85,
    preserve_y: bool = False,
) -> np.ndarray:
    """Attenuate very-low-frequency periodic spatial waves (1..max_k cycles/tile) in log-luminance & chroma.

    Eliminates macroscopic bright/dark blotches that betray a 4x4 repeat from afar,
    while keeping all medium and fine detail untouched.
    """
    h, w, _ = rgb_lin.shape
    eps = 1e-4
    lum = linear_luminance(rgb_lin)
    log_y = np.log(lum + eps)

    fy = np.fft.fftfreq(h) * h
    fx = np.fft.fftfreq(w) * w
    ky, kx = np.meshgrid(fy, fx, indexing="ij")
    if preserve_y:
        # Only flatten horizontal low-frequency waves (kx != 0) so horizontal plank/wrack bands stay intact.
        r2 = (kx / max_k) ** 2 + (ky / (max_k * 0.75)) ** 2
        mask = np.exp(-0.5 * r2)
        mask[:, 0] = 0.0  # preserve pure vertical (kx=0) profile
    else:
        r2 = (kx / max_k) ** 2 + (ky / max_k) ** 2
        mask = np.exp(-0.5 * r2)
    mask[0, 0] = 0.0  # preserve DC mean

    F = np.fft.fft2(log_y)
    low_y = np.fft.ifft2(F * mask).real.astype(np.float32)
    gain = np.exp(-strength * low_y)
    # Re-center mean luminance
    out = rgb_lin * gain[..., None]

    # Gentle chroma low-frequency drift stabilization (r <= max_k * 0.8)
    chroma_mask = np.exp(-0.5 * ((kx / (max_k * 0.8)) ** 2 + (ky / (max_k * 0.8)) ** 2))
    if preserve_y:
        chroma_mask[:, 0] = 0.0
    chroma_mask[0, 0] = 0.0
    for c in range(3):
        ratio = np.log((out[..., c] + eps) / (linear_luminance(out) + eps))
        low_c = np.fft.ifft2(np.fft.fft2(ratio) * chroma_mask).real.astype(np.float32)
        out[..., c] *= np.exp(-0.55 * strength * low_c)

    # Restore exact mean luminance of input
    mean_in = float(lum.mean())
    mean_out = float(linear_luminance(out).mean())
    if mean_out > 1e-6:
        out *= mean_in / mean_out
    return np.clip(out, 0.0, 1.0)


def delight_linear(
    rgb_lin: np.ndarray,
    mode: str = "isotropic",
    sigma: float = 110.0,
    strength: float = 0.90,
    boards: list[list[float]] | None = None,
    bg_mask: np.ndarray | None = None,
) -> np.ndarray:
    """Remove low-frequency lighting gradients from linear-light RGB."""
    h, w, _ = rgb_lin.shape
    eps = 1e-4
    lum = linear_luminance(rgb_lin)
    log_y = np.log(lum + eps)

    if mode == "mask_bright":
        # Foam on black: flatten illumination ONLY over bright foam pixels via normalized convolution.
        w_foam = np.clip((lum - 0.06) / 0.14, 0.0, 1.0).astype(np.float32)
        num = _gaussian(log_y * w_foam, sigma)
        den = _gaussian(w_foam, sigma) + 1e-4
        low = num / den
        mean_foam = float((log_y * w_foam).sum() / (w_foam.sum() + 1e-6))
        gain = np.exp(-0.70 * (low - mean_foam) * w_foam)
        return np.clip(rgb_lin * gain[..., None], 0.0, 1.0)

    if mode == "band_x":
        # Horizontal band (weed_line): flatten illumination along X only, preserving vertical band structure.
        row_low = _gaussian(log_y, sigma_x=sigma, sigma_y=max(4.0, sigma * 0.12))
        row_mean = log_y.mean(axis=1, keepdims=True)
        gain = np.exp(-strength * (row_low - row_mean))
        out = rgb_lin * gain[..., None]
        # Subtle chroma drift removal along X
        for c in range(3):
            ratio = np.log((out[..., c] + eps) / (linear_luminance(out) + eps))
            c_low = _gaussian(ratio, sigma_x=sigma * 1.4, sigma_y=max(6.0, sigma * 0.15))
            c_mean = ratio.mean(axis=1, keepdims=True)
            out[..., c] *= np.exp(-0.55 * (c_low - c_mean))
        return np.clip(out, 0.0, 1.0)

    if mode == "overlay_plane":
        # Fit 2D plane to background sailcloth pixels outside the feature so overlay matches base canvas.
        plane = _fit_plane(log_y, weight=bg_mask)
        ref = float((log_y * bg_mask).sum() / (bg_mask.sum() + 1e-6)) if bg_mask is not None else float(log_y.mean())
        gain = np.exp(-(plane - ref))
        out = rgb_lin * gain[..., None]
        # Remove subtle broad shading outside the feature
        if bg_mask is not None:
            num = _gaussian(np.log(linear_luminance(out) + eps) * bg_mask, sigma * 1.1)
            den = _gaussian(bg_mask, sigma * 1.1) + 1e-4
            low = num / den
            ref2 = float((np.log(linear_luminance(out) + eps) * bg_mask).sum() / (bg_mask.sum() + 1e-6))
            out *= np.exp(-0.65 * (low - ref2))[..., None]
        return np.clip(out, 0.0, 1.0)

    if mode == "planks":
        # Remove 2D ramp + horizontal drift along grain + equalize overly dark/bright planks gently.
        plane = _fit_plane(log_y)
        log_flat = log_y - 0.9 * (plane - float(plane.mean()))
        out = rgb_lin * np.exp(-0.9 * (plane - float(plane.mean())))[..., None]
        # Horizontal low-pass along grain (preserve vertical caulk seams!)
        h_low = _gaussian(log_flat, sigma_x=sigma, sigma_y=3.0)
        h_mean = log_flat.mean(axis=1, keepdims=True)
        out *= np.exp(-strength * (h_low - h_mean))[..., None]
        # Equalize per-board average brightness gently so one shadowed plank doesn't stripe a 4x4 repeat.
        if boards:
            lum_now = linear_luminance(out)
            board_means = []
            for v0, v1 in boards:
                y0, y1 = int(round(v0 * h)), int(round(v1 * h))
                if y1 > y0 + 4:
                    board_means.append(float(np.median(lum_now[y0:y1])))
            if board_means:
                target = float(np.median(board_means))
                row_gain = np.ones((h, 1), dtype=np.float32)
                for (v0, v1), bm in zip(boards, board_means):
                    y0, y1 = int(round(v0 * h)), int(round(v1 * h))
                    g = np.clip((target / max(bm, 1e-4)) ** 0.72, 0.65, 1.55)
                    row_gain[y0:y1, 0] = g
                row_gain = _gaussian(row_gain, sigma_x=1.0, sigma_y=5.0)
                out *= row_gain[..., None]
        # Gentle horizontal chroma stabilization
        for c in range(3):
            ratio = np.log((out[..., c] + eps) / (linear_luminance(out) + eps))
            c_low = _gaussian(ratio, sigma_x=sigma * 1.5, sigma_y=4.0)
            c_mean = ratio.mean(axis=1, keepdims=True)
            out[..., c] *= np.exp(-0.55 * (c_low - c_mean))
        return np.clip(out, 0.0, 1.0)

    # Default: isotropic delighting (cloths, rope, pebbles, rocks, leather, foliage)
    plane = _fit_plane(log_y)
    log_p = log_y - (plane - float(plane.mean()))
    low = _gaussian(log_p, sigma)
    corr = (plane - float(plane.mean())) + strength * (low - float(low.mean()))
    out = rgb_lin * np.exp(-corr)[..., None]

    # Stabilize slow chroma drift across the photo
    lum_out = linear_luminance(out)
    for c in range(3):
        ratio = np.log((out[..., c] + eps) / (lum_out + eps))
        c_low = _gaussian(ratio, sigma * 1.5)
        out[..., c] *= np.exp(-0.65 * (c_low - float(c_low.mean())))

    # Preserve global linear mean luminance
    mean_in = float(lum.mean())
    mean_out = float(linear_luminance(out).mean())
    if mean_out > 1e-6:
        out *= mean_in / mean_out
    return np.clip(out, 0.0, 1.0)


def post_tile_harmonize(rgb_lin: np.ndarray, kind: str) -> np.ndarray:
    """Periodic FFT low-frequency stabilization after tiling so 4x4 repeats show zero macro pattern."""
    if kind == "foam":
        return rgb_lin
    if kind in ("planks", "weed_line"):
        return _periodic_fft_flatten(rgb_lin, max_k=3.2, strength=0.80, preserve_y=True)
    if kind == "leather":
        return _periodic_fft_flatten(rgb_lin, max_k=4.8, strength=0.92, preserve_y=False)
    return _periodic_fft_flatten(rgb_lin, max_k=3.5, strength=0.88, preserve_y=False)
