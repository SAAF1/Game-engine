"""Deterministic multi-scale high-poly (>= 60,000 tris) northern coastal rock sculptor.

Builds 6 distinct coastal rock archetypes from a uniform-density watertight icosphere
(subdivisions=6 -> 81,920 triangles, 40,962 vertices) using pure vectorized NumPy + SciPy
displacement at three explicit physical spatial-frequency scales:

  - Macro (0.40 - 1.50 m): asymmetric massing, inclined tectonic strata terraces,
    softened cleavage shear planes (rounded via smooth-minimum, never sharp crystals),
    wave-rounded lower flank, and seated base flattening (min_z = 0 in Blender Z-up).
  - Meso  (0.08 - 0.35 m): domain-warped 3D Worley/Voronoi (F2 - F1) fracture cracks
    at two crack scales, ridged multifractal ledges, and differential strata undercuts.
  - Micro (0.01 - 0.06 m): 3-octave granular crystalline roughness, spalled rock flakes,
    and sea-spray tafoni pitting concentrated on lower wave-splashed flanks.

All noise and Voronoi lattices are 100% deterministic from integer seeds (no OS entropy,
no Python hash() randomness). Coordinates inside Blender are Z-up metres; glTF export
converts Z-up -> Y-up so Blender min_z = 0 becomes engine min_y = 0.
"""

from __future__ import annotations

import math
from dataclasses import dataclass
from typing import Sequence

import bpy
import bmesh
import numpy as np
from mathutils import Vector
from scipy.spatial import cKDTree

HIGHPOLY_SUBDIVISIONS = 7  # 20 * 4^(7-1) = 81,920 triangles (>= 65,000 and >= 60,000 spec)
MIN_HIGHPOLY_TRIS = 60_000


@dataclass(frozen=True)
class RockSpec:
    """Geological parameters for one northern coastal rock archetype."""

    name: str
    seed: int
    description: str
    # Target approximate dimensions in Blender Z-up metres: (width X, depth Y, height Z)
    size_xyz: tuple[float, float, float]
    # Macro strata dip normal (normalized internally) and bed spacing (metres)
    strata_axis: tuple[float, float, float]
    strata_wavelength: float
    strata_strength: float
    strata_step_sharpness: float
    # Soft cleavage planes: count, distance factor, rounding smoothness, warp
    cleavage_count: int
    cleavage_radius: float
    cleavage_smooth: float
    cleavage_strength: float
    # Macro asymmetric massing noise (wavelength in metres, amplitude fraction)
    macro_wavelength: float
    macro_amp: float
    # Wave rounding on lower zone & seated base flattening
    wave_round_height: float
    base_flatten_z: float
    # Meso primary & secondary Voronoi crack networks (cell size in metres, depth in metres)
    crack1_cell: float
    crack1_width: float
    crack1_depth: float
    crack2_cell: float
    crack2_width: float
    crack2_depth: float
    # Meso ridged multifractal ledges
    ridge_wavelength: float
    ridge_amp: float
    # Micro crystalline grain & sea-spray pitting (depth in metres)
    micro_amp: float
    pit_amp: float
    # Optional secondary lobe offset/scale for clustered boulders (e.g. mossy_cobble_cluster)
    secondary_lobe: tuple[float, float, float, float] | None = None
    # Surface look parameters for Cycles G16 rock_lichen / rock_tide blending
    tide_line_frac: float = 0.34
    lichen_strength: float = 0.65
    wetness: float = 0.55
    # LOD screen heights for tools/cooker
    lod_screen_heights: tuple[float, float, float] = (0.45, 0.16, 0.0)


ROCK_SPECS: dict[str, RockSpec] = {
    "sea_boulder": RockSpec(
        name="sea_boulder",
        seed=104729,
        description="Wave-rounded granite shore boulder with weathered bedding cracks (~2.1 m wide)",
        size_xyz=(2.10, 1.68, 1.16),
        strata_axis=(0.24, 0.16, 0.96),
        strata_wavelength=0.42,
        strata_strength=0.045,
        strata_step_sharpness=2.2,
        cleavage_count=4,
        cleavage_radius=0.84,
        cleavage_smooth=0.28,
        cleavage_strength=0.55,
        macro_wavelength=1.25,
        macro_amp=0.14,
        wave_round_height=0.45,
        base_flatten_z=0.16,
        crack1_cell=0.52,
        crack1_width=0.055,
        crack1_depth=0.055,
        crack2_cell=0.21,
        crack2_width=0.032,
        crack2_depth=0.022,
        ridge_wavelength=0.28,
        ridge_amp=0.032,
        micro_amp=0.014,
        pit_amp=0.022,
        tide_line_frac=0.42,
        lichen_strength=0.58,
        wetness=0.68,
    ),
    "tidal_outcrop": RockSpec(
        name="tidal_outcrop",
        seed=209715,
        description="Layered coastal bedrock shelf with wet tidal base and lichened top (~3.4 m wide)",
        size_xyz=(3.40, 2.32, 1.12),
        strata_axis=(0.30, -0.14, 0.94),
        strata_wavelength=0.30,
        strata_strength=0.095,
        strata_step_sharpness=4.2,
        cleavage_count=5,
        cleavage_radius=0.86,
        cleavage_smooth=0.22,
        cleavage_strength=0.68,
        macro_wavelength=1.45,
        macro_amp=0.16,
        wave_round_height=0.36,
        base_flatten_z=0.20,
        crack1_cell=0.64,
        crack1_width=0.062,
        crack1_depth=0.078,
        crack2_cell=0.24,
        crack2_width=0.036,
        crack2_depth=0.030,
        ridge_wavelength=0.32,
        ridge_amp=0.048,
        micro_amp=0.016,
        pit_amp=0.026,
        tide_line_frac=0.48,
        lichen_strength=0.72,
        wetness=0.78,
    ),
    "split_talus": RockSpec(
        name="split_talus",
        seed=314159,
        description="Fractured angular cliff-fall block with weathered cleaved faces and stepped strata (~1.8 m wide)",
        size_xyz=(1.82, 1.46, 1.24),
        strata_axis=(-0.38, 0.25, 0.89),
        strata_wavelength=0.34,
        strata_strength=0.068,
        strata_step_sharpness=3.4,
        cleavage_count=6,
        cleavage_radius=0.79,
        cleavage_smooth=0.17,
        cleavage_strength=0.82,
        macro_wavelength=0.95,
        macro_amp=0.13,
        wave_round_height=0.22,
        base_flatten_z=0.15,
        crack1_cell=0.46,
        crack1_width=0.048,
        crack1_depth=0.068,
        crack2_cell=0.19,
        crack2_width=0.028,
        crack2_depth=0.026,
        ridge_wavelength=0.24,
        ridge_amp=0.042,
        micro_amp=0.015,
        pit_amp=0.016,
        tide_line_frac=0.24,
        lichen_strength=0.74,
        wetness=0.38,
    ),
    "shore_slab": RockSpec(
        name="shore_slab",
        seed=428571,
        description="Low tilted bedded slab with deep erosion fissures for beach/quay edge (~2.6 m wide)",
        size_xyz=(2.62, 1.88, 0.72),
        strata_axis=(0.22, 0.18, 0.96),
        strata_wavelength=0.22,
        strata_strength=0.072,
        strata_step_sharpness=4.0,
        cleavage_count=5,
        cleavage_radius=0.85,
        cleavage_smooth=0.20,
        cleavage_strength=0.65,
        macro_wavelength=1.20,
        macro_amp=0.13,
        wave_round_height=0.38,
        base_flatten_z=0.22,
        crack1_cell=0.56,
        crack1_width=0.056,
        crack1_depth=0.062,
        crack2_cell=0.22,
        crack2_width=0.032,
        crack2_depth=0.024,
        ridge_wavelength=0.26,
        ridge_amp=0.034,
        micro_amp=0.013,
        pit_amp=0.020,
        tide_line_frac=0.45,
        lichen_strength=0.60,
        wetness=0.65,
    ),
    "skerry_crag": RockSpec(
        name="skerry_crag",
        seed=539281,
        description="Tall wind-and-wave-eroded headland crag with stratified ledges (~3.0 m wide x 2.2 m tall)",
        size_xyz=(3.02, 2.14, 2.20),
        strata_axis=(-0.20, 0.28, 0.94),
        strata_wavelength=0.38,
        strata_strength=0.115,
        strata_step_sharpness=3.8,
        cleavage_count=6,
        cleavage_radius=0.82,
        cleavage_smooth=0.21,
        cleavage_strength=0.74,
        macro_wavelength=1.35,
        macro_amp=0.18,
        wave_round_height=0.30,
        base_flatten_z=0.14,
        crack1_cell=0.60,
        crack1_width=0.060,
        crack1_depth=0.090,
        crack2_cell=0.24,
        crack2_width=0.034,
        crack2_depth=0.032,
        ridge_wavelength=0.30,
        ridge_amp=0.056,
        micro_amp=0.017,
        pit_amp=0.024,
        tide_line_frac=0.34,
        lichen_strength=0.78,
        wetness=0.52,
    ),
    "mossy_cobble_cluster": RockSpec(
        name="mossy_cobble_cluster",
        seed=647381,
        description="Partially embedded rounded headland boulder cluster for turf/wall transitions (~1.3 m wide)",
        size_xyz=(1.32, 1.14, 0.68),
        strata_axis=(0.15, -0.22, 0.96),
        strata_wavelength=0.28,
        strata_strength=0.036,
        strata_step_sharpness=2.0,
        cleavage_count=4,
        cleavage_radius=0.88,
        cleavage_smooth=0.30,
        cleavage_strength=0.45,
        macro_wavelength=0.72,
        macro_amp=0.12,
        wave_round_height=0.48,
        base_flatten_z=0.22,
        crack1_cell=0.36,
        crack1_width=0.044,
        crack1_depth=0.044,
        crack2_cell=0.15,
        crack2_width=0.025,
        crack2_depth=0.018,
        ridge_wavelength=0.20,
        ridge_amp=0.026,
        micro_amp=0.011,
        pit_amp=0.014,
        secondary_lobe=(0.34, 0.16, -0.06, 0.68),
        tide_line_frac=0.22,
        lichen_strength=0.86,
        wetness=0.32,
    ),
}

ROCK_ORDER: list[str] = [
    "sea_boulder",
    "tidal_outcrop",
    "split_talus",
    "shore_slab",
    "skerry_crag",
    "mossy_cobble_cluster",
]


# ---------------------------------------------------------------------------
# Pure-NumPy deterministic 3D gradient noise & Voronoi fracture fields
# ---------------------------------------------------------------------------

def _build_perm_table(seed: int) -> tuple[np.ndarray, np.ndarray]:
    """Deterministic 256-entry permutation table and unit 3D gradient directions."""
    rng = np.random.default_rng(np.random.PCG64(seed))
    p = rng.permutation(256).astype(np.int32)
    perm = np.concatenate([p, p])
    # 32 well-distributed gradient directions on the unit sphere (deterministic)
    vecs = rng.normal(size=(32, 3))
    vecs /= np.linalg.norm(vecs, axis=1, keepdims=True) + 1e-12
    return perm, vecs.astype(np.float64)


def _fade(t: np.ndarray) -> np.ndarray:
    return t * t * t * (t * (t * 6.0 - 15.0) + 10.0)


def grad_noise_3d(pts: np.ndarray, seed: int) -> np.ndarray:
    """Vectorized 3D Perlin gradient noise returning values in roughly [-1, 1]."""
    perm, grads = _build_perm_table(seed)
    p0 = np.floor(pts).astype(np.int32)
    f = pts - p0
    u = _fade(f[:, 0])
    v = _fade(f[:, 1])
    w = _fade(f[:, 2])

    xi = p0[:, 0] & 255
    yi = p0[:, 1] & 255
    zi = p0[:, 2] & 255

    def corner(dx: int, dy: int, dz: int) -> np.ndarray:
        h = perm[perm[perm[xi + dx] + yi + dy] + zi + dz] & 31
        g = grads[h]
        return g[:, 0] * (f[:, 0] - dx) + g[:, 1] * (f[:, 1] - dy) + g[:, 2] * (f[:, 2] - dz)

    n000 = corner(0, 0, 0)
    n100 = corner(1, 0, 0)
    n010 = corner(0, 1, 0)
    n110 = corner(1, 1, 0)
    n001 = corner(0, 0, 1)
    n101 = corner(1, 0, 1)
    n011 = corner(0, 1, 1)
    n111 = corner(1, 1, 1)

    nx00 = n000 + u * (n100 - n000)
    nx10 = n010 + u * (n110 - n010)
    nx01 = n001 + u * (n101 - n001)
    nx11 = n011 + u * (n111 - n011)

    nxy0 = nx00 + v * (nx10 - nx00)
    nxy1 = nx01 + v * (nx11 - nx01)
    return 1.45 * (nxy0 + w * (nxy1 - nxy0))


def fbm_3d(pts: np.ndarray, wavelength: float, octaves: int, seed: int, lacunarity: float = 2.07, gain: float = 0.5) -> np.ndarray:
    """Multi-octave 3D fBm normalized to roughly [-1, 1]."""
    out = np.zeros(len(pts), dtype=np.float64)
    amp = 1.0
    freq = 1.0 / max(wavelength, 1e-4)
    norm = 0.0
    for o in range(octaves):
        out += amp * grad_noise_3d(pts * freq + (o * 17.31), seed + o * 7919)
        norm += amp
        amp *= gain
        freq *= lacunarity
    return out / max(norm, 1e-8)


def ridged_fbm_3d(pts: np.ndarray, wavelength: float, octaves: int, seed: int) -> np.ndarray:
    """Ridged multifractal 3D noise in [0, 1] with crisp rock-ridge crests."""
    out = np.zeros(len(pts), dtype=np.float64)
    amp = 1.0
    freq = 1.0 / max(wavelength, 1e-4)
    weight = np.ones(len(pts), dtype=np.float64)
    norm = 0.0
    for o in range(octaves):
        n = grad_noise_3d(pts * freq + (o * 11.73), seed + o * 6271)
        signal = 1.0 - np.abs(np.clip(n, -1.0, 1.0))
        signal = signal * signal * weight
        weight = np.clip(signal * 1.8, 0.15, 1.0)
        out += signal * amp
        norm += amp
        amp *= 0.48
        freq *= 2.13
    return out / max(norm, 1e-8)


def voronoi_edge_distance(pts: np.ndarray, cell_size: float, seed: int, warp_amp: float = 0.25) -> tuple[np.ndarray, np.ndarray]:
    """Return (f2 - f1, cell_id_hash) on a domain-warped 3D jittered Voronoi lattice.

    f2 - f1 approaches 0 directly on Voronoi cell faces, producing sharp organic
    fracture crevices when domain-warped by 3D gradient noise.
    """
    warp = np.column_stack([
        grad_noise_3d(pts / (cell_size * 1.45) + 3.1, seed + 101),
        grad_noise_3d(pts / (cell_size * 1.45) + 19.7, seed + 211),
        grad_noise_3d(pts / (cell_size * 1.45) + 41.3, seed + 307),
    ])
    wpts = pts + warp * (cell_size * warp_amp)

    pmin = np.floor(wpts.min(axis=0) / cell_size).astype(np.int32) - 2
    pmax = np.ceil(wpts.max(axis=0) / cell_size).astype(np.int32) + 2

    xs = np.arange(pmin[0], pmax[0] + 1)
    ys = np.arange(pmin[1], pmax[1] + 1)
    zs = np.arange(pmin[2], pmax[2] + 1)
    gx, gy, gz = np.meshgrid(xs, ys, zs, indexing="ij")
    grid = np.column_stack([gx.ravel(), gy.ravel(), gz.ravel()]).astype(np.float64)

    rng = np.random.default_rng(np.random.PCG64(seed + 997))
    jitter = rng.uniform(0.12, 0.88, size=grid.shape)
    sites = (grid + jitter) * cell_size
    cell_vals = rng.uniform(0.0, 1.0, size=len(sites))

    tree = cKDTree(sites)
    dists, idxs = tree.query(wpts, k=2)
    f2_minus_f1 = (dists[:, 1] - dists[:, 0]) / max(cell_size, 1e-4)
    return f2_minus_f1, cell_vals[idxs[:, 0]]


def _smoothstep(edge0: float, edge1: float, x: np.ndarray) -> np.ndarray:
    t = np.clip((x - edge0) / max(edge1 - edge0, 1e-8), 0.0, 1.0)
    return t * t * (3.0 - 2.0 * t)


def _smin(a: np.ndarray, b: np.ndarray, k: float) -> np.ndarray:
    """Polynomial smooth-minimum (Inigo Quilez) for rounded geological cleavage."""
    h = np.maximum(k - np.abs(a - b), 0.0) / max(k, 1e-6)
    return np.minimum(a, b) - h * h * k * 0.25


def _strata_terrace(u: np.ndarray, sharpness: float) -> np.ndarray:
    """C-infinity continuous asymmetric sedimentary/metamorphic strata waveform in [-1, 1].

    Uses smooth periodic harmonics plus a continuous periodic bedding-seam groove
    (zero sawtooth discontinuity -> zero thin protruding fins or mesh foldovers).
    """
    tau_u = 2.0 * math.pi * u
    # Asymmetric rounded sedimentary ledges (steeper weathered face, gentler bench)
    ledge = 0.58 * np.sin(tau_u) + 0.24 * np.sin(2.0 * tau_u - 0.55) + 0.08 * np.sin(3.0 * tau_u - 1.0)
    # Smooth bedding-plane erosion groove right at integer strata seams
    w = max(0.14, 0.34 - 0.04 * min(sharpness, 4.5))
    groove = np.exp(-((np.sin(math.pi * u) / w) ** 2)) * 0.48
    return ledge - groove


def sculpt_highpoly_rock(spec: RockSpec, subdivisions: int = HIGHPOLY_SUBDIVISIONS) -> tuple[bmesh.types.BMesh, dict]:
    """Generate a watertight high-poly sculpted coastal rock BMesh (>= 60,000 tris).

    Returns (bm, metadata_dict) where bm is in Blender Z-up coordinates with min_z == 0.0.
    """
    bm = bmesh.new()
    bmesh.ops.create_icosphere(bm, subdivisions=subdivisions, radius=1.0)
    bm.verts.ensure_lookup_table()
    bm.faces.ensure_lookup_table()

    n_verts = len(bm.verts)
    n_tris = len(bm.faces)

    # Unit sphere directions (outward radial normals)
    dirs = np.array([[v.co.x, v.co.y, v.co.z] for v in bm.verts], dtype=np.float64)
    dirs /= np.linalg.norm(dirs, axis=1, keepdims=True) + 1e-12

    sx, sy, sz = spec.size_xyz
    rx, ry, rz = sx * 0.5, sy * 0.5, sz * 0.5

    # ------------------------------------------------------------------
    # SCALE 1: MACRO (0.40 - 1.50 m)
    # Broad seated base, asymmetric massing, softened cleavage planes, continuous strata
    # ------------------------------------------------------------------
    rng = np.random.default_rng(np.random.PCG64(spec.seed))

    # Grounded boulder profile: broad heavy lower third, gently tapering crown (never a stem!)
    z_raw = dirs[:, 2]
    # Widen horizontal footprint near lower third (z_raw around -0.45) and taper crown softly
    flare = 1.0 + 0.22 * np.exp(-((z_raw + 0.42) / 0.52) ** 2) - 0.16 * _smoothstep(0.25, 0.95, z_raw)
    base_pts = np.column_stack([
        dirs[:, 0] * rx * flare,
        dirs[:, 1] * ry * flare,
        dirs[:, 2] * rz,
    ])

    # Optional fused secondary boulder lobe (e.g. mossy_cobble_cluster) via smooth radial union
    if spec.secondary_lobe is not None:
        ox, oy, oz, lscale = spec.secondary_lobe
        lobe_center = np.array([ox * sx, oy * sy, oz * sz], dtype=np.float64)
        lobe_dir = lobe_center / (np.linalg.norm(lobe_center) + 1e-12)
        align = np.clip(dirs @ lobe_dir, 0.0, 1.0)
        lobe_bump = (align ** 2.4) * (lscale * 0.52)
        saddle = np.exp(-((dirs @ lobe_dir - 0.34) / 0.18) ** 2) * 0.14
        base_pts *= (1.0 + lobe_bump - saddle)[:, None]

    # Asymmetric directional cant / lean for skerry_crag and split_talus
    lean_x = rng.uniform(-0.14, 0.14)
    lean_y = rng.uniform(-0.12, 0.12)
    base_pts[:, 0] += np.maximum(base_pts[:, 2], 0.0) * lean_x
    base_pts[:, 1] += np.maximum(base_pts[:, 2], 0.0) * lean_y

    # Macro 3D fBm warping (0.7 - 1.5 m)
    macro_n = fbm_3d(base_pts, spec.macro_wavelength, octaves=3, seed=spec.seed + 17)
    macro_n2 = fbm_3d(base_pts + 7.3, spec.macro_wavelength * 0.58, octaves=2, seed=spec.seed + 53)
    radial_scale = 1.0 + spec.macro_amp * macro_n + (spec.macro_amp * 0.45) * macro_n2
    pts = base_pts * radial_scale[:, None]

    # Softened geological cleavage shear planes (rounded via smooth-min -> NEVER crystal facets!)
    plane_normals = []
    for k in range(spec.cleavage_count):
        az = (2.0 * math.pi * k / spec.cleavage_count) + rng.uniform(-0.35, 0.35)
        el = rng.uniform(0.05, 0.92)
        pn = np.array([math.cos(az) * math.cos(el), math.sin(az) * math.cos(el), math.sin(el)], dtype=np.float64)
        pn /= np.linalg.norm(pn)
        plane_normals.append(pn)

    eff_r = np.linalg.norm(pts, axis=1) + 1e-8
    unit_p = pts / eff_r[:, None]
    cleave_limit = np.full(n_verts, 1e6, dtype=np.float64)
    plane_wavy = fbm_3d(pts, max(0.32, spec.macro_wavelength * 0.35), octaves=2, seed=spec.seed + 131)

    for pn in plane_normals:
        ell_r = math.sqrt((pn[0] * rx) ** 2 + (pn[1] * ry) ** 2 + (pn[2] * rz) ** 2)
        d_plane = ell_r * spec.cleavage_radius * rng.uniform(0.92, 1.08)
        proj = unit_p @ pn
        pos_proj = np.maximum(proj, 0.05)
        r_max_here = (d_plane + plane_wavy * (0.065 * ell_r)) / pos_proj
        mask = _smoothstep(0.12, 0.42, proj)
        r_candidate = eff_r * (1.0 - mask) + np.minimum(eff_r, r_max_here) * mask
        cleave_limit = _smin(cleave_limit, r_candidate, spec.cleavage_smooth * ell_r)

    z_norm = (pts[:, 2] - pts[:, 2].min()) / max(pts[:, 2].max() - pts[:, 2].min(), 1e-6)
    wave_soften = 1.0 - 0.50 * _smoothstep(spec.wave_round_height, 0.0, z_norm)
    target_r = eff_r + (np.minimum(eff_r, cleave_limit) - eff_r) * (spec.cleavage_strength * wave_soften)
    pts = unit_p * target_r[:, None]

    # Inclined tectonic bedding strata ledges (100% smooth periodic -> zero thin fins!)
    sa = np.array(spec.strata_axis, dtype=np.float64)
    sa /= np.linalg.norm(sa)
    strata_warp = fbm_3d(pts, spec.macro_wavelength * 0.85, octaves=2, seed=spec.seed + 251) * (spec.strata_wavelength * 0.38)
    strata_coord = (pts @ sa + strata_warp) / spec.strata_wavelength
    strata_val = _strata_terrace(strata_coord, spec.strata_step_sharpness)
    # Apply strata smoothly across flanks, tapering off cleanly near the grounded base
    flank_weight = (1.0 - 0.50 * np.abs(unit_p @ sa)) * _smoothstep(0.06, 0.25, z_norm)
    pts += unit_p * (strata_val * spec.strata_strength * 0.72 * flank_weight)[:, None]

    # ------------------------------------------------------------------
    # SCALE 2: MESO (0.08 - 0.35 m)
    # Anisotropic joint-aligned Voronoi fracture crevices + craggy ridged shelves
    # ------------------------------------------------------------------
    macro_dir = pts / (np.linalg.norm(pts, axis=1, keepdims=True) + 1e-8)

    # Build orthonormal rock-bedding frame (sa, t1, t2) so fractures elongate naturally along rock joints
    ref = np.array([1.0, 0.0, 0.0]) if abs(sa[0]) < 0.8 else np.array([0.0, 1.0, 0.0])
    t1 = np.cross(sa, ref)
    t1 /= np.linalg.norm(t1)
    t2 = np.cross(sa, t1)
    # Stretch along t1 (strike) and compress slightly across sa (bedding) -> realistic stratified stone blocks!
    pts_joint = np.column_stack([
        (pts @ t1) * 0.68,
        (pts @ t2) * 1.05,
        (pts @ sa) * 1.25,
    ])

    # Primary fracture network (elongated weathered joint fissures + stepped block faces)
    edge1, cell1 = voronoi_edge_distance(pts_joint, spec.crack1_cell, seed=spec.seed + 401, warp_amp=0.32)
    crack1 = np.exp(-((edge1 / spec.crack1_width) ** 1.55))
    # Strongly modulate crack presence so rock has broad solid faces broken by real joint cracks
    crack_mod = _smoothstep(-0.20, 0.45, fbm_3d(pts, spec.macro_wavelength * 0.60, octaves=2, seed=spec.seed + 457))
    crack1 *= (0.20 + 0.80 * crack_mod)

    # Subtle per-block stepped fracture relief (flat-ish broken slabs between fissures)
    block_step = (cell1 - 0.5) * (spec.crack1_depth * 0.48) * _smoothstep(0.0, spec.crack1_width * 2.2, edge1)

    # Secondary finer angular fracture network (spalled fissures)
    edge2, _ = voronoi_edge_distance(pts_joint + 1.37, spec.crack2_cell, seed=spec.seed + 601, warp_amp=0.26)
    crack2 = np.exp(-((edge2 / spec.crack2_width) ** 1.55))
    crack2_mod = _smoothstep(-0.15, 0.50, fbm_3d(pts + 4.1, spec.macro_wavelength * 0.45, octaves=2, seed=spec.seed + 643))
    crack2 *= (0.15 + 0.85 * crack2_mod)

    # Ridged multifractal craggy ledges & angular granite shelves (0.12 - 0.35 m)
    ridge = ridged_fbm_3d(pts, spec.ridge_wavelength, octaves=3, seed=spec.seed + 709)
    ridge_disp = (ridge - 0.45) * (spec.ridge_amp * 1.25)

    # Wave erosion smooths cracks slightly on the lowest wave-washed skirt
    z_norm2 = (pts[:, 2] - pts[:, 2].min()) / max(pts[:, 2].max() - pts[:, 2].min(), 1e-6)
    meso_atten = (0.45 + 0.55 * _smoothstep(0.06, spec.wave_round_height + 0.15, z_norm2)) * _smoothstep(0.02, 0.12, z_norm2)

    meso_disp = (
        -crack1 * (spec.crack1_depth * 0.82) * meso_atten
        - crack2 * (spec.crack2_depth * 0.80) * meso_atten
        + block_step * meso_atten
        + ridge_disp * (0.40 + 0.60 * _smoothstep(0.02, 0.14, z_norm2))
    )
    pts += macro_dir * meso_disp[:, None]

    # ------------------------------------------------------------------
    # SCALE 3: MICRO (0.01 - 0.06 m)
    # Granular crystalline roughness, spalled flakes & sea-spray tafoni pitting
    # ------------------------------------------------------------------
    micro_coarse = fbm_3d(pts, 0.056, octaves=2, seed=spec.seed + 907)
    micro_fine = grad_noise_3d(pts / 0.024 + 5.7, seed=spec.seed + 1013)
    micro_grain = grad_noise_3d(pts / 0.013 + 13.1, seed=spec.seed + 1109)

    # Asymmetric sea-spray / salt pitting (concave pockmarks concentrated in intertidal/spray band)
    pit_raw = np.maximum(0.0, grad_noise_3d(pts / 0.045 + 2.9, seed=spec.seed + 1223) - 0.22)
    pit_band = 0.30 + 0.70 * _smoothstep(0.75, 0.18, z_norm2)
    pits = -(pit_raw ** 2.2) * (spec.pit_amp * 0.85) * pit_band

    spall = -np.maximum(0.0, micro_fine * 0.5 + 0.5) * crack1 * (spec.micro_amp * 0.75)

    micro_disp = (
        (0.55 * micro_coarse + 0.30 * micro_fine + 0.15 * micro_grain) * spec.micro_amp
        + pits
        + spall
    )
    pts += macro_dir * micro_disp[:, None]

    # ------------------------------------------------------------------
    # Grounding & Broad Seated Base Flattening (min_z = 0.0 in Blender Z-up)
    # ------------------------------------------------------------------
    z_min = float(pts[:, 2].min())
    z_max = float(pts[:, 2].max())
    h_span = max(z_max - z_min, 1e-4)
    z_rel = (pts[:, 2] - z_min) / h_span

    # Gently seat bottom 22% into a wide grounded coastal footprint (rounded bevel, never a pinched stem)
    flat_h = max(0.18, spec.base_flatten_z)
    below = z_rel < flat_h
    if np.any(below):
        t = z_rel[below] / flat_h  # 0 at bottom, 1 at flat_h
        z_new = flat_h * (0.18 * t + 0.82 * (t ** 1.85))
        pts[below, 2] = z_min + z_new * h_span

    # Re-center X, Y around bounding-box midpoint and seat exact min_z = 0.0
    cx = 0.5 * (float(pts[:, 0].min()) + float(pts[:, 0].max()))
    cy = 0.5 * (float(pts[:, 1].min()) + float(pts[:, 1].max()))
    pts[:, 0] -= cx
    pts[:, 1] -= cy
    pts[:, 2] -= float(pts[:, 2].min())

    # Write displaced coordinates back to BMesh
    for idx, v in enumerate(bm.verts):
        v.co = Vector((float(pts[idx, 0]), float(pts[idx, 1]), float(pts[idx, 2])))

    # Smooth shading & verify outward watertight manifold
    for f in bm.faces:
        f.smooth = True
    bm.normal_update()
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)

    # Verify strict watertightness and outward positive volume
    boundary = sum(1 for e in bm.edges if e.is_boundary)
    non_manifold = sum(1 for e in bm.edges if len(e.link_faces) != 2)
    if boundary != 0 or non_manifold != 0:
        raise ValueError(f"{spec.name} high-poly not watertight: boundary={boundary}, non_manifold={non_manifold}")

    vol = bm.calc_volume(signed=True)
    if vol < 0:
        bmesh.ops.reverse_faces(bm, faces=bm.faces)
        bm.normal_update()
        vol = bm.calc_volume(signed=True)
    if vol <= 1e-6:
        raise ValueError(f"{spec.name} high-poly volume invalid: {vol}")

    dims_bl = (
        float(pts[:, 0].max() - pts[:, 0].min()),
        float(pts[:, 1].max() - pts[:, 1].min()),
        float(pts[:, 2].max() - pts[:, 2].min()),
    )

    meta = {
        "name": spec.name,
        "seed": spec.seed,
        "highpoly_tris": n_tris,
        "highpoly_verts": n_verts,
        "highpoly_volume_m3": round(vol, 4),
        "highpoly_dims_bl_xyz": [round(d, 4) for d in dims_bl],
        # glTF Y-up: width=X, height=Y(Bl Z), depth=Z(Bl Y)
        "highpoly_dims_gltf_xyz": [round(dims_bl[0], 4), round(dims_bl[2], 4), round(dims_bl[1], 4)],
        "min_z_bl": round(float(pts[:, 2].min()), 6),
        "scales_m": {
            "macro": [round(spec.strata_wavelength, 3), round(spec.macro_wavelength, 3)],
            "meso": [round(spec.crack2_cell, 3), round(spec.crack1_cell, 3)],
            "micro": [0.013, 0.058],
        },
    }
    return bm, meta
