"""Phase-locked seamless tiling with minimum-error DP seam quilting and 2-band blending."""

from __future__ import annotations

import cv2
import numpy as np

from .color import linear_luminance


def detect_periodic_freqs(lum: np.ndarray, kind: str) -> tuple[float | None, float | None]:
    """Detect dominant weave/rope/knit spatial frequencies (cycles per image) from 2D FFT."""
    h, w = lum.shape
    work = lum.astype(np.float32) - float(lum.mean())
    win = np.outer(np.hanning(h), np.hanning(w)).astype(np.float32)
    F = np.abs(np.fft.fftshift(np.fft.fft2(work * win)))
    cy, cx = h // 2, w // 2
    yy, xx = np.ogrid[:h, :w]

    def refine_1d(vals: np.ndarray, idx: int) -> float:
        if 0 < idx < len(vals) - 1:
            a, b, c = float(vals[idx - 1]), float(vals[idx]), float(vals[idx + 1])
            d = a - 2.0 * b + c
            if abs(d) > 1e-8:
                return idx + float(np.clip(0.5 * (a - c) / d, -0.5, 0.5))
        return float(idx)

    if kind == "plain_weave":
        # Warp peak along horizontal axis (ky ~ 0, kx in 30..360)
        band_x = F[cy - 6 : cy + 7, cx + 30 : min(w - 2, cx + 360)].max(axis=0)
        ix = int(np.argmax(band_x))
        fx = 30.0 + refine_1d(band_x, ix)

        # Weft peak along vertical axis (kx ~ 0, ky in 30..360)
        band_y = F[cy + 30 : min(h - 2, cy + 360), cx - 6 : cx + 7].max(axis=1)
        iy = int(np.argmax(band_y))
        fy = 30.0 + refine_1d(band_y, iy)
        return fx, fy

    if kind == "rope":
        # Vertical ropes: strong peak along horizontal axis (kx in 10..60)
        band_x = F[cy - 4 : cy + 5, cx + 10 : cx + 60].max(axis=0)
        ix = int(np.argmax(band_x))
        fx = 10.0 + refine_1d(band_x, ix)
        return fx, None

    if kind == "rib_knit":
        band_x = F[cy - 6 : cy + 7, cx + 20 : cx + 120].max(axis=0)
        ix = int(np.argmax(band_x))
        fx = 20.0 + refine_1d(band_x, ix)
        band_y = F[cy + 20 : cy + 120, cx - 6 : cx + 7].max(axis=1)
        iy = int(np.argmax(band_y))
        fy = 20.0 + refine_1d(band_y, iy)
        return fx, fy

    if kind == "twill_weave":
        # Diagonal twill peak in first/fourth quadrant (r in 25..220)
        r2 = (yy - cy) ** 2 + (xx - cx) ** 2
        mask = (r2 >= 25**2) & (r2 <= 220**2) & (xx > cx + 10) & (np.abs(yy - cy) > 10)
        idx = int(np.argmax(F * mask))
        py, px = divmod(idx, w)
        return float(abs(px - cx)), float(abs(py - cy))

    return None, None


def phase_align_crop(img: np.ndarray, fx: float | None, fy: float | None) -> np.ndarray:
    """Crop to an exact integer number of periods (>= 88% of frame) and resize back so threads wrap in phase."""
    h, w = img.shape[:2]
    new_w, new_h = w, h

    if fx is not None and fx >= 8.0:
        period_x = w / fx
        n_x = int(np.floor(w / period_x))
        cand_w = int(round(n_x * period_x))
        if cand_w >= int(0.88 * w) and cand_w <= w:
            new_w = cand_w

    if fy is not None and fy >= 8.0:
        period_y = h / fy
        n_y = int(np.floor(h / period_y))
        cand_h = int(round(n_y * period_y))
        if cand_h >= int(0.88 * h) and cand_h <= h:
            new_h = cand_h

    if new_w == w and new_h == h:
        return img

    y0 = (h - new_h) // 2
    x0 = (w - new_w) // 2
    cropped = img[y0 : y0 + new_h, x0 : x0 + new_w]
    return cv2.resize(cropped, (w, h), interpolation=cv2.INTER_CUBIC).astype(img.dtype)


def _min_error_vertical_path(err: np.ndarray, periodic_y: bool = False) -> np.ndarray:
    """Efros-Freeman minimum-cost vertical seam path through `err` (H, W_strip).

    If `periodic_y=True`, solves over a doubled vertical strip so path[0] and path[-1] wrap cleanly.
    """
    h, sw = err.shape
    if periodic_y:
        work = np.concatenate([err, err], axis=0)
        full = _min_error_vertical_path(work, periodic_y=False)
        # Extract the middle H rows and roll back so index matches original rows 0..H-1
        start = h // 2
        seg = full[start : start + h]
        return np.roll(seg, start)

    dp = err.astype(np.float64).copy()
    back = np.zeros((h, sw), dtype=np.int32)
    # Small preference toward strip center so path stays well inside overlap bounds
    cx = (sw - 1) * 0.5
    center_pen = (0.002 * ((np.arange(sw, dtype=np.float64) - cx) / max(cx, 1.0)) ** 2)
    dp += center_pen[None, :]

    for y in range(1, h):
        prev = dp[y - 1]
        left = np.empty(sw, dtype=np.float64)
        right = np.empty(sw, dtype=np.float64)
        left[0] = np.inf
        left[1:] = prev[:-1]
        right[-1] = np.inf
        right[:-1] = prev[1:]
        # Stack [left, center, right] -> choice in {0, 1, 2} -> offset {-1, 0, +1}
        stacked = np.stack([left, prev, right], axis=0)
        choice = np.argmin(stacked, axis=0)
        dp[y] += stacked[choice, np.arange(sw)]
        back[y] = choice - 1

    path = np.zeros(h, dtype=np.int32)
    path[h - 1] = int(np.argmin(dp[h - 1]))
    for y in range(h - 2, -1, -1):
        path[y] = int(np.clip(path[y + 1] + back[y + 1, path[y + 1]], 0, sw - 1))
    return path


from .filters import gaussian_blur


def _two_band_blend(base: np.ndarray, patch: np.ndarray, mask: np.ndarray, sigma_low: float = 10.0, sigma_hi: float = 2.0, wrap_x: bool = False, wrap_y: bool = False) -> np.ndarray:
    """Multi-band blend: wide feather on low-frequency color, tight feather along DP cut on high-frequency detail."""
    m_low = np.clip(gaussian_blur(mask, sigma_low, wrap_x=wrap_x, wrap_y=wrap_y), 0.0, 1.0)[..., None]
    m_hi = np.clip(gaussian_blur(mask, sigma_hi, wrap_x=wrap_x, wrap_y=wrap_y), 0.0, 1.0)[..., None]

    base_low = gaussian_blur(base, sigma_low, wrap_x=wrap_x, wrap_y=wrap_y)
    patch_low = gaussian_blur(patch, sigma_low, wrap_x=wrap_x, wrap_y=wrap_y)
    base_hi = base - base_low
    patch_hi = patch - patch_low

    out_low = base_low * (1.0 - m_low) + patch_low * m_low
    out_hi = base_hi * (1.0 - m_hi) + patch_hi * m_hi
    return np.clip(out_low + out_hi, 0.0, 1.0).astype(np.float32)


def _best_roll_index(img: np.ndarray, axis: int, half: int, window: int = 24) -> int:
    """Pick a roll cut near `half` where adjacent source pixels have minimal jump (guarantees low border step)."""
    if axis == 1:
        diffs = np.abs(img[:, 1:] - img[:, :-1]).mean(axis=(0, 2))
    else:
        diffs = np.abs(img[1:, :] - img[:-1, :]).mean(axis=(1, 2))
    lo = max(4, half - window)
    hi = min(len(diffs) - 4, half + window)
    best_cut = lo + int(np.argmin(diffs[lo:hi]))
    # Rolling by `(N - best_cut)` moves `best_cut` to index 0 and `best_cut - 1` to index N-1!
    n = img.shape[axis]
    return n - best_cut


def _overlap_quilt_x(
    img: np.ndarray,
    periodic_y: bool = False,
    freq_x: float | None = None,
) -> np.ndarray:
    """Make `img` (H, W, 3) seamless along X via zero-duplication Efros-Freeman overlap quilting.

    Overlaps the photo's own left edge [0:ov] with its right edge [W-ov:W], cuts along a
    minimum-error DP path inside [margin, ov-margin], and 2-band blends across the cut.
    Every region of the source photo appears AT MOST ONCE (zero half-period cloning!).
    """
    h, w, _ = img.shape
    ov_min = max(72, int(round(w * 0.10)))
    ov_max = min(int(round(w * 0.24)), w // 3)

    # Candidate overlap widths: phase-locked integer periods for weaves/ropes/knits, dense search otherwise
    candidates: list[int] = []
    if freq_x is not None and freq_x >= 8.0:
        period = w / float(freq_x)
        n_min = max(4, int(np.ceil((w - ov_max) / period)))
        n_max = int(np.floor((w - ov_min) / period))
        for n in range(n_min, n_max + 1):
            ov_c = int(round(w - n * period))
            if ov_min <= ov_c <= ov_max and ov_c not in candidates:
                candidates.append(ov_c)
    if not candidates:
        candidates = list(range(ov_min, ov_max + 1, 4))

    # Precompute strided horizontal luminance gradient once for fast deterministic overlap scoring
    lum = linear_luminance(img)
    gx = np.abs(np.diff(lum, axis=1, prepend=lum[:, :1]))
    img_s = img[::4]
    gx_s = gx[::4]

    def score_ov(ov_c: int) -> float:
        col_err = float(np.abs(img_s[:, :ov_c] - img_s[:, w - ov_c :]).mean())
        grad_err = float(np.abs(gx_s[:, :ov_c] - gx_s[:, w - ov_c :]).mean())
        return col_err + 0.35 * grad_err

    best_ov = candidates[0]
    best_score = float("inf")
    for ov_c in candidates:
        sc = score_ov(ov_c)
        if sc < best_score:
            best_score = sc
            best_ov = ov_c

    # Coarse-to-fine refinement when not strictly locked to periodic weave/rope frequency
    if freq_x is None or freq_x < 8.0:
        for delta in (-2, -1, 1, 2):
            ov_c = best_ov + delta
            if ov_min <= ov_c <= ov_max:
                sc = score_ov(ov_c)
                if sc < best_score:
                    best_score = sc
                    best_ov = ov_c

    ov = best_ov
    left = img[:, :ov]
    right = img[:, w - ov :]

    # Keep DP path strictly inside [margin, ov - margin) so 2-band blend reaches exact 1.0/0.0 at strip edges
    margin = min(max(18, int(round(ov * 0.22))), max(8, (ov - 20) // 2))
    err_full = np.mean(np.abs(left - right), axis=2) + 0.35 * np.abs(gx[:, :ov] - gx[:, w - ov :])
    inner_err = err_full[:, margin : ov - margin]
    path = margin + _min_error_vertical_path(inner_err, periodic_y=periodic_y)

    xs = np.arange(ov, dtype=np.int32)[None, :]
    mask_strip = (xs < path[:, None]).astype(np.float32)  # 1 -> right, 0 -> left

    sigma_low = min(9.0, max(3.5, margin / 3.2))
    sigma_hi = 1.8
    m_low = gaussian_blur(mask_strip, sigma_low, wrap_x=False, wrap_y=periodic_y)
    m_hi = gaussian_blur(mask_strip, sigma_hi, wrap_x=False, wrap_y=periodic_y)
    # Clamp tiny Gaussian tails (<0.003) at outer borders to exact 1.0 (left edge) / 0.0 (right edge)
    m_low = np.clip((m_low - 0.003) / 0.994, 0.0, 1.0)[..., None]
    m_hi = np.clip((m_hi - 0.003) / 0.994, 0.0, 1.0)[..., None]

    # Compute low-frequency band on full uncropped image so strip edges match untouched neighbors exactly
    img_low = gaussian_blur(img, sigma_low, wrap_x=False, wrap_y=periodic_y)
    left_low = img_low[:, :ov]
    right_low = img_low[:, w - ov :]
    left_hi = left - left_low
    right_hi = right - right_low

    strip_out = np.clip(
        (left_low * (1.0 - m_low) + right_low * m_low) + (left_hi * (1.0 - m_hi) + right_hi * m_hi),
        0.0,
        1.0,
    ).astype(np.float32)

    out = np.concatenate([strip_out, img[:, ov : w - ov]], axis=1)
    # Roll so the quietest original adjacent column pair sits at the periodic border (0 / W_out-1)
    shift_x = _best_roll_index(out, axis=1, half=out.shape[1] // 2, window=min(40, out.shape[1] // 6))
    return np.roll(out, shift_x, axis=1)


def periodic_resize(
    img: np.ndarray,
    out_w: int,
    out_h: int,
    wrap_x: bool = True,
    wrap_y: bool = True,
) -> np.ndarray:
    """Wrap-exact anti-aliased resize that preserves periodic continuity across borders."""
    h0, w0 = img.shape[:2]
    if h0 == out_h and w0 == out_w:
        return img.astype(np.float32)

    work = img.astype(np.float32)
    # Anti-alias pre-filter on downscaling axes before cubic sampling
    sx = 0.42 * np.sqrt(max((w0 / float(out_w)) ** 2 - 1.0, 0.0)) if out_w < w0 else 0.0
    sy = 0.42 * np.sqrt(max((h0 / float(out_h)) ** 2 - 1.0, 0.0)) if out_h < h0 else 0.0
    if sx > 0.15 or sy > 0.15:
        work = gaussian_blur(work, sigma_x=max(sx, 0.05), sigma_y=max(sy, 0.05), wrap_x=wrap_x, wrap_y=wrap_y)

    pad = 8
    padded = work
    if wrap_y:
        padded = np.pad(padded, ((pad, pad), (0, 0), (0, 0)), mode="wrap")
    else:
        padded = np.pad(padded, ((pad, pad), (0, 0), (0, 0)), mode="edge")
    if wrap_x:
        padded = np.pad(padded, ((0, 0), (pad, pad), (0, 0)), mode="wrap")
    else:
        padded = np.pad(padded, ((0, 0), (pad, pad), (0, 0)), mode="edge")

    xs = ((np.arange(out_w, dtype=np.float32) + 0.5) * (w0 / float(out_w)) - 0.5) + pad
    ys = ((np.arange(out_h, dtype=np.float32) + 0.5) * (h0 / float(out_h)) - 0.5) + pad
    map_x, map_y = np.meshgrid(xs, ys)
    resized = cv2.remap(padded, map_x, map_y, interpolation=cv2.INTER_CUBIC, borderMode=cv2.BORDER_REPLICATE)
    return np.clip(resized, 0.0, 1.0).astype(np.float32)


def _harmonize_plank_y_seam(img: np.ndarray, band: int = 5) -> np.ndarray:
    """Smoothly harmonize the top/bottom caulked seam of horizontal planks so Y wraps with edge_y <= interior_y."""
    out = img.copy()
    h = out.shape[0]
    top = out[:band].copy()
    bot = out[h - band :].copy()
    mid_row = 0.5 * (top[0] + bot[-1])
    for i in range(band):
        t = 0.5 * (1.0 - i / float(band))
        out[i] = top[i] * (1.0 - t) + mid_row * t
        out[h - 1 - i] = bot[band - 1 - i] * (1.0 - t) + mid_row * t
    return out


def make_seamless(
    rgb_lin: np.ndarray,
    kind: str,
    fx: float | None = None,
    fy: float | None = None,
    target_size: int | None = None,
) -> np.ndarray:
    """Make a delighted linear-RGB texture seamlessly tileable without duplicating features."""
    work = rgb_lin.astype(np.float32)
    h_in, w_in = work.shape[:2]
    out_size = int(target_size) if target_size is not None else w_in

    if kind == "planks":
        # Horizontal planks: zero-duplication overlap quilt along X, preserve exact plank rows on Y
        out = _overlap_quilt_x(work, periodic_y=False, freq_x=None)
        out = periodic_resize(out, out_size, out_size, wrap_x=True, wrap_y=False)
        out = _harmonize_plank_y_seam(out, band=5)
        return out

    if kind == "weed_line":
        # Horizontal coastal wrack band: overlap quilt along X, gentle cosine harmonize across pebble Y borders
        out = _overlap_quilt_x(work, periodic_y=False, freq_x=None)
        out = periodic_resize(out, out_size, out_size, wrap_x=True, wrap_y=False)
        h_out = out.shape[0]
        band = max(12, int(round(h_out * 0.032)))
        top = out[:band].copy()
        bot = out[h_out - band :].copy()
        t = np.linspace(0.5, 0.0, band, dtype=np.float32)[:, None, None]
        out[:band] = top * (1.0 - t) + bot[::-1] * t
        out[h_out - band :] = bot * (1.0 - t[::-1]) + top[::-1] * t[::-1]
        return out

    # Full 2D zero-duplication overlap quilting: first X, then Y (with periodic wrap on X)
    use_fx = fx if kind in ("plain_weave", "twill_weave", "rib_knit", "rope") else None
    use_fy = fy if kind in ("plain_weave", "twill_weave", "rib_knit") else None
    tile_x = _overlap_quilt_x(work, periodic_y=False, freq_x=use_fx)
    tile_xy = _overlap_quilt_x(np.transpose(tile_x, (1, 0, 2)), periodic_y=True, freq_x=use_fy)
    tiled = np.transpose(tile_xy, (1, 0, 2)).copy()
    return periodic_resize(tiled, out_size, out_size, wrap_x=True, wrap_y=True)


def tile_overlay_axis(rgb_lin: np.ndarray, axis: str) -> np.ndarray:
    """Tile a 1D strip overlay along its repeating axis ('y' for vertical sail_seam, 'x' for horizontal sail_reef)."""
    h, w = rgb_lin.shape[:2]
    if axis == "x":
        out = _overlap_quilt_x(rgb_lin, periodic_y=False, freq_x=None)
        return periodic_resize(out, w, h, wrap_x=True, wrap_y=False)
    if axis == "y":
        t = _overlap_quilt_x(np.transpose(rgb_lin, (1, 0, 2)), periodic_y=False, freq_x=None)
        out = np.transpose(t, (1, 0, 2)).copy()
        return periodic_resize(out, w, h, wrap_x=False, wrap_y=True)
    return rgb_lin
