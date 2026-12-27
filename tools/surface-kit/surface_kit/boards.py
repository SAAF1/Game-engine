"""Plank seam detection and [0, 1] board strip extraction."""

from __future__ import annotations

import cv2
import numpy as np

from .color import linear_luminance
from .filters import gaussian_blur, morph_op


def detect_horizontal_seams(
    rgb_lin: np.ndarray,
    expected_boards: int | None = None,
) -> tuple[list[float], list[list[float]], np.ndarray]:
    """Detect horizontal caulked plank seams and return (seam_centers_px, boards_0_to_1, seam_mask_f32).

    `boards` follows assets/surfaces/deck.surface.json: each entry is [from, to] in [0, 1],
    trimmed inside the caulked seam margin so a single plank mesh doesn't show the dark seam.
    """
    h, w, _ = rgb_lin.shape
    lum = linear_luminance(rgb_lin)
    row_prof = np.median(lum, axis=1).astype(np.float32)

    # Local dark-valley score (immune to broad vertical illumination drift!):
    # morphological closing along the 1D row profile bridges dark seams of width <= 25px.
    k = max(17, (h // 32) | 1)
    kernel = np.ones((k, 1), dtype=np.uint8)
    closed = morph_op(row_prof[:, None], cv2.MORPH_CLOSE, kernel, wrap_x=False, wrap_y=True)[:, 0]
    valley = np.maximum(0.0, closed - row_prof)

    # Smooth slightly to locate seam centers cleanly
    valley_s = gaussian_blur(valley[:, None], sigma_x=0.01, sigma_y=1.2, wrap_x=False, wrap_y=True)[:, 0]

    # Pick interior seam peaks (excluding top/bottom 4% edge seam which wraps at 0 and 1)
    edge_margin = int(round(h * 0.045))
    if expected_boards is not None and expected_boards >= 2:
        n_interior = expected_boards - 1
        centers: list[float] = []
        # Search near each expected evenly-spaced seam (+/- 8% of height)
        step = h / float(expected_boards)
        win = int(round(h * 0.07))
        for i in range(1, n_interior + 1):
            guess = int(round(i * step))
            lo = max(edge_margin, guess - win)
            hi = min(h - edge_margin, guess + win)
            local_idx = lo + int(np.argmax(valley_s[lo:hi]))
            # Sub-pixel quadratic refinement
            if 0 < local_idx < h - 1:
                y0, y1, y2 = float(valley_s[local_idx - 1]), float(valley_s[local_idx]), float(valley_s[local_idx + 1])
                denom = (y0 - 2.0 * y1 + y2)
                delta = 0.5 * (y0 - y2) / denom if abs(denom) > 1e-8 else 0.0
                centers.append(local_idx + float(np.clip(delta, -0.5, 0.5)))
            else:
                centers.append(float(local_idx))
    else:
        # Automatic peak picking for arbitrary plank count
        thr = float(valley_s.mean() + 1.5 * valley_s.std())
        min_sep = max(32, h // 16)
        cand = []
        for y in range(edge_margin, h - edge_margin):
            if valley_s[y] > thr and valley_s[y] >= valley_s[y - 1] and valley_s[y] >= valley_s[y + 1]:
                cand.append((float(valley_s[y]), y))
        cand.sort(reverse=True)
        chosen: list[int] = []
        for _, y in cand:
            if all(abs(y - cy) >= min_sep for cy in chosen):
                chosen.append(y)
        centers = [float(y) for y in sorted(chosen)]

    # Measure seam half-width per seam and build crisp 2D seam mask (including border seam at 0/H)
    all_seams = [0.0] + centers + [float(h)]
    boards: list[list[float]] = []
    seam_mask = np.zeros((h, w), dtype=np.float32)

    # Per-pixel local vertical valley detector for accurate irregular caulked seam edges
    k2d = cv2.getStructuringElement(cv2.MORPH_RECT, (1, 21))
    lum_closed = morph_op(lum, cv2.MORPH_CLOSE, k2d, wrap_x=True, wrap_y=True)
    pix_valley = np.maximum(0.0, lum_closed - lum)
    v_scale = max(float(np.percentile(pix_valley, 99.0)), 1e-4)
    pix_valley_norm = np.clip(pix_valley / v_scale, 0.0, 1.0)

    # Mark bands around each detected seam center
    ys = np.arange(h, dtype=np.float32)[:, None]
    for s in all_seams:
        # Periodic vertical distance to seam center
        d = np.minimum(np.abs(ys - s), h - np.abs(ys - s))
        band = np.exp(-0.5 * (d / 5.5) ** 2)
        seam_mask = np.maximum(seam_mask, band * (0.45 + 0.55 * pix_valley_norm))

    # Trim each board inside its seam margin (~0.008–0.012 on each side, matching deck.surface.json's 0.006..0.012)
    margin = 0.010
    for i in range(len(all_seams) - 1):
        v0 = all_seams[i] / float(h) + margin
        v1 = all_seams[i + 1] / float(h) - margin
        v0 = round(float(np.clip(v0, 0.004, 0.992)), 4)
        v1 = round(float(np.clip(v1, v0 + 0.02, 0.996)), 4)
        boards.append([v0, v1])

    return centers, boards, np.clip(seam_mask, 0.0, 1.0).astype(np.float32)
