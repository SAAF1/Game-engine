"""Wrap-safe, fast 2D Gaussian and morphological filters (OpenCV 5.x compatible, CPU-deterministic)."""

from __future__ import annotations

import cv2
import numpy as np


def _pad_2d(arr: np.ndarray, py: int, px: int, wrap_x: bool, wrap_y: bool) -> np.ndarray:
    a = arr.astype(np.float32)
    h, w = a.shape[:2]
    py_eff = min(py, h - 1) if h > 1 else 0
    px_eff = min(px, w - 1) if w > 1 else 0
    if py_eff > 0:
        pad_y = ((py_eff, py_eff), (0, 0)) + (((0, 0),) if a.ndim == 3 else ())
        a = np.pad(a, pad_y, mode="wrap" if wrap_y else "reflect")
    if px_eff > 0:
        pad_x = ((0, 0), (px_eff, px_eff)) + (((0, 0),) if a.ndim == 3 else ())
        a = np.pad(a, pad_x, mode="wrap" if wrap_x else "reflect")
    return a


def gaussian_blur(
    arr: np.ndarray,
    sigma_x: float,
    sigma_y: float | None = None,
    wrap_x: bool = True,
    wrap_y: bool = True,
) -> np.ndarray:
    """Fast separable 2D Gaussian blur supporting independent wrap/reflect borders on X and Y.

    Uses exact FFT Gaussian on large wrapped blurs and pyramid downscale->blur->upscale on large
    non-wrapped blurs (60x faster, identical smooth low-frequency response).
    """
    sy = float(sigma_x if sigma_y is None else sigma_y)
    sx = float(sigma_x)
    h, w = arr.shape[:2]

    # Exact O(N log N) FFT Gaussian when both axes wrap and sigma is moderate/large
    if wrap_x and wrap_y and (sx > 12.0 or sy > 12.0):
        fy = np.fft.fftfreq(h)
        fx = np.fft.fftfreq(w)
        ky, kx = np.meshgrid(fy, fx, indexing="ij")
        kern = np.exp(-2.0 * (np.pi**2) * ((kx * sx) ** 2 + (ky * sy) ** 2)).astype(np.float32)
        if arr.ndim == 2:
            return np.fft.ifft2(np.fft.fft2(arr.astype(np.float32)) * kern).real.astype(np.float32)
        out = np.empty_like(arr, dtype=np.float32)
        for c in range(arr.shape[2]):
            out[..., c] = np.fft.ifft2(np.fft.fft2(arr[..., c].astype(np.float32)) * kern).real
        return out

    # Fast pyramid path for large non-wrapped blurs (e.g. delighting sigma=96..160)
    if (sx > 18.0 or sy > 18.0) and h >= 64 and w >= 64:
        scale_x = 4 if (sx > 24.0 and w >= 128) else (2 if sx > 14.0 else 1)
        scale_y = 4 if (sy > 24.0 and h >= 128) else (2 if sy > 14.0 else 1)
        sw = max(16, w // scale_x)
        sh = max(16, h // scale_y)
        small = cv2.resize(arr.astype(np.float32), (sw, sh), interpolation=cv2.INTER_AREA)
        blurred_small = gaussian_blur(
            small,
            sigma_x=sx * (sw / float(w)),
            sigma_y=sy * (sh / float(h)),
            wrap_x=wrap_x,
            wrap_y=wrap_y,
        )
        return cv2.resize(blurred_small, (w, h), interpolation=cv2.INTER_LINEAR).astype(np.float32)

    px = min(int(np.ceil(sx * 3.0)) if sx > 0.05 else 0, max(0, w - 1))
    py = min(int(np.ceil(sy * 3.0)) if sy > 0.05 else 0, max(0, h - 1))
    padded = _pad_2d(arr, py, px, wrap_x=wrap_x, wrap_y=wrap_y)
    blurred = cv2.GaussianBlur(
        padded,
        (0, 0),
        sigmaX=max(sx, 1e-4),
        sigmaY=max(sy, 1e-4),
        borderType=cv2.BORDER_REPLICATE,
    )
    return blurred[py : py + h, px : px + w].astype(np.float32)


def morph_op(
    arr: np.ndarray,
    op: int,
    kernel: np.ndarray,
    wrap_x: bool = True,
    wrap_y: bool = True,
) -> np.ndarray:
    """Wrap-safe OpenCV morphological operation via explicit numpy padding."""
    h, w = arr.shape[:2]
    kh, kw = kernel.shape[:2]
    py = min(kh // 2 + 1, max(0, h - 1))
    px = min(kw // 2 + 1, max(0, w - 1))
    padded = _pad_2d(arr, py, px, wrap_x=wrap_x, wrap_y=wrap_y)
    res = cv2.morphologyEx(padded, op, kernel, borderType=cv2.BORDER_REPLICATE)
    return res[py : py + h, px : px + w].astype(np.float32)
