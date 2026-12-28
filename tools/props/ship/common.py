"""Shared deterministic bmesh, surface-UV, collision, and glTF export helpers for Batch 3 Ship props.

Conventions (matching `tools/cooker` and `assets/surfaces/*.surface.json`):
- Blender internal axes are Z-up; `export_yup=True` converts to glTF Y-up (`X -> X, Z -> Y, Y -> -Z`).
- Every exported mesh is watertight, closed manifold, outward-wound, beveled, and >= 4 mm thick.
- Materials are strictly `surface:<base>[/<variant>]` with zero embedded images.
- Identical material node sets are emitted across `_LOD0`, `_LOD1`, and `_LOD2` to prevent cooker LOD fallback.
"""

from __future__ import annotations

import json
import math
import os
from pathlib import Path
from typing import Callable, Sequence

import bmesh
import bpy
from mathutils import Euler, Matrix, Vector

REPO_ROOT = Path(__file__).resolve().parents[3]
SURFACES_DIR = REPO_ROOT / "assets" / "surfaces"

LOD_TRI_LIMITS = {0: 6000, 1: 1500, 2: 300}
MAX_COLLISION_HULLS = 12
MIN_THICKNESS_M = 0.004

# Linear baseColorFactor tints paired with shared `assets/surfaces/*.surface.json` maps.
SURFACE_TINTS: dict[str, tuple[float, float, float]] = {
    "surface:spar": (1.0, 1.0, 1.0),
    "surface:spar/dark": (0.48, 0.35, 0.24),
    "surface:deck": (1.0, 1.0, 1.0),
    "surface:iron": (1.0, 1.0, 1.0),
    "surface:iron/glass": (0.30, 0.42, 0.45),
    "surface:copper": (1.0, 1.0, 1.0),
    "surface:copper/bronze": (1.32, 0.98, 0.52),
    "surface:copper/brass": (1.55, 1.32, 0.66),
    "surface:rope": (1.0, 1.0, 1.0),
    "surface:rope/tarred": (0.16, 0.12, 0.09),
    "surface:canvas": (1.0, 1.0, 1.0),
    "surface:tarred": (1.0, 1.0, 1.0),
    "surface:painted/ochre": (0.64, 0.44, 0.18),
    "surface:painted/white": (0.86, 0.83, 0.76),
    "surface:painted/red": (0.40, 0.085, 0.06),
}

_SURFACE_CACHE: dict[str, dict] = {}


def read_surface(material_name: str) -> dict:
    assert material_name.startswith("surface:"), f"Material must start with 'surface:': {material_name}"
    base = material_name.split(":", 1)[1].split("/", 1)[0]
    if base not in _SURFACE_CACHE:
        path = SURFACES_DIR / f"{base}.surface.json"
        if not path.exists():
            raise FileNotFoundError(f"Unknown shared surface '{base}' ({path})")
        _SURFACE_CACHE[base] = json.loads(path.read_text(encoding="utf-8"))
    return _SURFACE_CACHE[base]


def material_slug(material_name: str) -> str:
    return material_name.replace("surface:", "").replace("/", "_")


class SeededRng:
    """Deterministic FNV-1a + LCG PRNG for reproducible per-piece surface variation."""

    def __init__(self, seed_name: str):
        h = 2166136261
        for ch in seed_name.encode("utf-8"):
            h = ((h ^ ch) * 16777619) & 0xFFFFFFFF
        self._state = h

    def random(self) -> float:
        self._state = (self._state * 1664525 + 1013904223) & 0xFFFFFFFF
        s = ((self._state ^ (self._state >> 15)) * 2246822519) & 0xFFFFFFFF
        return ((s ^ (s >> 13)) & 0xFFFFFFFF) / 4294967296.0


def piece_hash(tag: str) -> float:
    return 0.05 + 0.90 * SeededRng(tag).random()


def create_export_material(material_name: str) -> bpy.types.Material:
    if material_name in bpy.data.materials:
        return bpy.data.materials[material_name]
    read_surface(material_name)
    mat = bpy.data.materials.new(name=material_name)
    mat.use_nodes = True
    bsdf = mat.node_tree.nodes.get("Principled BSDF")
    if bsdf is not None:
        r, g, b = SURFACE_TINTS.get(material_name, (1.0, 1.0, 1.0))
        bsdf.inputs["Base Color"].default_value = (r, g, b, 1.0)
        if material_name.startswith("surface:iron/glass"):
            bsdf.inputs["Roughness"].default_value = 0.08
            bsdf.inputs["Metallic"].default_value = 0.0
        elif material_name.startswith("surface:copper"):
            bsdf.inputs["Roughness"].default_value = 0.28
            bsdf.inputs["Metallic"].default_value = 0.85
        elif material_name.startswith("surface:iron"):
            bsdf.inputs["Roughness"].default_value = 0.48
            bsdf.inputs["Metallic"].default_value = 0.72
        elif material_name.startswith("surface:rope"):
            bsdf.inputs["Roughness"].default_value = 0.88
            bsdf.inputs["Metallic"].default_value = 0.0
        else:
            bsdf.inputs["Roughness"].default_value = 0.62
            bsdf.inputs["Metallic"].default_value = 0.0
    return mat


def check_watertight_and_outward(bm: bmesh.types.BMesh, label: str) -> None:
    bm.verts.ensure_lookup_table()
    bm.edges.ensure_lookup_table()
    bm.faces.ensure_lookup_table()
    for v in bm.verts:
        if not (math.isfinite(v.co.x) and math.isfinite(v.co.y) and math.isfinite(v.co.z)):
            raise ValueError(f"{label}: non-finite vertex {v.co}")
    boundary = [e for e in bm.edges if e.is_boundary]
    non_manifold = [e for e in bm.edges if len(e.link_faces) != 2]
    if boundary or non_manifold:
        raise ValueError(f"{label}: not watertight (boundary={len(boundary)}, non_manifold={len(non_manifold)})")
    vol = bm.calc_volume(signed=True)
    if vol < 0.0:
        bmesh.ops.reverse_faces(bm, faces=bm.faces)
        bm.normal_update()
        vol = bm.calc_volume(signed=True)
    if vol <= 1e-10:
        raise ValueError(f"{label}: degenerate volume ({vol})")


def project_triplanar_meters(co: Vector, n: Vector, grain_axis: str) -> tuple[float, float]:
    ax, ay, az = abs(n.x), abs(n.y), abs(n.z)
    if grain_axis == "X":
        along = co.x
        across = co.y if az >= ay else co.z
    elif grain_axis == "Y":
        along = co.y
        across = co.x if az >= ax else co.z
    else:
        along = co.z
        across = co.x if ay >= ax else co.y
        if az >= ax and az >= ay:
            across, along = co.x, co.y
    return (across, along)


class PartAccumulator:
    """Collects watertight bmesh parts grouped by shared surface material for one LOD level."""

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
        src.normal_update()
        bmesh.ops.recalc_face_normals(src, faces=src.faces)
        check_watertight_and_outward(src, f"{self.prop_name}_LOD{self.lod}:{piece_tag}")

        dst = self.get_bm(material)
        uv0_dst = dst.loops.layers.uv.get("UVMap")
        uv1_dst = dst.loops.layers.uv.get("UVLook")
        uv0_src = src.loops.layers.uv.get("UVMap")

        surf = read_surface(material)
        size = float(surf.get("size", 1.0))
        grain = surf.get("grain", "v")
        boards = surf.get("boards", [])

        rng = SeededRng(f"{self.prop_name}:{piece_tag}")
        pid = piece_hash(f"{self.prop_name}:{piece_tag}")
        u_shift = rng.random()
        v_shift = rng.random()
        strip = boards[board_idx % len(boards)] if (boards and board_idx is not None) else (boards[int(rng.random() * len(boards))] if boards else (0.0, 1.0))

        src.verts.ensure_lookup_table()
        src.edges.ensure_lookup_table()
        vert_look_y: dict[int, float] = {}
        for v in src.verts:
            if not v.link_edges:
                vert_look_y[v.index] = wear_flat
            else:
                max_ang = 0.0
                for e in v.link_edges:
                    if len(e.link_faces) == 2:
                        max_ang = max(max_ang, e.calc_face_angle(0.0))
                if max_ang >= math.radians(32.0):
                    vert_look_y[v.index] = wear_edge
                elif max_ang <= math.radians(10.0):
                    vert_look_y[v.index] = wear_flat
                else:
                    t = (max_ang - math.radians(10.0)) / math.radians(22.0)
                    vert_look_y[v.index] = wear_flat + t * (wear_edge - wear_flat)

        vmap = {v.index: dst.verts.new(v.co) for v in src.verts}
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
                    u_m, v_m = l_src[uv0_src].uv[0] * uv_scale, l_src[uv0_src].uv[1] * uv_scale
                else:
                    u_m, v_m = project_triplanar_meters(l_src.vert.co, n, grain_axis)
                    u_m *= uv_scale
                    v_m *= uv_scale
                if boards:
                    span = strip[1] - strip[0]
                    u_tex = strip[0] + (((u_m / size) + u_shift) % 1.0) * span
                else:
                    u_tex = (u_m / size) + u_shift
                v_tex = (v_m / size) + v_shift
                l_dst[uv0_dst].uv = (v_tex, u_tex) if grain == "u" else (u_tex, v_tex)
                l_dst[uv1_dst].uv = (pid, 1.0 - vert_look_y[l_src.vert.index])

        src.free()


def bevel_sharp_edges(
    bm: bmesh.types.BMesh,
    width: float,
    segments: int = 2,
    angle_deg: float = 30.0,
) -> None:
    if width <= 0.0 or segments <= 0:
        return
    bm.edges.ensure_lookup_table()
    bm.faces.ensure_lookup_table()
    bm.normal_update()
    limit = math.radians(angle_deg)
    edges = [e for e in bm.edges if len(e.link_faces) == 2 and e.calc_face_angle(0.0) >= limit]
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


def transform_bm(
    bm: bmesh.types.BMesh,
    translate: tuple[float, float, float] = (0.0, 0.0, 0.0),
    rot_euler: tuple[float, float, float] = (0.0, 0.0, 0.0),
    matrix: Matrix | None = None,
) -> bmesh.types.BMesh:
    if matrix is not None:
        bmesh.ops.transform(bm, matrix=matrix, verts=bm.verts)
    if any(abs(a) > 1e-9 for a in rot_euler):
        bmesh.ops.transform(bm, matrix=Euler(rot_euler, "XYZ").to_matrix().to_4x4(), verts=bm.verts)
    if any(abs(t) > 1e-9 for t in translate):
        bmesh.ops.translate(bm, vec=Vector(translate), verts=bm.verts)
    bm.normal_update()
    return bm


def make_beveled_box(
    size: tuple[float, float, float],
    center: tuple[float, float, float] = (0.0, 0.0, 0.0),
    bevel: float = 0.005,
    bevel_segs: int = 2,
    rot_euler: tuple[float, float, float] = (0.0, 0.0, 0.0),
) -> bmesh.types.BMesh:
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    sx, sy, sz = size
    for v in bm.verts:
        v.co.x *= sx
        v.co.y *= sy
        v.co.z *= sz
    if bevel > 0.0 and bevel_segs > 0:
        b = min(bevel, min(sx, sy, sz) * 0.34)
        bevel_sharp_edges(bm, b, segments=bevel_segs, angle_deg=35.0)
    transform_bm(bm, translate=center, rot_euler=rot_euler)
    set_smooth(bm, True)
    return bm


def make_extruded_poly(
    pts_2d: Sequence[tuple[float, float]],
    z0: float,
    z1: float,
    bevel: float = 0.004,
    bevel_segs: int = 2,
    matrix: Matrix | None = None,
) -> bmesh.types.BMesh:
    bm = bmesh.new()
    bottom = [bm.verts.new((x, y, z0)) for x, y in pts_2d]
    top = [bm.verts.new((x, y, z1)) for x, y in pts_2d]
    n = len(pts_2d)
    bm.faces.new(list(reversed(bottom)))
    bm.faces.new(top)
    for i in range(n):
        j = (i + 1) % n
        bm.faces.new([bottom[i], bottom[j], top[j], top[i]])
    bm.normal_update()
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    if bevel > 0.0 and bevel_segs > 0:
        bevel_sharp_edges(bm, bevel, segments=bevel_segs, angle_deg=28.0)
    if matrix is not None:
        bmesh.ops.transform(bm, matrix=matrix, verts=bm.verts)
    set_smooth(bm, True)
    return bm


def make_lathe(
    profile_zr: Sequence[tuple[float, float]],
    segments: int = 24,
    center: tuple[float, float, float] = (0.0, 0.0, 0.0),
    axis: str = "Z",
    rot_euler: tuple[float, float, float] = (0.0, 0.0, 0.0),
    bevel_caps: bool = False,
) -> bmesh.types.BMesh:
    """Watertight solid of revolution from (z_along, radius) points (radii > 0)."""
    bm = bmesh.new()
    uv_layer = bm.loops.layers.uv.new("UVMap")
    arc_s = [0.0]
    for i in range(1, len(profile_zr)):
        dz = profile_zr[i][0] - profile_zr[i - 1][0]
        dr = profile_zr[i][1] - profile_zr[i - 1][1]
        arc_s.append(arc_s[-1] + math.hypot(dz, dr))
    max_r = max(r for _, r in profile_zr)
    circ = 2.0 * math.pi * max_r

    rings: list[list[bmesh.types.BMVert]] = []
    for z, r in profile_zr:
        rr = max(r, 0.002)
        rings.append([
            bm.verts.new((math.cos(2.0 * math.pi * k / segments) * rr, math.sin(2.0 * math.pi * k / segments) * rr, z))
            for k in range(segments)
        ])

    for i in range(len(rings) - 1):
        r0, r1 = rings[i], rings[i + 1]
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

    z0, rad0 = profile_zr[0]
    pole_b = bm.verts.new((0.0, 0.0, z0))
    for k in range(segments):
        kn = (k + 1) % segments
        f = bm.faces.new([pole_b, rings[0][kn], rings[0][k]])
        f.smooth = bevel_caps
        a0, a1 = 2.0 * math.pi * k / segments, 2.0 * math.pi * kn / segments
        f.loops[0][uv_layer].uv = (0.0, 0.0)
        f.loops[1][uv_layer].uv = (math.cos(a1) * rad0, math.sin(a1) * rad0)
        f.loops[2][uv_layer].uv = (math.cos(a0) * rad0, math.sin(a0) * rad0)

    z1, rad1 = profile_zr[-1]
    pole_t = bm.verts.new((0.0, 0.0, z1))
    for k in range(segments):
        kn = (k + 1) % segments
        f = bm.faces.new([pole_t, rings[-1][k], rings[-1][kn]])
        f.smooth = bevel_caps
        a0, a1 = 2.0 * math.pi * k / segments, 2.0 * math.pi * kn / segments
        f.loops[0][uv_layer].uv = (0.0, 0.0)
        f.loops[1][uv_layer].uv = (math.cos(a0) * rad1, math.sin(a0) * rad1)
        f.loops[2][uv_layer].uv = (math.cos(a1) * rad1, math.sin(a1) * rad1)

    if axis == "X":
        bmesh.ops.transform(bm, matrix=Matrix.Rotation(math.pi / 2.0, 4, "Y"), verts=bm.verts)
    elif axis == "Y":
        bmesh.ops.transform(bm, matrix=Matrix.Rotation(-math.pi / 2.0, 4, "X"), verts=bm.verts)
    transform_bm(bm, translate=center, rot_euler=rot_euler)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return bm


def make_hollow_ring(
    profile_zr: Sequence[tuple[float, float]],
    segments: int = 24,
    center: tuple[float, float, float] = (0.0, 0.0, 0.0),
    axis: str = "Z",
    rot_euler: tuple[float, float, float] = (0.0, 0.0, 0.0),
) -> bmesh.types.BMesh:
    """Watertight annular solid of revolution from a closed loop of (z_along, radius) points."""
    bm = bmesh.new()
    uv_layer = bm.loops.layers.uv.new("UVMap")
    m = len(profile_zr)
    arc_s = [0.0]
    for i in range(1, m + 1):
        p0, p1 = profile_zr[i - 1], profile_zr[i % m]
        arc_s.append(arc_s[-1] + math.hypot(p1[0] - p0[0], p1[1] - p0[1]))
    max_r = max(r for _, r in profile_zr)
    circ = 2.0 * math.pi * max_r

    rings = [
        [
            bm.verts.new((math.cos(2.0 * math.pi * k / segments) * r, math.sin(2.0 * math.pi * k / segments) * r, z))
            for k in range(segments)
        ]
        for z, r in profile_zr
    ]
    for i in range(m):
        r0, r1 = rings[i], rings[(i + 1) % m]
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
    transform_bm(bm, translate=center, rot_euler=rot_euler)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return bm


def make_cylinder_between(
    p0: Sequence[float],
    p1: Sequence[float],
    r0: float,
    r1: float | None = None,
    segments: int = 12,
    bevel_end: bool = True,
) -> bmesh.types.BMesh:
    v0, v1 = Vector(p0), Vector(p1)
    delta = v1 - v0
    length = delta.length
    if length < 1e-6:
        raise ValueError("Zero-length cylinder")
    rad1 = r0 if r1 is None else r1
    if bevel_end and length > 0.012:
        b0 = min(r0 * 0.25, length * 0.08, 0.004)
        b1 = min(rad1 * 0.25, length * 0.08, 0.004)
        profile = [(0.0, max(r0 - b0, 0.002)), (b0, r0), (length - b1, rad1), (length, max(rad1 - b1, 0.002))]
    else:
        profile = [(0.0, r0), (length, rad1)]
    bm = make_lathe(profile, segments=segments, bevel_caps=False)
    quat = Vector((0.0, 0.0, 1.0)).rotation_difference(delta.normalized())
    bmesh.ops.transform(bm, matrix=quat.to_matrix().to_4x4(), verts=bm.verts)
    bmesh.ops.translate(bm, vec=v0, verts=bm.verts)
    bm.normal_update()
    return bm


def make_tube(
    points: Sequence[Sequence[float]],
    radius: float | Callable[[float], float],
    radial_segs: int = 10,
    closed: bool = False,
    twist_lobes: int = 0,
    twist_amp: float = 0.14,
    twist_pitch: float = 0.06,
) -> bmesh.types.BMesh:
    pts = [Vector(p) for p in points]
    n = len(pts)
    assert n >= 2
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
        tangents.append(t.normalized() if t.length > 1e-9 else Vector((0.0, 0.0, 1.0)))

    t0 = tangents[0]
    ref = Vector((0.0, 0.0, 1.0)) if abs(t0.z) < 0.9 else Vector((1.0, 0.0, 0.0))
    u = ref.cross(t0).normalized()
    frames: list[tuple[Vector, Vector, Vector]] = [(t0, u, t0.cross(u).normalized())]
    for i in range(1, n):
        ti = tangents[i]
        pt, pu, _ = frames[-1]
        q = pt.rotation_difference(ti)
        ui = (q @ pu).normalized()
        vi = ti.cross(ui).normalized()
        frames.append((ti, ui, vi))

    arc = [0.0]
    for i in range(1, n):
        arc.append(arc[-1] + (pts[i] - pts[i - 1]).length)
    total = max(arc[-1], 1e-6)

    bm = bmesh.new()
    uv_layer = bm.loops.layers.uv.new("UVMap")
    rings: list[list[bmesh.types.BMVert]] = []
    r_avg = radius(0.5) if callable(radius) else radius
    circ = 2.0 * math.pi * max(r_avg, 0.002)

    for i in range(n):
        s_norm = arc[i] / total
        r_base = radius(s_norm) if callable(radius) else radius
        _, ui, vi = frames[i]
        ring = []
        for k in range(radial_segs):
            ang = 2.0 * math.pi * k / radial_segs
            r = r_base
            if twist_lobes > 0:
                phase = twist_lobes * ang + 2.0 * math.pi * (arc[i] / max(twist_pitch, 1e-4))
                r *= 1.0 + twist_amp * math.cos(phase)
            co = pts[i] + ui * (math.cos(ang) * r) + vi * (math.sin(ang) * r)
            ring.append(bm.verts.new(co))
        rings.append(ring)

    seg_count = n if closed else (n - 1)
    for i in range(seg_count):
        r0 = rings[i]
        r1 = rings[(i + 1) % n]
        s0 = arc[i]
        s1 = arc[i + 1] if (i + 1 < n) else total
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
        t_start = tangents[0]
        r_start = max(radius(0.0) if callable(radius) else radius, 0.002)
        p_start = bm.verts.new(pts[0] - t_start * (r_start * 0.45))
        for k in range(radial_segs):
            kn = (k + 1) % radial_segs
            f = bm.faces.new([p_start, rings[0][kn], rings[0][k]])
            f.smooth = True
        t_end = tangents[-1]
        r_end = max(radius(1.0) if callable(radius) else radius, 0.002)
        p_end = bm.verts.new(pts[-1] + t_end * (r_end * 0.45))
        for k in range(radial_segs):
            kn = (k + 1) % radial_segs
            f = bm.faces.new([p_end, rings[-1][k], rings[-1][kn]])
            f.smooth = True

    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return bm


def make_sphere(radius: float, center: tuple[float, float, float], segments: int = 10, rings: int = 6) -> bmesh.types.BMesh:
    """Deterministic watertight sphere built explicitly via latitude/longitude rings (avoids create_uvsphere)."""
    bm = bmesh.new()
    cx, cy, cz = center
    pole_b = bm.verts.new((cx, cy, cz - radius))
    lat_rings: list[list[bmesh.types.BMVert]] = []
    for ri in range(1, rings):
        phi = -0.5 * math.pi + math.pi * (ri / rings)
        rz = cz + math.sin(phi) * radius
        rr = math.cos(phi) * radius
        lat_rings.append([
            bm.verts.new((cx + math.cos(2.0 * math.pi * k / segments) * rr, cy + math.sin(2.0 * math.pi * k / segments) * rr, rz))
            for k in range(segments)
        ])
    pole_t = bm.verts.new((cx, cy, cz + radius))

    for k in range(segments):
        kn = (k + 1) % segments
        f = bm.faces.new([pole_b, lat_rings[0][kn], lat_rings[0][k]])
        f.smooth = True
    for ri in range(len(lat_rings) - 1):
        r0, r1 = lat_rings[ri], lat_rings[ri + 1]
        for k in range(segments):
            kn = (k + 1) % segments
            f = bm.faces.new([r0[k], r0[kn], r1[kn], r1[k]])
            f.smooth = True
    top_r = lat_rings[-1]
    for k in range(segments):
        kn = (k + 1) % segments
        f = bm.faces.new([pole_t, top_r[k], top_r[kn]])
        f.smooth = True
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return bm


def box_solid_gltf(center_bl: Sequence[float], size_bl: Sequence[float]) -> dict:
    """Convert Blender Z-up box `(cx, cy, cz), (sx, sy, sz)` to glTF Y-up `readySolid` box."""
    cx, cy, cz = center_bl
    sx, sy, sz = size_bl
    return {
        "box": {
            "at": [round(cx, 5), round(cz, 5), round(-cy, 5)],
            "half": [round(sx * 0.5, 5), round(sz * 0.5, 5), round(sy * 0.5, 5)],
        }
    }


def cyl_hull_gltf(center_bl: Sequence[float], radius: float, height: float, segments: int = 10) -> dict:
    """Convert Blender Z-up vertical cylinder to glTF Y-up convex hull vertices."""
    cx, cy, cz = center_bl
    pts = []
    for dz in (-height * 0.5, height * 0.5):
        y_gltf = cz + dz
        for k in range(segments):
            a = 2.0 * math.pi * k / segments
            x_gltf = cx + math.cos(a) * radius
            z_gltf = -(cy + math.sin(a) * radius)
            pts.append([round(x_gltf, 5), round(y_gltf, 5), round(z_gltf, 5)])
    return {"hull": pts}


def reset_scene() -> None:
    bpy.ops.wm.read_factory_settings(use_empty=True)


def export_prop(
    prop_name: str,
    lods: dict[int, PartAccumulator],
    solids: list[dict],
    out_dir: Path,
    recipes_dir: Path | None = None,
    lod_screen_heights: tuple[float, float, float] = (0.35, 0.12, 0.0),
    surfaces_link: str = "../surfaces",
) -> dict:
    if not (1 <= len(solids) <= MAX_COLLISION_HULLS):
        raise ValueError(f"{prop_name}: collision solid count {len(solids)} outside [1, {MAX_COLLISION_HULLS}]")

    reset_scene()
    tri_counts: dict[int, int] = {}
    vert_counts: dict[int, int] = {}
    mats_by_lod: dict[int, set[str]] = {}
    used_materials: set[str] = set()

    bbox_min = Vector((1e9, 1e9, 1e9))
    bbox_max = Vector((-1e9, -1e9, -1e9))

    for lod in (0, 1, 2):
        acc = lods[lod]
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
            raise ValueError(f"{prop_name} LOD{lod} has {lod_tris} tris > limit {LOD_TRI_LIMITS[lod]}")
        tri_counts[lod] = lod_tris
        vert_counts[lod] = lod_verts
        mats_by_lod[lod] = lod_mats

    if not (mats_by_lod[0] == mats_by_lod[1] == mats_by_lod[2]):
        raise ValueError(
            f"{prop_name}: LOD material sets mismatch: "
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
        "surfaces": {"from": rel_surfaces, "link": surfaces_link},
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
            "surfaces": {"from": rel_from_recipes, "link": surfaces_link},
        }
        (recipes_dir / f"{prop_name}.cook.json").write_text(
            json.dumps(recipe_committed, indent=2) + "\n", encoding="utf-8"
        )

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
