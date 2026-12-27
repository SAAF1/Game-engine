"""Multi-scale 3-frequency rock noise + cleavage fracture fieldstone sculptor.

Implements the Item #3 coastal rock sculpting method for individual dry-stone wall
stones: every stone is generated from its own unique deterministic seed with:
  1. Asymmetric irregular fieldstone envelope (taper, skew, wedge profile).
  2. 4-7 randomized cleavage fracture planes (bedding planes + broken end/face splits)
     with tight smooth-max clipping for crisp weathered arrises (never soft potatoes
     or uniform bricks).
  3. 3-frequency multi-scale 3D noise displacement:
       - Macro (1.4-2.4 cycles/stone): broken silhouette, asymmetric mass, shoulders.
       - Meso  (4.5-8.5 cycles/stone, anisotropic bedding + ridged cracks): ledges,
         split facets, chipped edges, hairline fissures.
       - Micro (16-28 cycles/stone): coarse granite/whinstone crystalline pitting.
  4. Per-stone geological color/weathering vertex attributes (value, warm/cool hue,
     crustose lichen density, base dampness/moss factor) + unique 3D UV projection
     seed into G16 rock_lichen.

Zero global RNG state; 100% deterministic across runs and platforms.
"""

from __future__ import annotations

import hashlib
import math
from dataclasses import dataclass
from typing import Sequence

import numpy as np


class SeededRng:
    """Deterministic FNV-1a + LCG PRNG (no Python hash() or global random)."""

    def __init__(self, seed_name: str):
        h = 2166136261
        for ch in seed_name.encode("utf-8"):
            h = ((h ^ ch) * 16777619) & 0xFFFFFFFF
        self._state = h if h != 0 else 0x9E3779B9

    def u32(self) -> int:
        self._state = (self._state * 1664525 + 1013904223) & 0xFFFFFFFF
        s = ((self._state ^ (self._state >> 15)) * 2246822519) & 0xFFFFFFFF
        return (s ^ (s >> 13)) & 0xFFFFFFFF

    def random(self) -> float:
        return self.u32() / 4294967296.0

    def between(self, a: float, b: float) -> float:
        return a + (b - a) * self.random()

    def gauss_clamped(self, mu: float, sigma: float, lo: float, hi: float) -> float:
        u1 = max(1e-7, self.random())
        u2 = self.random()
        z = math.sqrt(-2.0 * math.log(u1)) * math.cos(2.0 * math.pi * u2)
        return max(lo, min(hi, mu + sigma * z))

    def choice(self, seq: Sequence):
        return seq[self.u32() % len(seq)]


# ---------------------------------------------------------------------------
# Cached subdivided unit icosphere base topologies (pure NumPy, deterministic)
# ---------------------------------------------------------------------------

_ICO_CACHE: dict[int, tuple[np.ndarray, np.ndarray]] = {}


def _build_icosphere(subdivisions: int) -> tuple[np.ndarray, np.ndarray]:
    if subdivisions in _ICO_CACHE:
        return _ICO_CACHE[subdivisions]

    phi = (1.0 + math.sqrt(5.0)) * 0.5
    verts = np.array(
        [
            [-1, phi, 0], [1, phi, 0], [-1, -phi, 0], [1, -phi, 0],
            [0, -1, phi], [0, 1, phi], [0, -1, -phi], [0, 1, -phi],
            [phi, 0, -1], [phi, 0, 1], [-phi, 0, -1], [-phi, 0, 1],
        ],
        dtype=np.float64,
    )
    verts /= np.linalg.norm(verts, axis=1, keepdims=True)
    faces = np.array(
        [
            [0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11],
            [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6], [7, 1, 8],
            [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9],
            [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1],
        ],
        dtype=np.int32,
    )

    for _ in range(subdivisions):
        mid_cache: dict[tuple[int, int], int] = {}
        new_verts = list(verts)
        new_faces = []

        def midpoint(i: int, j: int) -> int:
            key = (i, j) if i < j else (j, i)
            idx = mid_cache.get(key)
            if idx is not None:
                return idx
            m = verts[i] + verts[j]
            m /= np.linalg.norm(m)
            idx = len(new_verts)
            new_verts.append(m)
            mid_cache[key] = idx
            return idx

        for a, b, c in faces:
            ab = midpoint(int(a), int(b))
            bc = midpoint(int(b), int(c))
            ca = midpoint(int(c), int(a))
            new_faces.append((a, ab, ca))
            new_faces.append((b, bc, ab))
            new_faces.append((c, ca, bc))
            new_faces.append((ab, bc, ca))

        verts = np.asarray(new_verts, dtype=np.float64)
        faces = np.asarray(new_faces, dtype=np.int32)

    _ICO_CACHE[subdivisions] = (verts, faces)
    return verts, faces


# ---------------------------------------------------------------------------
# Pure-NumPy vectorized 3D gradient / value noise (deterministic per seed)
# ---------------------------------------------------------------------------

def _hash3(ix: np.ndarray, iy: np.ndarray, iz: np.ndarray, seed: int) -> np.ndarray:
    """Fast deterministic integer hash -> float in [-1, 1]."""
    seed_u32 = np.uint32((seed * 1274126177) & 0xFFFFFFFF)
    with np.errstate(over="ignore"):
        h = (
            ix.astype(np.uint32) * np.uint32(374761393)
            + iy.astype(np.uint32) * np.uint32(668265263)
            + iz.astype(np.uint32) * np.uint32(2147483647)
            + seed_u32
        )
        h = (h ^ (h >> np.uint32(13))) * np.uint32(1274126177)
        h = h ^ (h >> np.uint32(16))
    return (h.astype(np.float64) / 2147483648.0) - 1.0


def value_noise_3d(pts: np.ndarray, freq: float, seed: int) -> np.ndarray:
    """Smooth quintic-interpolated 3D value noise in [-1, 1]."""
    p = pts * freq
    i0 = np.floor(p).astype(np.int64)
    f = p - i0
    # Quintic fade: 6t^5 - 15t^4 + 10t^3
    u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0)

    x0, y0, z0 = i0[:, 0], i0[:, 1], i0[:, 2]
    x1, y1, z1 = x0 + 1, y0 + 1, z0 + 1
    ux, uy, uz = u[:, 0], u[:, 1], u[:, 2]

    c000 = _hash3(x0, y0, z0, seed)
    c100 = _hash3(x1, y0, z0, seed)
    c010 = _hash3(x0, y1, z0, seed)
    c110 = _hash3(x1, y1, z0, seed)
    c001 = _hash3(x0, y0, z1, seed)
    c101 = _hash3(x1, y0, z1, seed)
    c011 = _hash3(x0, y1, z1, seed)
    c111 = _hash3(x1, y1, z1, seed)

    c00 = c000 * (1.0 - ux) + c100 * ux
    c10 = c010 * (1.0 - ux) + c110 * ux
    c01 = c001 * (1.0 - ux) + c101 * ux
    c11 = c011 * (1.0 - ux) + c111 * ux

    c0 = c00 * (1.0 - uy) + c10 * uy
    c1 = c01 * (1.0 - uy) + c11 * uy
    return c0 * (1.0 - uz) + c1 * uz


def ridged_noise_3d(pts: np.ndarray, freq: float, seed: int) -> np.ndarray:
    """Ridged crack/fissure noise in [0, 1] with sharp valleys at zero-crossings."""
    n = value_noise_3d(pts, freq, seed)
    r = 1.0 - np.abs(n)
    return r * r


def _rotation_matrix_xyz(rx: float, ry: float, rz: float) -> np.ndarray:
    cx, sx = math.cos(rx), math.sin(rx)
    cy, sy = math.cos(ry), math.sin(ry)
    cz, sz = math.cos(rz), math.sin(rz)
    Rx = np.array([[1, 0, 0], [0, cx, -sx], [0, sx, cx]], dtype=np.float64)
    Ry = np.array([[cy, 0, sy], [0, 1, 0], [-sy, 0, cy]], dtype=np.float64)
    Rz = np.array([[cz, -sz, 0], [sz, cz, 0], [0, 0, 1]], dtype=np.float64)
    return Rz @ Ry @ Rx


def _smooth_clamp_plane(vals: np.ndarray, limit: float, k: float) -> np.ndarray:
    """Smoothly clamp values above `limit` with transition sharpness `k`.

    Preserves crisp weathered rock arrises along cleavage fracture planes.
    """
    # smooth_min(vals, limit, k) = limit - softplus(limit - vals)
    d = (limit - vals) / k
    # Numerically stable softplus: max(d, 0) + log(1 + exp(-|d|))
    sp = np.maximum(d, 0.0) + np.log1p(np.exp(-np.abs(d)))
    return limit - k * sp


# ---------------------------------------------------------------------------
# Stone geometry + metadata
# ---------------------------------------------------------------------------

@dataclass
class SculptedStone:
    stone_id: str
    role: str  # footing, body, jumper, spanner, pinning, through, quoin, coping, tumbled
    verts_world: np.ndarray  # (N, 3) float64 in Blender Z-up
    faces: np.ndarray        # (M, 3) int32 outward CCW
    colors_rgba: np.ndarray  # (N, 4) float32 per-vertex geological variation
    uv_local: np.ndarray     # (N, 2) float32 triplanar/box-projected into G16 rock_lichen
    center_world: np.ndarray # (3,) float64
    dims_local: tuple[float, float, float]  # (length_along_wall, depth_across, height)
    shape_descriptor: list[float]  # 24-dim scale/rotation-normalized shape fingerprint
    shape_hash: str                # sha256 of normalized local sculpted shape


def compute_shape_signature(local_verts: np.ndarray) -> tuple[list[float], str]:
    """Scale-invariant and translation-invariant geometric fingerprint of a single stone.

    Normalizes vertices to zero mean and unit RMS radius so even a uniformly scaled
    copy of the same stone produces the EXACT same descriptor (and gets caught by the
    unique-stone test!).
    """
    centered = local_verts - local_verts.mean(axis=0, keepdims=True)
    rms = float(np.sqrt(np.mean(np.sum(centered * centered, axis=1))))
    if rms < 1e-9:
        rms = 1.0
    normed = centered / rms
    radii = np.linalg.norm(normed, axis=1)

    # Quantiles of normalized radii + sorted PCA singular values + radial directional moments
    q_pts = np.linspace(0.05, 0.95, 15)
    r_quantiles = np.quantile(radii, q_pts)

    cov = (normed.T @ normed) / max(1, len(normed))
    eigvals = np.sort(np.linalg.eigvalsh(cov))  # 3 ascending eigenvalues

    # Octant mean radii (8 octants -> captures asymmetry & wedge skew)
    oct_means = []
    for sx in (-1.0, 1.0):
        for sy in (-1.0, 1.0):
            for sz in (-1.0, 1.0):
                mask = (normed[:, 0] * sx >= 0) & (normed[:, 1] * sy >= 0) & (normed[:, 2] * sz >= 0)
                oct_means.append(float(radii[mask].mean()) if np.any(mask) else 0.0)
    # Sort octant means to remain orientation-invariant yet shape-sensitive
    oct_sorted = sorted(oct_means)

    desc = [round(float(x), 5) for x in list(r_quantiles) + list(eigvals) + oct_sorted[:6]]
    rounded_bytes = np.round(np.sort(radii), 4).astype(np.float32).tobytes()
    h = hashlib.sha256(rounded_bytes).hexdigest()[:16]
    return desc, h


def _box_project_uv(verts: np.ndarray, faces: np.ndarray, rng: SeededRng, scale_m: float = 0.65) -> np.ndarray:
    """Per-vertex box-projected UVs with unique stone offset & rotation into G16 rock_lichen."""
    # Compute vertex normals
    v0 = verts[faces[:, 0]]
    v1 = verts[faces[:, 1]]
    v2 = verts[faces[:, 2]]
    fn = np.cross(v1 - v0, v2 - v0)
    vn = np.zeros_like(verts)
    np.add.at(vn, faces[:, 0], fn)
    np.add.at(vn, faces[:, 1], fn)
    np.add.at(vn, faces[:, 2], fn)
    abs_n = np.abs(vn)

    dom = np.argmax(abs_n, axis=1)
    uv = np.zeros((len(verts), 2), dtype=np.float64)
    m0 = dom == 0
    m1 = dom == 1
    m2 = dom == 2
    uv[m0, 0] = verts[m0, 1]
    uv[m0, 1] = verts[m0, 2]
    uv[m1, 0] = verts[m1, 0]
    uv[m1, 1] = verts[m1, 2]
    uv[m2, 0] = verts[m2, 0]
    uv[m2, 1] = verts[m2, 1]

    # Unique per-stone rotation, scale jitter, and translation inside [0, 1]^2 tileable G16 photo
    ang = rng.between(0.0, 2.0 * math.pi)
    ca, sa = math.cos(ang), math.sin(ang)
    s = rng.between(0.80, 1.35) / scale_m
    u_rot = (uv[:, 0] * ca - uv[:, 1] * sa) * s + rng.between(0.0, 1.0)
    v_rot = (uv[:, 0] * sa + uv[:, 1] * ca) * s + rng.between(0.0, 1.0)
    return np.stack([u_rot, v_rot], axis=1).astype(np.float32)


def sculpt_fieldstone(
    stone_id: str,
    role: str,
    size_xyz: tuple[float, float, float],
    center_world: np.ndarray,
    frame_basis: np.ndarray,
    subdivisions: int = 2,
    wall_height_frac: float = 0.5,
    is_hearting: bool = False,
) -> SculptedStone:
    """Sculpt one completely unique coastal fieldstone using 3-frequency noise + cleavage planes.

    Args:
        stone_id: Globally unique deterministic seed string (e.g. "straight:front:042").
        role: Masonry role ("footing", "body", "jumper", "spanner", "pinning", "through",
              "quoin", "coping", "tumbled").
        size_xyz: Target (length_u, depth_v, height_w) in meters in the local wall frame:
                  u = along wall tangent, v = across wall thickness (outward +), w = up (+Z).
        center_world: (3,) world center in Blender Z-up coordinates.
        frame_basis: (3, 3) matrix whose columns are [tangent_u, outward_v, up_w].
        subdivisions: Icosphere subdivision level (2 -> 320 tris, 3 -> 1280 tris).
        wall_height_frac: Normalized height in [0, 1] for authentic lichen/dampness gradients.
        is_hearting: True for recessed dark rubble core blocks.
    """
    rng = SeededRng(f"fieldstone::{stone_id}::{role}")
    base_v, base_f = _build_icosphere(subdivisions)
    pts = base_v.copy()

    # 1. Start from crisp split-fieldstone superellipsoid core (angular weathered shoulders, never round river pebbles)
    p_exp = rng.between(2.65, 4.15) if role != "pinning" else rng.between(2.55, 3.85)
    abs_p = np.abs(pts)
    lp_norm = np.power(np.sum(np.power(abs_p, p_exp), axis=1, keepdims=True), 1.0 / p_exp)
    pts = pts / np.maximum(lp_norm, 1e-6)

    # 2. Asymmetric wedge/taper/skew envelope (NO symmetric bricks!)
    taper_u_by_w = rng.between(-0.24, 0.24)     # narrower top or bottom
    taper_w_by_u = rng.between(-0.22, 0.22)     # sloped top/bottom along wall
    taper_v_by_w = rng.between(-0.18, 0.16)     # wedge thinner toward top or back
    skew_u = rng.between(-0.20, 0.20)           # rhomboid shear
    skew_w = rng.between(-0.15, 0.15)
    belly_v = rng.between(-0.10, 0.16)          # slight outward rock belly or concavity

    u, v, w = pts[:, 0].copy(), pts[:, 1].copy(), pts[:, 2].copy()
    u = u * (1.0 + taper_u_by_w * w) + skew_u * w
    w = w * (1.0 + taper_w_by_u * u) + skew_w * u
    v = v * (1.0 + taper_v_by_w * w) + belly_v * (1.0 - 0.5 * (u * u + w * w))
    pts = np.stack([u, v, w], axis=1)

    # 3. Cleavage fracture planes (4 to 7 split stone faces with crisp weathered arrises)
    #    Every stone gets unique plane normals and offsets in normalized [-1, 1]^3 space.
    planes: list[tuple[np.ndarray, float, float]] = []

    # Top and bottom natural sedimentary/split bedding planes (tilted uniquely per stone!)
    top_tilt_u = rng.between(-0.22, 0.22)
    top_tilt_v = rng.between(-0.20, 0.16)
    n_top = np.array([top_tilt_u, top_tilt_v, 1.0], dtype=np.float64)
    n_top /= np.linalg.norm(n_top)
    planes.append((n_top, rng.between(0.78, 0.96), rng.between(0.032, 0.068)))

    bot_tilt_u = rng.between(-0.18, 0.18)
    bot_tilt_v = rng.between(-0.15, 0.15)
    n_bot = np.array([bot_tilt_u, bot_tilt_v, -1.0], dtype=np.float64)
    n_bot /= np.linalg.norm(n_bot)
    planes.append((n_bot, rng.between(0.80, 0.96), rng.between(0.032, 0.068)))

    # Outward visible face cleavage plane (flat-ish split rock face catching raking light!)
    face_tilt_u = rng.between(-0.26, 0.26)
    face_tilt_w = rng.between(-0.22, 0.24)
    n_face = np.array([face_tilt_u, 1.0, face_tilt_w], dtype=np.float64)
    n_face /= np.linalg.norm(n_face)
    planes.append((n_face, rng.between(0.76, 0.96), rng.between(0.028, 0.065)))

    # 2 to 4 angled broken side/shoulder/corner fracture planes!
    n_extra = 2 + (rng.u32() % 3)
    for k in range(n_extra):
        az = rng.between(0.0, 2.0 * math.pi)
        el = rng.between(-0.55, 0.65)
        nx = math.cos(el) * math.cos(az)
        ny = math.cos(el) * math.sin(az)
        nz = math.sin(el)
        nk = np.array([nx, ny, nz], dtype=np.float64)
        nk /= np.linalg.norm(nk)
        dk = rng.between(0.72, 0.96)
        kk = rng.between(0.030, 0.072)
        planes.append((nk, dk, kk))

    # Apply cleavage plane smooth-clamping iteratively in unit space
    for nk, dk, kk in planes:
        proj = pts @ nk
        clamped = _smooth_clamp_plane(proj, dk, kk)
        pts = pts + (clamped - proj)[:, None] * nk[None, :]

    # 4. Multi-scale 3-frequency 3D rock noise (Item #3 method)
    #    Randomly rotated anisotropic bedding frame per stone so strata directions vary!
    bed_rot = _rotation_matrix_xyz(
        rng.between(-0.35, 0.35),
        rng.between(-0.35, 0.35),
        rng.between(0.0, 2.0 * math.pi),
    )
    offset = np.array([rng.between(-50.0, 50.0), rng.between(-50.0, 50.0), rng.between(-50.0, 50.0)])
    p_rot = (pts @ bed_rot.T) + offset[None, :]

    s_macro = rng.u32()
    s_meso = rng.u32()
    s_crack = rng.u32()
    s_micro = rng.u32()

    # Radial direction for displacement
    r_len = np.linalg.norm(pts, axis=1, keepdims=True)
    r_dir = pts / np.maximum(r_len, 1e-6)

    # Freq 1: Macro irregular rock mass (1.5 - 2.4 cycles)
    f1 = rng.between(1.45, 2.35)
    amp1 = rng.between(0.09, 0.16)
    n1 = value_noise_3d(p_rot, f1, s_macro)

    # Freq 2: Meso stratified bedding ledges + ridged fracture cracks (4.5 - 8.0 cycles)
    # Stretch along bedding plane (z compressed 1.8x) to produce crisp split slate/whinstone layers!
    p_strata = p_rot.copy()
    p_strata[:, 2] *= rng.between(1.5, 2.4)
    f2 = rng.between(4.2, 7.6)
    amp2 = rng.between(0.035, 0.068)
    n2 = value_noise_3d(p_strata, f2, s_meso)
    # Sharp fracture crevices (inward-carved cracks along ridged zero-crossings)
    cracks = ridged_noise_3d(p_rot, rng.between(3.2, 5.8), s_crack)
    crack_carve = -rng.between(0.025, 0.055) * np.power(cracks, 3.0)

    # Freq 3: Micro crystalline rock grain & coastal pitting (15 - 26 cycles)
    f3 = rng.between(15.0, 26.0)
    amp3 = rng.between(0.010, 0.022)
    n3 = value_noise_3d(p_rot, f3, s_micro)

    disp = amp1 * n1 + amp2 * n2 + crack_carve + amp3 * n3
    pts = pts + r_dir * disp[:, None]

    # 5. Scale to target physical meters (fuller 0.56 half-extents so split stones seat tightly with crisp joints)
    half_ext = np.array([size_xyz[0] * 0.56, size_xyz[1] * 0.54, size_xyz[2] * 0.56], dtype=np.float64)
    local_m = pts * half_ext[None, :]

    # Re-center local_m around 0 and enforce tight bounding height/width sanity
    local_m -= local_m.mean(axis=0, keepdims=True)
    # Slight random natural stone tilt / cant in local frame (authentic dry-stone settling!)
    if role == "coping":
        # Coping stones are angled/canted sharply along the wall (handled mostly by packer,
        # plus slight unique wobble here)
        tilt = _rotation_matrix_xyz(
            rng.between(-0.07, 0.07),
            rng.between(-0.08, 0.08),
            rng.between(-0.08, 0.08),
        )
    elif role in ("pinning", "tumbled"):
        tilt = _rotation_matrix_xyz(
            rng.between(-0.18, 0.18),
            rng.between(-0.22, 0.22),
            rng.between(-0.25, 0.25),
        )
    else:
        tilt = _rotation_matrix_xyz(
            rng.between(-0.06, 0.06),
            rng.between(-0.10, 0.10),
            rng.between(-0.07, 0.07),
        )
    local_m = local_m @ tilt.T

    # Compute unique shape fingerprint BEFORE transforming to world position
    desc, shash = compute_shape_signature(local_m)

    # Transform to world coordinates
    verts_world = (local_m @ frame_basis.T) + center_world[None, :]

    # Compute world vertex normals for top/bottom weathering masks
    v0 = verts_world[base_f[:, 0]]
    v1 = verts_world[base_f[:, 1]]
    v2 = verts_world[base_f[:, 2]]
    fn = np.cross(v1 - v0, v2 - v0)
    vn = np.zeros_like(verts_world)
    np.add.at(vn, base_f[:, 0], fn)
    np.add.at(vn, base_f[:, 1], fn)
    np.add.at(vn, base_f[:, 2], fn)
    vn /= np.maximum(np.linalg.norm(vn, axis=1, keepdims=True), 1e-8)

    # 6. Per-stone geological color & weathering attributes (R=val, G=temp, B=lichen, A=moss/damp)
    #    Strong genuine stone-to-stone geological variety (slate, whinstone, warm granite, buff, dark basalt)
    archetype = rng.random()
    if is_hearting:
        stone_val = rng.between(0.18, 0.32)
        stone_temp = rng.between(0.35, 0.55)
        stone_lichen = 0.0
        stone_moss = rng.between(0.45, 0.85)
    elif archetype < 0.22:
        # Dark slate / wet basalt-grey fieldstone
        stone_val = rng.between(0.55, 0.74)
        stone_temp = rng.between(0.18, 0.36)
        stone_lichen = rng.between(0.10, 0.45)
        stone_moss = rng.between(0.15, 0.55)
    elif archetype < 0.52:
        # Classic cool northern coastal grey whinstone/granite
        stone_val = rng.between(0.76, 1.02)
        stone_temp = rng.between(0.38, 0.54)
        stone_lichen = rng.between(0.25, 0.72)
        stone_moss = rng.between(0.08, 0.38)
    elif archetype < 0.80:
        # Warm weathered grey-buff / iron-stained sandstone-granite
        stone_val = rng.between(0.84, 1.12)
        stone_temp = rng.between(0.58, 0.84)
        stone_lichen = rng.between(0.20, 0.65)
        stone_moss = rng.between(0.05, 0.32)
    else:
        # Pale silver-grey lichen-crusted boulder
        stone_val = rng.between(0.96, 1.22)
        stone_temp = rng.between(0.42, 0.68)
        stone_lichen = rng.between(0.45, 0.92)
        stone_moss = rng.between(0.04, 0.24)

    # Vertex-level modulation: cracks slightly darker, upward faces hold lichen, base/underside holds moss
    up_mask = np.clip((vn[:, 2] - 0.15) / 0.70, 0.0, 1.0)
    down_mask = np.clip((-vn[:, 2] + 0.15) / 0.75, 0.0, 1.0)
    base_damp = np.clip(1.0 - (verts_world[:, 2] / 0.42), 0.0, 1.0)
    # Subtle per-vertex tonal variation + crack darkening
    crack_dark = 1.0 - 0.28 * np.power(cracks, 2.5)
    val_v = np.clip(stone_val * crack_dark * (0.94 + 0.12 * n1), 0.12, 1.35)
    temp_v = np.clip(stone_temp + 0.08 * n2, 0.0, 1.0)
    # Lichen thrives on upper wall faces, coping stones, and sunlit tops
    lichen_height_boost = 0.45 + 0.65 * wall_height_frac + (0.25 if role == "coping" else 0.0)
    lichen_v = np.clip(stone_lichen * lichen_height_boost * (0.35 + 0.75 * up_mask) * (0.65 + 0.55 * np.maximum(0.0, n1)), 0.0, 1.0)
    # Moss thrives in lower damp footing crevices, shaded undersides, and deep pockets
    moss_v = np.clip(
        (stone_moss * (0.30 + 0.95 * base_damp) + 0.32 * down_mask * base_damp)
        * (0.6 + 0.6 * np.maximum(0.0, -n1))
        + (0.45 if is_hearting else 0.0),
        0.0,
        1.0,
    )

    # Pack into [0, 1] RGBA (val scaled by 1/1.4 so values > 1.0 survive 8-bit/float cleanly)
    colors = np.stack(
        [
            np.clip(val_v / 1.4, 0.0, 1.0),
            temp_v,
            lichen_v,
            moss_v,
        ],
        axis=1,
    ).astype(np.float32)

    uv_local = _box_project_uv(local_m, base_f, rng, scale_m=0.58)

    return SculptedStone(
        stone_id=stone_id,
        role=role,
        verts_world=verts_world,
        faces=base_f.copy(),
        colors_rgba=colors,
        uv_local=uv_local,
        center_world=center_world.copy(),
        dims_local=size_xyz,
        shape_descriptor=desc,
        shape_hash=shash,
    )
