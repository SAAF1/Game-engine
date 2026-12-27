"""Structure-driven height, OpenGL normal, cavity AO, and physical roughness synthesis."""

from __future__ import annotations

import cv2
import numpy as np

from .color import linear_luminance
from .filters import gaussian_blur, morph_op
from .tiling import detect_periodic_freqs


def _blur(arr: np.ndarray, sx: float, sy: float | None = None, wrap_x: bool = True, wrap_y: bool = True) -> np.ndarray:
    return gaussian_blur(arr, sigma_x=sx, sigma_y=sy, wrap_x=wrap_x, wrap_y=wrap_y)


def _morph_blackhat(arr: np.ndarray, radius: int, wrap: bool = True) -> np.ndarray:
    k = max(3, (2 * radius) | 1)
    kernel = cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (k, k))
    return morph_op(arr, cv2.MORPH_BLACKHAT, kernel, wrap_x=wrap, wrap_y=wrap)


def _morph_tophat(arr: np.ndarray, radius: int, wrap: bool = True) -> np.ndarray:
    k = max(3, (2 * radius) | 1)
    kernel = cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (k, k))
    return morph_op(arr, cv2.MORPH_TOPHAT, kernel, wrap_x=wrap, wrap_y=wrap)


def _local_norm_highpass(lum: np.ndarray, sigma_hp: float, sigma_rms: float, wrap_x: bool = True, wrap_y: bool = True) -> np.ndarray:
    """Stain-immune zero-mean, locally RMS-normalized detail field in log-luminance.

    Because a dark stain is multiplicative in linear light (`I' = s * I`), working in `log(I)` turns
    the stain into an additive low-frequency offset that high-pass filtering strips cleanly without
    attenuating weave/fiber amplitude inside the stain.
    """
    log_l = np.log(np.maximum(lum.astype(np.float32), 0.0) + 1e-3)
    hp = log_l - _blur(log_l, sigma_hp, wrap_x=wrap_x, wrap_y=wrap_y)
    rms = np.sqrt(np.maximum(_blur(hp * hp, sigma_rms, wrap_x=wrap_x, wrap_y=wrap_y), 0.0))
    floor = max(float(np.percentile(rms, 15)) * 0.20, 1e-4)
    return np.clip(hp / (rms + floor), -3.0, 3.0).astype(np.float32)


def _fft_bandpass(field: np.ndarray, centers: list[tuple[float, float, float, float]]) -> np.ndarray:
    """Apply smooth multi-lobe Gaussian bandpass in 2D FFT (centers: list of (fx, fy, sigma_fx, sigma_fy))."""
    h, w = field.shape
    F = np.fft.fft2(field.astype(np.float32))
    fy = np.fft.fftfreq(h) * h
    fx = np.fft.fftfreq(w) * w
    ky, kx = np.meshgrid(fy, fx, indexing="ij")
    mask = np.zeros((h, w), dtype=np.float32)
    for cx, cy, sx, sy in centers:
        # Include conjugate pair (+cx,+cy) and (-cx,-cy) for real output
        for sgn in (1.0, -1.0):
            dx = (kx - sgn * cx) / max(sx, 1.0)
            dy = (ky - sgn * cy) / max(sy, 1.0)
            mask = np.maximum(mask, np.exp(-0.5 * (dx * dx + dy * dy)).astype(np.float32))
    mask[0, 0] = 0.0
    return np.fft.ifft2(F * mask).real.astype(np.float32)


def _norm01(arr: np.ndarray, lo_p: float = 1.0, hi_p: float = 99.0) -> np.ndarray:
    lo = float(np.percentile(arr, lo_p))
    hi = float(np.percentile(arr, hi_p))
    if hi - lo < 1e-6:
        return np.full_like(arr, 0.5, dtype=np.float32)
    return np.clip((arr - lo) / (hi - lo), 0.0, 1.0).astype(np.float32)


def height_to_normal(
    height: np.ndarray,
    strength: float = 2.5,
    wrap_x: bool = True,
    wrap_y: bool = True,
) -> np.ndarray:
    """Convert float32 height [0, 1] to OpenGL tangent-space RGB uint8 normal map (+X right, +Y up, +Z out).

    Matches assets/surfaces/scans/*_nor.webp convention:
      dh/dx > 0 -> nx < 0 (R < 128)
      dh/dy > 0 -> ny > 0 (G > 128, since image y increases downward)
    """
    h = height.astype(np.float32)
    # Multi-scale height derivatives (crisp 3x3 Scharr + medium smoothed gradient for rounded curvature)
    h_med = _blur(h, 1.4, wrap_x=wrap_x, wrap_y=wrap_y)

    def derivs(src: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
        if wrap_x:
            gx_l = np.roll(src, 1, axis=1)
            gx_r = np.roll(src, -1, axis=1)
        else:
            gx_l = np.pad(src[:, :-1], ((0, 0), (1, 0)), mode="edge")
            gx_r = np.pad(src[:, 1:], ((0, 0), (0, 1)), mode="edge")

        if wrap_y:
            gy_u = np.roll(src, 1, axis=0)
            gy_d = np.roll(src, -1, axis=0)
        else:
            gy_u = np.pad(src[:-1, :], ((1, 0), (0, 0)), mode="edge")
            gy_d = np.pad(src[1:, :], ((0, 1), (0, 0)), mode="edge")

        # 3x3 Scharr weighting [3, 10, 3] / 32
        dx_raw = gx_r - gx_l
        if wrap_y:
            dh_dx = (3.0 * np.roll(dx_raw, 1, axis=0) + 10.0 * dx_raw + 3.0 * np.roll(dx_raw, -1, axis=0)) / 32.0
        else:
            u = np.pad(dx_raw[:-1, :], ((1, 0), (0, 0)), mode="edge")
            d = np.pad(dx_raw[1:, :], ((0, 1), (0, 0)), mode="edge")
            dh_dx = (3.0 * u + 10.0 * dx_raw + 3.0 * d) / 32.0

        dy_raw = gy_d - gy_u
        if wrap_x:
            dh_dy = (3.0 * np.roll(dy_raw, 1, axis=1) + 10.0 * dy_raw + 3.0 * np.roll(dy_raw, -1, axis=1)) / 32.0
        else:
            l = np.pad(dy_raw[:, :-1], ((0, 0), (1, 0)), mode="edge")
            r = np.pad(dy_raw[:, 1:], ((0, 0), (0, 1)), mode="edge")
            dh_dy = (3.0 * l + 10.0 * dy_raw + 3.0 * r) / 32.0

        return dh_dx, dh_dy

    dx0, dy0 = derivs(h)
    dx1, dy1 = derivs(h_med)
    dh_dx = (0.65 * dx0 + 0.35 * dx1) * float(strength) * 1.95
    dh_dy = (0.65 * dy0 + 0.35 * dy1) * float(strength) * 1.95

    # Smooth physical slope saturation (max ~63 deg -> nz >= 0.45 pre-WebP, guaranteeing nz > 0 post-WebP 4:2:0)
    mag = np.hypot(dh_dx, dh_dy)
    max_slope = 1.95
    sat = np.where(mag > 1e-6, max_slope * np.tanh(mag / max_slope) / np.maximum(mag, 1e-6), 1.0).astype(np.float32)
    dh_dx *= sat
    dh_dy *= sat

    # OpenGL tangent space: nx = -dh/dx, ny = +dh/dy (image y goes down), nz = +1
    nx = -dh_dx
    ny = dh_dy
    nz = np.ones_like(nx, dtype=np.float32)
    inv_len = 1.0 / np.sqrt(nx * nx + ny * ny + nz * nz)
    nx *= inv_len
    ny *= inv_len
    nz *= inv_len

    nor = np.stack([nx * 0.5 + 0.5, ny * 0.5 + 0.5, nz * 0.5 + 0.5], axis=-1)
    return np.clip(np.rint(nor * 255.0), 0.0, 255.0).astype(np.uint8)


def height_to_ao(
    height: np.ndarray,
    strength: float = 0.6,
    radii: tuple[float, ...] = (2.0, 6.0, 16.0),
    wrap_x: bool = True,
    wrap_y: bool = True,
    extra_cavity: np.ndarray | None = None,
) -> np.ndarray:
    """Compute multi-scale horizon/cavity Ambient Occlusion in [0, 1] from height."""
    h = height.astype(np.float32)
    occ = np.zeros_like(h, dtype=np.float32)
    weights = [0.45, 0.35, 0.20][: len(radii)]
    w_sum = sum(weights)
    for r, wt in zip(radii, weights):
        local = _blur(h, r, wrap_x=wrap_x, wrap_y=wrap_y)
        # Only concave depressions (h < local) occlude light
        occ += (wt / w_sum) * np.maximum(0.0, local - h)
    scale = max(float(np.percentile(occ, 98.5)), 0.05)
    occ_norm = np.clip(occ / scale, 0.0, 1.0)
    if extra_cavity is not None:
        occ_norm = np.clip(np.maximum(occ_norm, extra_cavity * 0.85), 0.0, 1.0)
    ao = 1.0 - float(strength) * np.power(occ_norm, 0.85)
    return np.clip(ao, 0.12, 1.0).astype(np.float32)


def pack_arm(ao: np.ndarray, roughness: np.ndarray, metal: float = 0.0) -> np.ndarray:
    """Pack AO (R), Roughness (G), Metalness (B) into RGB uint8 image."""
    m = np.full_like(ao, float(metal), dtype=np.float32)
    arm = np.stack([np.clip(ao, 0.0, 1.0), np.clip(roughness, 0.0, 1.0), np.clip(m, 0.0, 1.0)], axis=-1)
    return np.clip(np.rint(arm * 255.0), 0.0, 255.0).astype(np.uint8)


def _weave_height_and_roughness(
    rgb_lin: np.ndarray,
    kind: str,
    r_lo: float,
    r_hi: float,
) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
    """Structure-driven round-thread + deep-gap height for woven/knitted fabrics (100% stain immune)."""
    h, w, _ = rgb_lin.shape
    lum = linear_luminance(rgb_lin)
    fx, fy = detect_periodic_freqs(lum, kind)

    if kind == "plain_weave":
        fx = fx or 110.0
        fy = fy or 110.0
        px, py = w / fx, h / fy
        p_max = max(px, py)
        # Stain-immune local RMS-normalized highpass: completely removes stains > 1.8 thread widths!
        sig_hp = max(3.0, p_max * 1.6)
        sig_rms = max(6.0, p_max * 2.5)
        l_norm = _local_norm_highpass(lum, sig_hp, sig_rms)

        bw_x, bw_y = max(6.0, fx * 0.28), max(6.0, fy * 0.28)
        warp = _fft_bandpass(l_norm, [(fx, 0.0, bw_x, bw_y * 0.6), (2.0 * fx, 0.0, bw_x * 1.1, bw_y * 0.6)])
        weft = _fft_bandpass(l_norm, [(0.0, fy, bw_x * 0.6, bw_y), (0.0, 2.0 * fy, bw_x * 0.6, bw_y * 1.1)])
        cross = _fft_bandpass(l_norm, [(fx, fy, bw_x * 0.7, bw_y * 0.7), (fx, -fy, bw_x * 0.7, bw_y * 0.7)])

        # Normalize each component to unit std
        warp = np.clip(warp / (float(warp.std()) + 1e-5), -2.5, 2.5)
        weft = np.clip(weft / (float(weft.std()) + 1e-5), -2.5, 2.5)
        cross = np.clip(cross / (float(cross.std()) + 1e-5), -2.5, 2.5)

        # Cylindrical thread crown shaping + deep inter-thread pores where BOTH warp and weft dip!
        u = 0.44 * warp + 0.44 * weft + 0.24 * cross
        crowns = np.sign(u) * np.power(np.abs(u), 0.68)
        pores = np.maximum(0.0, -warp) * np.maximum(0.0, -weft)
        pores = np.clip(pores, 0.0, 2.5)

        # Subtle zero-mean fiber fuzz
        micro = _local_norm_highpass(lum, max(1.2, p_max * 0.3), max(4.0, p_max * 1.2))
        height = _norm01(crowns - 0.85 * pores + 0.14 * micro, 1.0, 99.0)
        cavity = _norm01(pores, 20.0, 99.0)
        roughness = r_lo + (r_hi - r_lo) * np.clip(0.35 + 0.50 * (1.0 - height) + 0.15 * cavity, 0.0, 1.0)
        return height, cavity, roughness.astype(np.float32)

    if kind == "twill_weave":
        fx = fx or 68.0
        fy = fy or 68.0
        p = w / max(np.hypot(fx, fy), 20.0)
        l_norm = _local_norm_highpass(lum, max(3.5, p * 1.8), max(8.0, p * 3.0))
        bw = max(8.0, np.hypot(fx, fy) * 0.30)
        twill = _fft_bandpass(
            l_norm,
            [
                (fx, fy, bw, bw),
                (fx, -fy, bw, bw),
                (2.0 * fx, 2.0 * fy, bw * 1.2, bw * 1.2),
                (2.0 * fx, -2.0 * fy, bw * 1.2, bw * 1.2),
            ],
        )
        twill = np.clip(twill / (float(twill.std()) + 1e-5), -2.5, 2.5)
        crowns = np.sign(twill) * np.power(np.abs(twill), 0.72)
        furrows = np.maximum(0.0, -twill) ** 1.35
        micro = _local_norm_highpass(lum, 2.0, 6.0)
        height = _norm01(crowns - 0.35 * furrows + 0.25 * micro, 1.0, 99.0)
        cavity = _norm01(furrows, 30.0, 99.0)
        roughness = r_lo + (r_hi - r_lo) * np.clip(0.45 + 0.55 * (1.0 - height), 0.0, 1.0)
        return height, cavity, roughness.astype(np.float32)

    # rib_knit (knit_cap)
    fx = fx or 55.0
    fy = fy or 45.0
    px, py = w / fx, h / fy
    l_norm = _local_norm_highpass(lum, max(5.0, max(px, py) * 1.3), max(12.0, max(px, py) * 2.2))
    bw_x, bw_y = max(7.0, fx * 0.32), max(7.0, fy * 0.32)
    wales = _fft_bandpass(l_norm, [(fx, 0.0, bw_x, bw_y * 0.8), (2.0 * fx, 0.0, bw_x, bw_y * 0.8)])
    loops = _fft_bandpass(l_norm, [(fx, fy, bw_x, bw_y), (fx, -fy, bw_x, bw_y), (0.0, fy, bw_x * 0.7, bw_y)])
    wales = np.clip(wales / (float(wales.std()) + 1e-5), -2.5, 2.5)
    loops = np.clip(loops / (float(loops.std()) + 1e-5), -2.5, 2.5)
    u = 0.55 * wales + 0.45 * loops
    crowns = np.sign(u) * np.power(np.abs(u), 0.65)
    valleys = np.maximum(0.0, -wales) ** 1.4
    micro = _local_norm_highpass(lum, 2.5, 8.0)
    height = _norm01(crowns - 0.55 * valleys + 0.16 * micro, 1.0, 99.0)
    cavity = _norm01(valleys, 25.0, 99.0)
    roughness = r_lo + (r_hi - r_lo) * np.clip(0.40 + 0.60 * (1.0 - height), 0.0, 1.0)
    return height, cavity, roughness.astype(np.float32)


def _rope_height_and_roughness(rgb_lin: np.ndarray, r_lo: float, r_hi: float) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
    """Cylindrical vertical ropes + helical twisted strands + deep inter-rope crevices."""
    h, w, _ = rgb_lin.shape
    lum = linear_luminance(rgb_lin)
    fx, _ = detect_periodic_freqs(lum, "rope")
    fx = fx or 20.0
    px = w / fx  # ~51px per rope

    # Stain-immune local normalization at rope scale
    l_norm = _local_norm_highpass(lum, max(10.0, px * 0.85), max(20.0, px * 1.5))

    # 1. Cross-rope cylinder profile (vertical ropes spaced by px)
    bw_x = max(4.0, fx * 0.30)
    ropes = _fft_bandpass(l_norm, [(fx, 0.0, bw_x, 8.0), (2.0 * fx, 0.0, bw_x * 1.2, 10.0)])
    ropes = np.clip(ropes / (float(ropes.std()) + 1e-5), -2.5, 2.5)
    rope_cyl = np.sign(ropes) * np.power(np.abs(ropes), 0.62)
    rope_gap = np.maximum(0.0, -ropes) ** 1.5

    # 2. Helical twisted strands: detect dominant diagonal peak in FFT automatically
    F = np.abs(np.fft.fftshift(np.fft.fft2(l_norm)))
    cy, cx = h // 2, w // 2
    yy, xx = np.ogrid[:h, :w]
    diag_mask = (xx > cx + 8) & (np.abs(yy - cy) > 8) & ((xx - cx) ** 2 + (yy - cy) ** 2 <= 90**2)
    idx = int(np.argmax(F * diag_mask))
    py0, px0 = divmod(idx, w)
    sfx, sfy = float(px0 - cx), float(py0 - cy)
    strands = _fft_bandpass(l_norm, [(sfx, sfy, 14.0, 14.0), (2.0 * sfx, 2.0 * sfy, 18.0, 18.0)])
    strands = np.clip(strands / (float(strands.std()) + 1e-5), -2.5, 2.5)
    strand_domes = np.sign(strands) * np.power(np.abs(strands), 0.70)

    # 3. Fine tarred hemp fiber micro-relief
    micro = _local_norm_highpass(lum, 2.5, 8.0)

    # Deep black top-hat crevice detector for rope gaps
    bth = _morph_blackhat(lum, max(5, int(round(px * 0.16))))
    bth_n = _norm01(bth, 50.0, 99.0)

    height = _norm01(0.55 * rope_cyl + 0.42 * strand_domes - 0.55 * rope_gap - 0.35 * bth_n + 0.16 * micro, 1.0, 99.0)
    cavity = _norm01(0.6 * rope_gap + 0.4 * bth_n, 20.0, 99.0)
    # Tarred strand crowns are slightly less rough than deep dry fiber gaps
    roughness = r_lo + (r_hi - r_lo) * np.clip(0.25 + 0.55 * (1.0 - height) + 0.20 * cavity, 0.0, 1.0)
    return height, cavity, roughness.astype(np.float32)


def _planks_height_and_roughness(
    rgb_lin: np.ndarray,
    boards: list[list[float]],
    seam_mask: np.ndarray,
    variant: str,
    r_lo: float,
    r_hi: float,
) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
    """Plank height: deep caulked horizontal seams, butt joints, plug rings, anisotropic wood grain, paint chips."""
    h, w, _ = rgb_lin.shape
    lum = linear_luminance(rgb_lin)

    # 1. Gentle cross-plank crown per board (each board slightly convex across its width)
    crown = np.zeros((h, w), dtype=np.float32)
    ys = np.linspace(0.0, 1.0, h, dtype=np.float32)
    for v0, v1 in boards:
        in_b = (ys >= v0) & (ys <= v1)
        t = np.clip((ys - v0) / max(v1 - v0, 1e-4), 0.0, 1.0)
        crown[in_b, :] = np.sin(np.pi * t[in_b])[:, None]

    # 2. Butt joints (narrow vertical dark lines inside planks) via horizontal black top-hat
    k_vert = cv2.getStructuringElement(cv2.MORPH_RECT, (19, 1))
    bth_butt = morph_op(lum, cv2.MORPH_BLACKHAT, k_vert, wrap_x=True, wrap_y=True)
    # Suppress single-pixel noise by vertical elongation smoothing
    bth_butt = _blur(bth_butt, sx=0.8, sy=4.0)
    butt_thr = max(float(np.percentile(bth_butt, 97.0)), 1e-4)
    butt_mask = np.clip((bth_butt - 0.35 * butt_thr) / (0.65 * butt_thr + 1e-5), 0.0, 1.0)

    # 3. Fine anisotropic wood grain & cracks (elongated along horizontal u-grain, immune to salt/fade blotches!)
    l_grain = lum - _blur(lum, sx=28.0, sy=4.0)
    rms_g = np.sqrt(np.maximum(_blur(l_grain * l_grain, sx=40.0, sy=12.0), 0.0))
    grain = np.clip(l_grain / (rms_g + max(float(np.percentile(rms_g, 25)) * 0.4, 1e-4)), -2.5, 2.5)
    # Fine splits & plug outlines via small circular black top-hat
    splits = _norm01(_morph_blackhat(lum, 4), 55.0, 99.0)

    # 4. Variant-specific structural features
    paint_step = np.zeros((h, w), dtype=np.float32)
    salt_mask = np.zeros((h, w), dtype=np.float32)
    if variant == "ochre":
        # Detect intact warm ochre paint vs exposed grey weathered wood using warm chroma (R - B)
        warmth = rgb_lin[..., 0] - rgb_lin[..., 2]
        w_lo, w_hi = float(np.percentile(warmth, 8.0)), float(np.percentile(warmth, 55.0))
        paint_step = np.clip((warmth - w_lo) / max(w_hi - w_lo, 1e-4), 0.0, 1.0) * (1.0 - seam_mask)
        paint_step = _blur(paint_step, 1.2)
    elif variant == "tarred":
        # Crusty white sea salt streaks along seams: brighter + low saturation; make rougher, NOT tall bumps!
        chroma = rgb_lin.max(axis=2) - rgb_lin.min(axis=2)
        lum_rel = lum - _blur(lum, 45.0)
        salt_mask = np.clip(lum_rel / max(float(np.percentile(np.abs(lum_rel), 96.0)), 1e-4), 0.0, 1.0) * np.clip(
            1.0 - chroma * 8.0, 0.0, 1.0
        )
        # Attenuate grain height slightly where salt sits so salt doesn't look like carved wood ridges
        grain = grain * (1.0 - 0.5 * salt_mask)

    grain_w = 0.055 if variant == "deck" else 0.075
    splits_w = 0.14 if variant == "deck" else 0.20
    raw_h = (
        0.58
        + 0.13 * crown
        + grain_w * grain
        + 0.10 * paint_step
        - 0.56 * seam_mask
        - 0.34 * butt_mask
        - splits_w * splits
    )
    height = np.clip(raw_h, 0.0, 1.0).astype(np.float32)
    cavity = np.clip(np.maximum(seam_mask, np.maximum(butt_mask * 0.85, splits * 0.6)), 0.0, 1.0)

    # Physical roughness per plank variant
    if variant == "ochre":
        # Intact ochre paint slightly smoother, exposed wood + seams rougher
        r_norm = np.clip(0.35 + 0.45 * (1.0 - paint_step) + 0.20 * splits + 0.15 * seam_mask, 0.0, 1.0)
    elif variant == "tarred":
        # Tarred planks have semi-matte pitch sheen on wood, crusty matte roughness on salt streaks
        r_norm = np.clip(0.28 + 0.35 * (1.0 - height) + 0.42 * salt_mask + 0.15 * splits, 0.0, 1.0)
    else:
        # Scrubbed deck oak: matte dry wood grain, pitch seams slightly smoother than rough oakum/grain splits
        r_norm = np.clip(0.45 + 0.40 * (1.0 - crown) + 0.22 * splits - 0.18 * seam_mask, 0.0, 1.0)
    roughness = (r_lo + (r_hi - r_lo) * r_norm).astype(np.float32)
    return height, cavity, roughness


def _pebbles_height_and_roughness(
    rgb_lin: np.ndarray,
    wet: bool,
    r_lo: float,
    r_hi: float,
) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
    """Rounded convex domes for ALL pebbles (dark basalt & pale quartz alike) with deep gritty interstices."""
    lum = linear_luminance(rgb_lin)
    # Multi-scale black top-hat isolates ONLY narrow dark gaps/interstices between pebbles,
    # NOT the interiors of dark basalt pebbles!
    b1 = _norm01(_morph_blackhat(lum, 5), 40.0, 99.0)
    b2 = _norm01(_morph_blackhat(lum, 11), 35.0, 99.0)
    b3 = _norm01(_morph_blackhat(lum, 21), 30.0, 99.0)
    crevice = np.clip(0.35 * b1 + 0.40 * b2 + 0.25 * b3, 0.0, 1.0)

    # Pebble interior dome: smooth inverted crevice map across pebble radii -> convex rounded domes
    inv_c = 1.0 - crevice
    dome = 0.25 * inv_c + 0.35 * _blur(inv_c, 3.5) + 0.40 * _blur(inv_c, 9.0)
    # Add fine pebble micro-grain (stain-immune highpass)
    micro = _local_norm_highpass(lum, 3.0, 10.0)
    height = _norm01(dome - 0.45 * crevice + 0.07 * micro, 1.0, 99.0)
    cavity = _norm01(crevice, 20.0, 99.0)

    if wet:
        # Wet glistening pebble domes = low roughness; sandy crevices = rougher
        r_norm = np.clip(0.08 + 0.72 * cavity + 0.20 * (1.0 - dome), 0.0, 1.0)
    else:
        r_norm = np.clip(0.35 + 0.45 * cavity + 0.20 * (1.0 - height), 0.0, 1.0)
    roughness = (r_lo + (r_hi - r_lo) * r_norm).astype(np.float32)
    return height, cavity, roughness


def _rock_height_and_roughness(
    rgb_lin: np.ndarray,
    kind: str,
    r_lo: float,
    r_hi: float,
) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
    """Coastal rock: deep fracture cracks, lichen crust (not holes!), and raised intertidal barnacles."""
    lum = linear_luminance(rgb_lin)
    # Deep cracks via multi-scale black top-hat
    c1 = _norm01(_morph_blackhat(lum, 4), 50.0, 99.2)
    c2 = _norm01(_morph_blackhat(lum, 12), 45.0, 99.0)
    cracks = np.clip(0.55 * c1 + 0.45 * c2, 0.0, 1.0)

    # Medium-scale rock facets from stain-suppressed luminance
    facet = _local_norm_highpass(lum, 36.0, 64.0)
    micro = _local_norm_highpass(lum, 3.0, 12.0)

    if kind == "rock_lichen":
        # Yellow/olive lichen has elevated (R+G)/2 - B warmth; keep lichen as flat thin matte crust, NOT holes!
        lichen_score = np.clip(((0.5 * (rgb_lin[..., 0] + rgb_lin[..., 1]) - rgb_lin[..., 2]) - 0.015) * 14.0, 0.0, 1.0)
        # Suppress broad brightness jumps caused by lichen color
        height = _norm01(0.55 + 0.22 * facet * (1.0 - 0.55 * lichen_score) - 0.58 * cracks + 0.12 * micro, 1.0, 99.0)
        cavity = cracks
        r_norm = np.clip(0.35 + 0.35 * cracks + 0.30 * lichen_score + 0.10 * (1.0 - height), 0.0, 1.0)
    else:
        # rock_tide: dark wet rock + sharp raised pale barnacles (white top-hat!) + dark green seaweed in cracks
        barnacles = _norm01(_morph_tophat(lum, 7), 65.0, 99.5)
        weed = np.clip((rgb_lin[..., 1] - 0.5 * (rgb_lin[..., 0] + rgb_lin[..., 2])) * 18.0, 0.0, 1.0)
        height = _norm01(0.50 + 0.24 * facet + 0.38 * barnacles - 0.60 * cracks + 0.14 * micro, 1.0, 99.0)
        cavity = np.clip(np.maximum(cracks, weed * 0.5), 0.0, 1.0)
        # Wet bare rock is smooth/glossy (low r_norm); crusty barnacles are very rough!
        r_norm = np.clip(0.12 + 0.78 * barnacles + 0.32 * cracks + 0.20 * weed, 0.0, 1.0)

    roughness = (r_lo + (r_hi - r_lo) * r_norm).astype(np.float32)
    return height, cavity, roughness


def _foliage_or_ground_height(
    rgb_lin: np.ndarray,
    kind: str,
    r_lo: float,
    r_hi: float,
) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
    """Wind-cropped turf, coastal heather scrub, and high-water seaweed/shell wrack line."""
    lum = linear_luminance(rgb_lin)
    hp_fine = _local_norm_highpass(lum, 3.0, 10.0)
    hp_med = _local_norm_highpass(lum, 14.0, 32.0)
    bth = _norm01(_morph_blackhat(lum, 9), 35.0, 99.0)

    if kind == "weed_line":
        # Shells and bleached driftwood are raised bright top-hat features; dark gaps under kelp are deep cavities.
        shells = _norm01(_morph_tophat(lum, 9), 70.0, 99.5)
        height = _norm01(0.50 + 0.28 * hp_med + 0.22 * hp_fine + 0.25 * shells - 0.45 * bth, 1.0, 99.0)
        cavity = bth
        # Shells slightly smoother than rough dry kelp & pebbles
        r_norm = np.clip(0.50 + 0.40 * cavity - 0.30 * shells, 0.0, 1.0)
    else:
        height = _norm01(0.50 + 0.28 * hp_med + 0.28 * hp_fine - 0.42 * bth, 1.0, 99.0)
        cavity = bth
        r_norm = np.clip(0.45 + 0.55 * cavity, 0.0, 1.0)

    roughness = (r_lo + (r_hi - r_lo) * r_norm).astype(np.float32)
    return height, cavity, roughness


def _leather_height_and_roughness(rgb_lin: np.ndarray, r_lo: float, r_hi: float) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
    """Worn leather: fine pebbled skin grain and crease network, immune to broad patina darkening."""
    lum = linear_luminance(rgb_lin)
    creases = _norm01(_morph_blackhat(lum, 5), 45.0, 99.0)
    pebble = _local_norm_highpass(lum, 4.5, 16.0)
    med = _local_norm_highpass(lum, 18.0, 48.0)
    height = _norm01(0.55 + 0.24 * pebble + 0.14 * med - 0.45 * creases, 1.0, 99.0)
    cavity = creases
    # Worn raised leather grain has subtle polish; creases are matte
    r_norm = np.clip(0.25 + 0.55 * creases + 0.20 * (1.0 - height), 0.0, 1.0)
    roughness = (r_lo + (r_hi - r_lo) * r_norm).astype(np.float32)
    return height, cavity, roughness


def _foam_height_and_roughness(rgb_lin: np.ndarray, r_lo: float, r_hi: float) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
    """Sea foam lace on black: puffy frothy foam web, flat dark water holes."""
    lum = linear_luminance(rgb_lin)
    foam = _norm01(lum, 5.0, 98.5)
    # Soft puffed envelope + micro-bubble dimples only where foam exists
    puff = np.power(foam, 0.65)
    micro = _local_norm_highpass(lum, 2.5, 9.0) * foam
    height = np.clip(0.75 * puff + 0.12 * micro, 0.0, 1.0).astype(np.float32)
    cavity = np.clip((1.0 - foam) * 0.25, 0.0, 1.0).astype(np.float32)
    roughness = (r_lo + (r_hi - r_lo) * np.clip(0.20 + 0.60 * foam, 0.0, 1.0)).astype(np.float32)
    return height, cavity, roughness


def synthesize_maps(
    rgb_lin: np.ndarray,
    spec: dict,
    boards: list[list[float]] | None = None,
    seam_mask: np.ndarray | None = None,
) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
    """Synthesize (normal_u8, arm_u8, height_f32) for a tiled linear-RGB surface."""
    kind = spec["kind"]
    r_lo, r_hi = float(spec["roughness_range"][0]), float(spec["roughness_range"][1])
    nor_str = float(spec.get("normal_strength", 2.5))
    ao_str = float(spec.get("ao_strength", 0.58))
    metal = float(spec.get("metal", 0.0))

    if kind in ("plain_weave", "twill_weave", "rib_knit"):
        height, cavity, roughness = _weave_height_and_roughness(rgb_lin, kind, r_lo, r_hi)
    elif kind == "rope":
        height, cavity, roughness = _rope_height_and_roughness(rgb_lin, r_lo, r_hi)
    elif kind == "planks":
        assert boards is not None and seam_mask is not None
        height, cavity, roughness = _planks_height_and_roughness(
            rgb_lin, boards, seam_mask, spec.get("plank_variant", "deck"), r_lo, r_hi
        )
    elif kind == "pebbles":
        height, cavity, roughness = _pebbles_height_and_roughness(rgb_lin, bool(spec.get("wet", False)), r_lo, r_hi)
    elif kind in ("rock_lichen", "rock_tide"):
        height, cavity, roughness = _rock_height_and_roughness(rgb_lin, kind, r_lo, r_hi)
    elif kind in ("foliage", "weed_line"):
        height, cavity, roughness = _foliage_or_ground_height(rgb_lin, kind, r_lo, r_hi)
    elif kind == "leather":
        height, cavity, roughness = _leather_height_and_roughness(rgb_lin, r_lo, r_hi)
    elif kind == "foam":
        height, cavity, roughness = _foam_height_and_roughness(rgb_lin, r_lo, r_hi)
    else:
        raise ValueError(f"Unknown material kind: {kind}")

    nor_u8 = height_to_normal(height, strength=nor_str, wrap_x=True, wrap_y=True)
    ao = height_to_ao(height, strength=ao_str, wrap_x=True, wrap_y=True, extra_cavity=cavity)
    arm_u8 = pack_arm(ao, roughness, metal=metal)
    return nor_u8, arm_u8, height
