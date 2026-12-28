"""Shared deterministic bmesh geometry, surface materials, UV/wear mapping, validation, and GLB export
for Batch 2 Quay Props (`tools/props/quay/`).
"""

from __future__ import annotations

import json
import math
import os
from pathlib import Path
from typing import Callable, Sequence

import bpy
import bmesh
from mathutils import Euler, Matrix, Vector

REPO_ROOT = Path(__file__).resolve().parents[3]
SURFACES_DIR = REPO_ROOT / "assets" / "surfaces"

# Triangle limits per prop across all materials in each LOD (TASK-props.md).
LOD_TRI_LIMITS = {0: 6000, 1: 1500, 2: 300}
MAX_COLLISION_HULLS = 12

# Material baseColorFactor tints matching tools/cooker/src/detail.mjs plus authentic quay variants.
# Every material uses ONLY shared surface:<name>[/<variant>] names from assets/surfaces/*.surface.json.
MATERIAL_TINTS: dict[str, tuple[float, float, float]] = {
    "surface:spar": (1.0, 1.0, 1.0),
    "surface:spar/dark": (0.40, 0.28, 0.18),       # Aged oak, oar leathers, dark trim
    "surface:spar/cork": (1.0, 0.88, 0.66),        # Pale cork / cedar fishing-net floats
    "surface:deck": (1.0, 1.0, 1.0),
    "surface:tarred": (1.0, 1.0, 1.0),
    "surface:iron": (1.0, 1.0, 1.0),
    "surface:copper": (1.0, 1.0, 1.0),
    "surface:rope": (1.0, 1.0, 1.0),
    "surface:rope/tarred": (0.16, 0.12, 0.09),     # Tarred hemp cordage
    "surface:rope/net": (0.46, 0.35, 0.24),        # Barked coastal fishing net twine
    "surface:canvas": (1.0, 1.0, 1.0),
    "surface:canvas/burlap": (0.76, 0.65, 0.48),   # Unbleached coarse provisions sackcloth
    "surface:painted/red": (0.40, 0.085, 0.06),
    "surface:painted/ochre": (0.60, 0.39, 0.15),
}

_SURFACE_CACHE: dict[str, dict] = {}


def read_surface(material_name: str) -> dict:
    """Load surface metadata (size, grain, boards, look) from assets/surfaces/<base>.surface.json."""
    assert material_name.startswith("surface:"), f"Material must start with 'surface:': {material_name}"
    base = material_name.split(":", 1)[1].split("/", 1)[0]
    if base not in _SURFACE_CACHE:
        path = SURFACES_DIR / f"{base}.surface.json"
        if not path.exists():
            raise FileNotFoundError(f"Unknown shared surface '{base}' ({path})")
        _SURFACE_CACHE[base] = json.loads(path.read_text(encoding="utf-8"))
    return _SURFACE_CACHE[base]


def material_slug(material_name: str) -> str:
    """Convert 'surface:rope/net' -> 'rope_net' (matching tools/cooker/src/detail.mjs)."""
    return material_name.replace("surface:", "").replace("/", "_")


class SeededRng:
    """Deterministic FNV-1a + LCG PRNG for reproducible per-piece variation."""

    def __init__(self, seed_name: str):
        h = 2166136261
        for ch in seed_name.encode("utf-8"):
            h = ((h ^ ch) * 16777619) & 0xFFFFFFFF
        self._state = h

    def random(self) -> float:
        self._state = (self._state * 1664525 + 1013904223) & 0xFFFFFFFF
        s = ((self._state ^ (self._state >> 15)) * 2246822519) & 0xFFFFFFFF
        return ((s ^ (s >> 13)) & 0xFFFFFFFF) / 4294967296.0

    def between(self, a: float, b: float) -> float:
        return a + (b - a) * self.random()

    def pick(self, seq: Sequence):
        return seq[int(self.random() * len(seq)) % len(seq)]


class PartAccumulator:
    """Collects watertight bmesh geometry per shared surface material for one LOD level."""

    def __init__(self, prop_name: str, lod: int):
        self.prop_name = prop_name
        self.lod = lod
        self.meshes: dict[str, bmesh.types.BMesh] = {}

    def get_bm(self, material: str) -> bmesh.types.BMesh:
        read_surface(material)
        if material not in self.meshes:
            bm = bmesh.new()
            bm.loops.layers.uv.new("UVMap")
            bm.loops.layers.uv.new("UVLook")
            self.meshes[material] = bm
        return self.meshes[material]

    def add_bmesh(
        self,
        material: str,
        src: bmesh.types.BMesh,
        piece_tag: str,
        grain_axis: str = "Z",
        wear_flat: float = 0.50,
        wear_edge: float = 0.80,
        wear_crevice: float = 0.36,
        preserve_uv0: bool = False,
        uv_scale: float = 1.0,
        board_idx: int | None = None,
    ) -> None:
        """Merge a watertight bmesh into this LOD's material bucket with real-meter UVs and UVLook."""
        src.normal_update()
        bmesh.ops.recalc_face_normals(src, faces=src.faces)
        check_watertight_and_outward(src, f"{self.prop_name}_LOD{self.lod}:{piece_tag}")

        dst = self.get_bm(material)
        uv0_src = src.loops.layers.uv.get("UVMap")
        uv1_src = src.loops.layers.uv.get("UVLook")

        surf = read_surface(material)
        size = float(surf["size"])
        grain = surf.get("grain", "v")
        boards = surf.get("boards")
        rng = SeededRng(f"{self.prop_name}:{piece_tag}")
        pid = 0.05 + 0.90 * rng.random()
        u_shift = rng.random()
        v_shift = rng.random()

        if boards:
            strip = boards[board_idx % len(boards)] if board_idx is not None else rng.pick(boards)
        else:
            strip = [0.0, 1.0]

        uv0_dst = dst.loops.layers.uv["UVMap"]
        uv1_dst = dst.loops.layers.uv["UVLook"]

        # Classify narrow bevel faces vs broad faces per vertex for smooth edge wear in surface.wesl.
        areas = [f.calc_area() for f in src.faces]
        median_area = sorted(areas)[len(areas) // 2] if areas else 1.0
        face_look: dict[int, float] = {}
        for idx_f, (f, area) in enumerate(zip(src.faces, areas)):
            if area < median_area * 0.35:
                face_look[idx_f] = wear_edge
            elif f.normal.z < -0.65:
                face_look[idx_f] = wear_crevice
            else:
                face_look[idx_f] = wear_flat
        src.faces.index_update()
        vert_look_y: dict[int, float] = {}
        if uv1_src is None:
            for v in src.verts:
                vals = [face_look[lf.index] for lf in v.link_faces]
                if not vals:
                    vert_look_y[v.index] = wear_flat
                elif any(val > wear_flat + 1e-4 for val in vals):
                    vert_look_y[v.index] = wear_edge
                elif all(val < wear_flat - 1e-4 for val in vals):
                    vert_look_y[v.index] = wear_crevice
                else:
                    vert_look_y[v.index] = wear_flat

        vmap: dict[int, bmesh.types.BMVert] = {}
        for v in src.verts:
            vmap[v.index] = dst.verts.new(v.co)
        dst.verts.ensure_lookup_table()

        for f in src.faces:
            try:
                nf = dst.faces.new([vmap[v.index] for v in f.verts])
            except ValueError:
                continue
            nf.smooth = f.smooth
            n = f.normal

            for l_src, l_dst in zip(f.loops, nf.loops):
                if preserve_uv0 and uv0_src is not None:
                    u_raw, v_raw = l_src[uv0_src].uv
                    u_m = u_raw * uv_scale
                    v_m = v_raw * uv_scale
                    u_tex = (u_m / size) + u_shift
                    v_tex = (v_m / size) + v_shift
                    if boards:
                        span = strip[1] - strip[0]
                        u_tex = strip[0] + (u_tex % 1.0) * span
                    l_dst[uv0_dst].uv = (v_tex, u_tex) if grain == "u" else (u_tex, v_tex)
                else:
                    co = l_src.vert.co
                    u_m, v_m = project_triplanar_meters(co, n, grain_axis)
                    u_m *= uv_scale
                    v_m *= uv_scale
                    if boards:
                        span = strip[1] - strip[0]
                        across = ((u_m / size) + u_shift) % 1.0
                        u_tex = strip[0] + across * span
                    else:
                        u_tex = (u_m / size) + u_shift
                    v_tex = (v_m / size) + v_shift
                    l_dst[uv0_dst].uv = (v_tex, u_tex) if grain == "u" else (u_tex, v_tex)

                if uv1_src is not None:
                    p_val, w_val = l_src[uv1_src].uv
                    l_dst[uv1_dst].uv = (p_val, 1.0 - w_val)
                else:
                    l_dst[uv1_dst].uv = (pid, 1.0 - vert_look_y[l_src.vert.index])

        src.free()


def project_triplanar_meters(co: Vector, n: Vector, grain_axis: str) -> tuple[float, float]:
    """Return (across_grain_m, along_grain_m) in real metres for box/triplanar projection."""
    ax, ay, az = abs(n.x), abs(n.y), abs(n.z)
    if grain_axis == "X":
        along = co.x
        across = co.y if az >= ay else co.z
    elif grain_axis == "Y":
        along = co.y
        across = co.x if az >= ax else co.z
    else:  # "Z"
        along = co.z
        across = co.x if ay >= ax else co.y
        if az >= ax and az >= ay:
            across, along = co.x, co.y
    return (across, along)


def check_watertight_and_outward(bm: bmesh.types.BMesh, label: str) -> None:
    """Assert closed manifold topology, finite coordinates, and positive signed volume."""
    bm.verts.ensure_lookup_table()
    bm.edges.ensure_lookup_table()
    bm.faces.ensure_lookup_table()
    for v in bm.verts:
        if not (math.isfinite(v.co.x) and math.isfinite(v.co.y) and math.isfinite(v.co.z)):
            raise ValueError(f"{label}: non-finite vertex {v.co}")
    boundary = [e for e in bm.edges if e.is_boundary]
    non_manifold = [e for e in bm.edges if len(e.link_faces) != 2]
    if boundary or non_manifold:
        raise ValueError(
            f"{label}: not watertight (boundary={len(boundary)}, non_manifold={len(non_manifold)})"
        )
    vol = bm.calc_volume(signed=True)
    if vol < 0:
        bmesh.ops.reverse_faces(bm, faces=bm.faces)
        bm.normal_update()
        vol = bm.calc_volume(signed=True)
    if vol <= 1e-10:
        raise ValueError(f"{label}: zero/degenerate volume ({vol})")


def bevel_sharp_edges(
    bm: bmesh.types.BMesh,
    width: float,
    segments: int = 2,
    angle_deg: float = 30.0,
) -> None:
    """Bevel every sharp edge whose dihedral angle exceeds angle_deg, safely clamped."""
    if width <= 0.0 or segments <= 0:
        return
    bm.edges.ensure_lookup_table()
    bm.faces.ensure_lookup_table()
    bm.normal_update()
    limit = math.radians(angle_deg)
    edges = [
        e for e in bm.edges
        if len(e.link_faces) == 2 and e.calc_face_angle(0.0) >= limit
    ]
    if not edges:
        return
    bmesh.ops.bevel(
        bm,
        geom=edges,
        offset=width,
        offset_type="OFFSET",
        segments=segments,
        profile=0.5,
        affect="EDGES",
        clamp_overlap=True,
        loop_slide=True,
    )
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-6)
    bm.normal_update()


def set_smooth(bm: bmesh.types.BMesh, smooth: bool = True) -> None:
    for f in bm.faces:
        f.smooth = smooth


def make_beveled_box(
    size: tuple[float, float, float],
    center: tuple[float, float, float] = (0.0, 0.0, 0.0),
    bevel: float = 0.004,
    bevel_segs: int = 2,
    rot_euler: tuple[float, float, float] = (0.0, 0.0, 0.0),
    transform: Matrix | None = None,
) -> bmesh.types.BMesh:
    """Watertight beveled rectangular prism centered at `center` in Blender Z-up meters."""
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    sx, sy, sz = size
    for v in bm.verts:
        v.co.x *= sx
        v.co.y *= sy
        v.co.z *= sz
    if bevel > 0.0 and bevel_segs > 0:
        b = min(bevel, min(sx, sy, sz) * 0.35)
        bevel_sharp_edges(bm, b, segments=bevel_segs, angle_deg=35.0)
    if any(abs(a) > 1e-9 for a in rot_euler):
        mat = Euler(rot_euler, "XYZ").to_matrix().to_4x4()
        bmesh.ops.transform(bm, matrix=mat, verts=bm.verts)
    bmesh.ops.translate(bm, vec=Vector(center), verts=bm.verts)
    if transform is not None:
        bmesh.ops.transform(bm, matrix=transform, verts=bm.verts)
    set_smooth(bm, True)
    return bm


def make_extruded_poly(
    pts_2d: Sequence[tuple[float, float]],
    z0: float,
    z1: float,
    bevel: float = 0.004,
    bevel_segs: int = 2,
    transform: Matrix | None = None,
) -> bmesh.types.BMesh:
    """Extrude a 2D CCW polygon from z0 to z1 with optional edge bevels; guaranteed watertight."""
    bm = bmesh.new()
    bottom_verts = [bm.verts.new((x, y, z0)) for x, y in pts_2d]
    top_verts = [bm.verts.new((x, y, z1)) for x, y in pts_2d]
    n = len(pts_2d)
    bm.faces.new(list(reversed(bottom_verts)))
    bm.faces.new(top_verts)
    for i in range(n):
        j = (i + 1) % n
        bm.faces.new([bottom_verts[i], bottom_verts[j], top_verts[j], top_verts[i]])
    bm.normal_update()
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    if bevel > 0.0 and bevel_segs > 0:
        bevel_sharp_edges(bm, bevel, segments=bevel_segs, angle_deg=30.0)
    if transform is not None:
        bmesh.ops.transform(bm, matrix=transform, verts=bm.verts)
    set_smooth(bm, True)
    return bm


def make_lofted_solid(
    rings_3d: Sequence[Sequence[tuple[float, float, float]]],
    bevel: float = 0.0,
    bevel_segs: int = 0,
    transform: Matrix | None = None,
    cap_poles: bool = True,
) -> bmesh.types.BMesh:
    """Watertight lofted solid from ordered 3D cross-section rings of equal vertex count."""
    assert len(rings_3d) >= 2, "Loft requires >= 2 rings"
    m = len(rings_3d[0])
    assert m >= 3, "Each ring needs >= 3 vertices"
    bm = bmesh.new()
    bm_rings: list[list[bmesh.types.BMVert]] = []
    for ring in rings_3d:
        assert len(ring) == m
        bm_rings.append([bm.verts.new(p) for p in ring])

    for i in range(len(bm_rings) - 1):
        r0, r1 = bm_rings[i], bm_rings[i + 1]
        for k in range(m):
            kn = (k + 1) % m
            f = bm.faces.new([r0[k], r0[kn], r1[kn], r1[k]])
            f.smooth = True

    if cap_poles:
        for r_end, flip in ((bm_rings[0], True), (bm_rings[-1], False)):
            c = sum((v.co for v in r_end), Vector((0.0, 0.0, 0.0))) / len(r_end)
            pole = bm.verts.new(c)
            for k in range(m):
                kn = (k + 1) % m
                tri = [pole, r_end[kn], r_end[k]] if flip else [pole, r_end[k], r_end[kn]]
                f = bm.faces.new(tri)
                f.smooth = True
    else:
        bm.faces.new(list(reversed(bm_rings[0])))
        bm.faces.new(bm_rings[-1])

    bm.normal_update()
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    if bevel > 0.0 and bevel_segs > 0:
        bevel_sharp_edges(bm, bevel, segments=bevel_segs, angle_deg=35.0)
    if transform is not None:
        bmesh.ops.transform(bm, matrix=transform, verts=bm.verts)
    set_smooth(bm, True)
    return bm


def make_lathe(
    profile_zr: Sequence[tuple[float, float]],
    segments: int = 24,
    center: tuple[float, float, float] = (0.0, 0.0, 0.0),
    axis: str = "Z",
    cap_bottom: bool = True,
    cap_top: bool = True,
    write_uv: bool = True,
    transform: Matrix | None = None,
) -> bmesh.types.BMesh:
    """Watertight solid of revolution from (z_along, radius) points. Radii must be > 0."""
    bm = bmesh.new()
    uv_layer = bm.loops.layers.uv.new("UVMap") if write_uv else None
    rings: list[list[bmesh.types.BMVert]] = []
    arc_s = [0.0]
    for i in range(1, len(profile_zr)):
        dz = profile_zr[i][0] - profile_zr[i - 1][0]
        dr = profile_zr[i][1] - profile_zr[i - 1][1]
        arc_s.append(arc_s[-1] + math.hypot(dz, dr))

    max_r = max(r for _, r in profile_zr)
    circ = 2.0 * math.pi * max_r

    for z, r in profile_zr:
        ring = []
        for k in range(segments):
            ang = 2.0 * math.pi * k / segments
            ring.append(bm.verts.new((math.cos(ang) * r, math.sin(ang) * r, z)))
        rings.append(ring)

    for i in range(len(rings) - 1):
        r0, r1 = rings[i], rings[i + 1]
        s0, s1 = arc_s[i], arc_s[i + 1]
        for k in range(segments):
            kn = (k + 1) % segments
            f = bm.faces.new([r0[k], r0[kn], r1[kn], r1[k]])
            f.smooth = True
            if uv_layer is not None:
                u0 = (k / segments) * circ
                u1 = ((k + 1) / segments) * circ
                f.loops[0][uv_layer].uv = (u0, s0)
                f.loops[1][uv_layer].uv = (u1, s0)
                f.loops[2][uv_layer].uv = (u1, s1)
                f.loops[3][uv_layer].uv = (u0, s1)

    if cap_bottom:
        z0, rad0 = profile_zr[0]
        pole = bm.verts.new((0.0, 0.0, z0))
        r0 = rings[0]
        for k in range(segments):
            kn = (k + 1) % segments
            f = bm.faces.new([pole, r0[kn], r0[k]])
            f.smooth = False
            if uv_layer is not None:
                a0 = 2.0 * math.pi * k / segments
                a1 = 2.0 * math.pi * kn / segments
                f.loops[0][uv_layer].uv = (0.0, 0.0)
                f.loops[1][uv_layer].uv = (math.cos(a1) * rad0, math.sin(a1) * rad0)
                f.loops[2][uv_layer].uv = (math.cos(a0) * rad0, math.sin(a0) * rad0)

    if cap_top:
        z1, rad1 = profile_zr[-1]
        pole = bm.verts.new((0.0, 0.0, z1))
        r1 = rings[-1]
        for k in range(segments):
            kn = (k + 1) % segments
            f = bm.faces.new([pole, r1[k], r1[kn]])
            f.smooth = False
            if uv_layer is not None:
                a0 = 2.0 * math.pi * k / segments
                a1 = 2.0 * math.pi * kn / segments
                f.loops[0][uv_layer].uv = (0.0, 0.0)
                f.loops[1][uv_layer].uv = (math.cos(a0) * rad1, math.sin(a0) * rad1)
                f.loops[2][uv_layer].uv = (math.cos(a1) * rad1, math.sin(a1) * rad1)

    if axis == "X":
        bmesh.ops.transform(bm, matrix=Matrix.Rotation(math.pi / 2.0, 4, "Y"), verts=bm.verts)
    elif axis == "Y":
        bmesh.ops.transform(bm, matrix=Matrix.Rotation(-math.pi / 2.0, 4, "X"), verts=bm.verts)

    bmesh.ops.translate(bm, vec=Vector(center), verts=bm.verts)
    if transform is not None:
        bmesh.ops.transform(bm, matrix=transform, verts=bm.verts)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return bm


def make_hollow_ring(
    profile_zr: Sequence[tuple[float, float]],
    segments: int = 24,
    center: tuple[float, float, float] = (0.0, 0.0, 0.0),
    axis: str = "Z",
    transform: Matrix | None = None,
) -> bmesh.types.BMesh:
    """Watertight closed annular solid (e.g., iron cap band, cart tire, wheel felloe) from closed 2D (z, r) loop."""
    bm = bmesh.new()
    uv_layer = bm.loops.layers.uv.new("UVMap")
    m = len(profile_zr)
    arc_s = [0.0]
    for i in range(1, m + 1):
        p0 = profile_zr[i - 1]
        p1 = profile_zr[i % m]
        arc_s.append(arc_s[-1] + math.hypot(p1[0] - p0[0], p1[1] - p0[1]))
    max_r = max(r for _, r in profile_zr)
    circ = 2.0 * math.pi * max_r

    rings: list[list[bmesh.types.BMVert]] = []
    for z, r in profile_zr:
        ring = []
        for k in range(segments):
            ang = 2.0 * math.pi * k / segments
            ring.append(bm.verts.new((math.cos(ang) * r, math.sin(ang) * r, z)))
        rings.append(ring)

    for i in range(m):
        r0 = rings[i]
        r1 = rings[(i + 1) % m]
        s0, s1 = arc_s[i], arc_s[i + 1]
        for k in range(segments):
            kn = (k + 1) % segments
            f = bm.faces.new([r0[k], r0[kn], r1[kn], r1[k]])
            f.smooth = True
            u0 = (k / segments) * circ
            u1 = ((k + 1) / segments) * circ
            f.loops[0][uv_layer].uv = (u0, s0)
            f.loops[1][uv_layer].uv = (u1, s0)
            f.loops[2][uv_layer].uv = (u1, s1)
            f.loops[3][uv_layer].uv = (u0, s1)

    if axis == "X":
        bmesh.ops.transform(bm, matrix=Matrix.Rotation(math.pi / 2.0, 4, "Y"), verts=bm.verts)
    elif axis == "Y":
        bmesh.ops.transform(bm, matrix=Matrix.Rotation(-math.pi / 2.0, 4, "X"), verts=bm.verts)

    bmesh.ops.translate(bm, vec=Vector(center), verts=bm.verts)
    if transform is not None:
        bmesh.ops.transform(bm, matrix=transform, verts=bm.verts)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return bm


def make_tube(
    points: Sequence[Sequence[float]],
    radius: float | Callable[[float], float],
    radial_segs: int = 8,
    closed: bool = False,
    twist_lobes: int = 0,
    twist_amp: float = 0.14,
    twist_pitch: float = 0.08,
    cap_style: str = "round",
    transform: Matrix | None = None,
) -> bmesh.types.BMesh:
    """Watertight parallel-transport (Bishop frame) swept tube with optional helical rope-strand ridges."""
    pts = [Vector(p) for p in points]
    n = len(pts)
    assert n >= 2, "Tube requires at least 2 points"

    tangents: list[Vector] = []
    for i in range(n):
        if closed:
            t = pts[(i + 1) % n] - pts[(i - 1) % n]
        elif i == 0:
            t = pts[1] - pts[0]
        elif i == n - 1:
            t = pts[-1] - pts[-2]
        else:
            t = pts[i + 1] - pts[i - 1]
        if t.length < 1e-9:
            t = Vector((0.0, 0.0, 1.0))
        tangents.append(t.normalized())

    t0 = tangents[0]
    ref = Vector((0.0, 0.0, 1.0)) if abs(t0.z) < 0.9 else Vector((1.0, 0.0, 0.0))
    u = ref.cross(t0).normalized()
    frames: list[tuple[Vector, Vector, Vector]] = [(t0, u, t0.cross(u).normalized())]
    for i in range(1, n):
        ti = tangents[i]
        prev_t, prev_u, _ = frames[-1]
        rot = prev_t.rotation_difference(ti)
        ui = rot @ prev_u
        ui = (ui - ti * ui.dot(ti)).normalized()
        vi = ti.cross(ui).normalized()
        frames.append((ti, ui, vi))

    twist_corr = [0.0] * n
    if closed:
        t_last, u_last, _ = frames[-1]
        rot_close = t_last.rotation_difference(tangents[0])
        u_back = rot_close @ u_last
        u_back = (u_back - tangents[0] * u_back.dot(tangents[0])).normalized()
        ang_err = math.atan2(u_back.dot(frames[0][2]), u_back.dot(frames[0][1]))
        for i in range(n):
            twist_corr[i] = -ang_err * (i / n)

    arc_s = [0.0]
    for i in range(1, n):
        arc_s.append(arc_s[-1] + (pts[i] - pts[i - 1]).length)
    total_len = max(arc_s[-1], 1e-6)

    bm = bmesh.new()
    uv_layer = bm.loops.layers.uv.new("UVMap")

    rings: list[list[bmesh.types.BMVert]] = []
    for i in range(n):
        ti, ui, vi = frames[i]
        c_ang = twist_corr[i]
        if abs(c_ang) > 1e-9:
            cc, ss = math.cos(c_ang), math.sin(c_ang)
            ui, vi = ui * cc + vi * ss, -ui * ss + vi * cc
        r_base = radius(arc_s[i] / total_len) if callable(radius) else float(radius)
        s = arc_s[i]
        ring = []
        for k in range(radial_segs):
            ang = 2.0 * math.pi * k / radial_segs
            r = r_base
            if twist_lobes > 0:
                phase = twist_lobes * ang - (2.0 * math.pi * s / max(twist_pitch, 1e-4))
                r = r_base * (1.0 + twist_amp * math.cos(phase))
            pos = pts[i] + (ui * math.cos(ang) + vi * math.sin(ang)) * r
            ring.append(bm.verts.new(pos))
        rings.append(ring)

    r_ref = radius(0.5) if callable(radius) else float(radius)
    circ = 2.0 * math.pi * r_ref
    seg_count = n if closed else n - 1
    for i in range(seg_count):
        r0 = rings[i]
        r1 = rings[(i + 1) % n]
        s0 = arc_s[i]
        s1 = arc_s[i + 1] if i + 1 < n else arc_s[-1] + (pts[0] - pts[-1]).length
        for k in range(radial_segs):
            kn = (k + 1) % radial_segs
            f = bm.faces.new([r0[k], r0[kn], r1[kn], r1[k]])
            f.smooth = True
            u0 = (k / radial_segs) * circ
            u1 = ((k + 1) / radial_segs) * circ
            f.loops[0][uv_layer].uv = (u0, s0)
            f.loops[1][uv_layer].uv = (u1, s0)
            f.loops[2][uv_layer].uv = (u1, s1)
            f.loops[3][uv_layer].uv = (u0, s1)

    if not closed:
        for end_idx, sign in ((0, -1.0), (n - 1, 1.0)):
            ti, ui, vi = frames[end_idx]
            r_end = radius(0.0 if end_idx == 0 else 1.0) if callable(radius) else float(radius)
            base_ring = rings[end_idx]
            if cap_style == "round":
                mid_ring = []
                for k in range(radial_segs):
                    ang = 2.0 * math.pi * k / radial_segs
                    pos = (
                        pts[end_idx]
                        + ti * (sign * r_end * 0.45)
                        + (ui * math.cos(ang) + vi * math.sin(ang)) * (r_end * 0.65)
                    )
                    mid_ring.append(bm.verts.new(pos))
                pole = bm.verts.new(pts[end_idx] + ti * (sign * r_end * 0.72))
                for k in range(radial_segs):
                    kn = (k + 1) % radial_segs
                    if sign > 0:
                        f1 = bm.faces.new([base_ring[k], base_ring[kn], mid_ring[kn], mid_ring[k]])
                        f2 = bm.faces.new([mid_ring[k], mid_ring[kn], pole])
                    else:
                        f1 = bm.faces.new([mid_ring[k], mid_ring[kn], base_ring[kn], base_ring[k]])
                        f2 = bm.faces.new([pole, mid_ring[kn], mid_ring[k]])
                    f1.smooth = True
                    f2.smooth = True
            else:
                pole = bm.verts.new(pts[end_idx] + ti * (sign * r_end * 0.25))
                for k in range(radial_segs):
                    kn = (k + 1) % radial_segs
                    f = bm.faces.new(
                        [base_ring[k], base_ring[kn], pole] if sign > 0 else [pole, base_ring[kn], base_ring[k]]
                    )
                    f.smooth = False

    if transform is not None:
        bmesh.ops.transform(bm, matrix=transform, verts=bm.verts)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return bm


def blender_to_gltf(p: Sequence[float]) -> list[float]:
    """Convert Blender Z-up (x, y, z) -> glTF/Bevy Y-up (x, z, -y), rounded to 6 decimals."""
    return [round(float(p[0]), 6), round(float(p[2]), 6), round(float(-p[1]), 6)]


def solid_box_bl(center_bl: Sequence[float], half_bl: Sequence[float]) -> dict:
    """Create a tools/cooker readySolid box from Blender Z-up center & half-extents."""
    return {
        "box": {
            "at": blender_to_gltf(center_bl),
            "half": [round(float(half_bl[0]), 6), round(float(half_bl[2]), 6), round(float(half_bl[1]), 6)],
        }
    }


def solid_oriented_box_bl(
    center_bl: Sequence[float],
    half_bl: Sequence[float],
    transform: Matrix,
) -> dict:
    """Create a tools/cooker convex hull for an oriented box transformed by `transform` in Blender Z-up."""
    cx, cy, cz = center_bl
    hx, hy, hz = half_bl
    pts = []
    for sx in (-1.0, 1.0):
        for sy in (-1.0, 1.0):
            for sz in (-1.0, 1.0):
                p = transform @ Vector((cx + sx * hx, cy + sy * hy, cz + sz * hz))
                pts.append(blender_to_gltf(p))
    return {"hull": pts}


def solid_frustum_bl(
    z0: float,
    r0: float,
    z1: float,
    r1: float,
    sides: int = 8,
    center_xy: tuple[float, float] = (0.0, 0.0),
) -> dict:
    """Create a tools/cooker readySolid convex hull for an upright frustum/cylinder in Blender Z-up."""
    cx, cy = center_xy
    corners = []
    for z, r in ((z0, r0), (z1, r1)):
        for k in range(sides):
            ang = 2.0 * math.pi * k / sides
            corners.append(blender_to_gltf((cx + math.cos(ang) * r, cy + math.sin(ang) * r, z)))
    return {"hull": corners}


def solid_wheel_bl(
    center_bl: Sequence[float],
    radius: float,
    half_width: float,
    axis: str = "X",
    sides: int = 10,
) -> dict:
    """Create a convex hull for a wheel cylinder aligned along X or Y in Blender Z-up."""
    cx, cy, cz = center_bl
    corners = []
    for s in (-half_width, half_width):
        for k in range(sides):
            ang = 2.0 * math.pi * k / sides
            ca, sa = math.cos(ang) * radius, math.sin(ang) * radius
            if axis == "X":
                corners.append(blender_to_gltf((cx + s, cy + ca, cz + sa)))
            else:
                corners.append(blender_to_gltf((cx + ca, cy + s, cz + sa)))
    return {"hull": corners}


def solid_hull_bl(points_bl: Sequence[Sequence[float]]) -> dict:
    """Create a tools/cooker readySolid convex hull from Blender Z-up points."""
    return {"hull": [blender_to_gltf(p) for p in points_bl]}


def validate_solids(solids: Sequence[dict], prop_name: str) -> None:
    """Verify collision hull count <= 12 and every solid encloses non-flat volume (thickness >= 4 mm)."""
    if not (1 <= len(solids) <= MAX_COLLISION_HULLS):
        raise ValueError(f"{prop_name}: expected 1..{MAX_COLLISION_HULLS} collision hulls, got {len(solids)}")
    for i, s in enumerate(solids):
        if "box" in s:
            hx, hy, hz = s["box"]["half"]
            if min(hx, hy, hz) < 0.002:
                raise ValueError(f"{prop_name}: solid {i} box too thin: {s['box']['half']}")
        elif "hull" in s:
            pts = s["hull"]
            if len(pts) < 4:
                raise ValueError(f"{prop_name}: solid {i} hull needs >= 4 points")
            xs = [p[0] for p in pts]
            ys = [p[1] for p in pts]
            zs = [p[2] for p in pts]
            if min(max(xs) - min(xs), max(ys) - min(ys), max(zs) - min(zs)) < 0.004:
                raise ValueError(f"{prop_name}: solid {i} hull is flat")
        else:
            raise ValueError(f"{prop_name}: solid {i} must contain 'box' or 'hull'")


def create_export_material(name: str) -> bpy.types.Material:
    """Create a zero-texture Blender material carrying the exact shared surface name and tint."""
    if name in bpy.data.materials:
        return bpy.data.materials[name]
    mat = bpy.data.materials.new(name=name)
    mat.use_backface_culling = True
    if mat.node_tree is None:
        mat.use_nodes = True
    bsdf = mat.node_tree.nodes.get("Principled BSDF")
    if bsdf is not None:
        tint = MATERIAL_TINTS.get(name, (1.0, 1.0, 1.0))
        bsdf.inputs["Base Color"].default_value = (*tint, 1.0)
        bsdf.inputs["Roughness"].default_value = 0.5
        bsdf.inputs["Metallic"].default_value = 0.0
    return mat


def export_prop(
    prop_name: str,
    build_lod_fn: Callable[[PartAccumulator], None],
    solids: list[dict],
    out_dir: Path,
    lod_screen_heights: Sequence[float] = (0.30, 0.10, 0.0),
    surfaces_link: str = "../surfaces",
    recipes_dir: Path | None = None,
) -> dict:
    """Build LOD0/LOD1/LOD2 in a fresh Blender scene, validate, and export GLB + recipe + solids JSON."""
    validate_solids(solids, prop_name)

    bpy.ops.wm.read_factory_settings(use_empty=True)
    tri_counts: dict[int, int] = {}
    vert_counts: dict[int, int] = {}
    mats_by_lod: dict[int, set[str]] = {}
    used_materials: set[str] = set()
    bbox_min = Vector((1e9, 1e9, 1e9))
    bbox_max = Vector((-1e9, -1e9, -1e9))

    for lod in (0, 1, 2):
        acc = PartAccumulator(prop_name, lod)
        build_lod_fn(acc)
        lod_tris = 0
        lod_verts = 0
        lod_mats: set[str] = set()

        for mat_name in sorted(acc.meshes.keys()):
            bm = acc.meshes[mat_name]
            bmesh.ops.triangulate(bm, faces=bm.faces, quad_method="BEAUTY", ngon_method="EAR_CLIP")
            bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
            bm.normal_update()
            n_tris = len(bm.faces)
            n_verts = len(bm.verts)
            if n_tris == 0:
                bm.free()
                continue
            lod_tris += n_tris
            lod_verts += n_verts
            used_materials.add(mat_name)
            lod_mats.add(mat_name)

            if lod == 0:
                for v in bm.verts:
                    bbox_min.x = min(bbox_min.x, v.co.x)
                    bbox_min.y = min(bbox_min.y, v.co.y)
                    bbox_min.z = min(bbox_min.z, v.co.z)
                    bbox_max.x = max(bbox_max.x, v.co.x)
                    bbox_max.y = max(bbox_max.y, v.co.y)
                    bbox_max.z = max(bbox_max.z, v.co.z)

            node_name = f"{material_slug(mat_name)}_LOD{lod}"
            me = bpy.data.meshes.new(node_name)
            bm.to_mesh(me)
            bm.free()
            me.update()
            me.materials.append(create_export_material(mat_name))

            ob = bpy.data.objects.new(node_name, me)
            ob["private"] = False
            bpy.context.collection.objects.link(ob)

        if lod_tris == 0:
            raise ValueError(f"{prop_name} LOD{lod} produced 0 triangles")
        if lod_tris > LOD_TRI_LIMITS[lod]:
            raise ValueError(
                f"{prop_name} LOD{lod} has {lod_tris} tris, exceeding limit {LOD_TRI_LIMITS[lod]}"
            )
        tri_counts[lod] = lod_tris
        vert_counts[lod] = lod_verts
        mats_by_lod[lod] = lod_mats

    if not (mats_by_lod[0] == mats_by_lod[1] == mats_by_lod[2]):
        raise ValueError(
            f"{prop_name}: LOD material sets must match across LOD0/1/2: "
            f"LOD0={sorted(mats_by_lod[0])}, LOD1={sorted(mats_by_lod[1])}, LOD2={sorted(mats_by_lod[2])}"
        )

    out_dir.mkdir(parents=True, exist_ok=True)
    glb_path = out_dir / f"{prop_name}.glb"
    bpy.ops.export_scene.gltf(
        filepath=str(glb_path),
        export_format="GLB",
        export_yup=True,
        export_texcoords=True,
        export_normals=True,
        export_materials="EXPORT",
        export_apply=True,
        export_extras=True,
        export_cameras=False,
        export_lights=False,
        export_animations=False,
    )

    solids_text = json.dumps(solids, indent=2) + "\n"
    (out_dir / f"{prop_name}.solids.json").write_text(solids_text, encoding="utf-8")

    rel_surfaces = os.path.relpath(SURFACES_DIR, out_dir)
    recipe = {
        "source": f"{prop_name}.glb",
        "name": prop_name,
        "forward": "-Z",
        "lodScreenHeights": list(lod_screen_heights),
        "surfaces": {
            "from": rel_surfaces,
            "link": surfaces_link,
        },
    }
    (out_dir / f"{prop_name}.cook.json").write_text(json.dumps(recipe, indent=2) + "\n", encoding="utf-8")

    if recipes_dir is not None:
        recipes_dir.mkdir(parents=True, exist_ok=True)
        (recipes_dir / f"{prop_name}.solids.json").write_text(solids_text, encoding="utf-8")
        rel_from_recipes = os.path.relpath(SURFACES_DIR, recipes_dir)
        rel_glb = os.path.relpath(glb_path, recipes_dir)
        recipe_committed = {
            "source": rel_glb,
            "name": prop_name,
            "forward": "-Z",
            "lodScreenHeights": list(lod_screen_heights),
            "surfaces": {
                "from": rel_from_recipes,
                "link": surfaces_link,
            },
        }
        (recipes_dir / f"{prop_name}.cook.json").write_text(
            json.dumps(recipe_committed, indent=2) + "\n", encoding="utf-8"
        )

    # Dimensions in glTF Y-up: width=X, height=Y(Bl Z), depth=Z(Bl Y)
    dims_gltf = [
        round(bbox_max.x - bbox_min.x, 4),
        round(bbox_max.z - bbox_min.z, 4),
        round(bbox_max.y - bbox_min.y, 4),
    ]
    return {
        "name": prop_name,
        "glb": str(glb_path),
        "bytes": glb_path.stat().st_size,
        "tris": tri_counts,
        "verts": vert_counts,
        "hulls": len(solids),
        "materials": sorted(used_materials),
        "dims_m_xyz": dims_gltf,
        "y_range_m": [round(bbox_min.z, 4), round(bbox_max.z, 4)],
    }
