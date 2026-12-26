"""Shared deterministic bmesh geometry, shared-surface UV/wear mapping, and GLB export
for gun-crew tools (`tools/props/gun_crew/`) and fixed land props (`tools/props/land/`).

Conventions:
- Authoring space: Blender right-handed Z-up (+Z up, -Y forward, +X right), metres, ground at z = 0.0.
- Export space (glTF, export_yup=True): right-handed Y-up (+Y up, -Z forward, +X right), ground at y = 0.0.
  Exact mapping: Blender (x, y, z) -> glTF (x, z, -y).
- Materials strictly reference shared `assets/surfaces/*.surface.json` names with ZERO embedded textures.
- Every sub-solid is verified watertight, manifold, outward-wound, and canonicalized for 100% byte-identical
  determinism across repeated runs.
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

LOD_TRI_LIMITS: dict[int, int] = {0: 6000, 1: 1500, 2: 300}
MAX_COLLISION_HULLS: int = 12

# Material baseColorFactor tints (linear RGB) preserved by tools/cooker for variants of shared surfaces.
# Every base surface name MUST exist in assets/surfaces/<base>.surface.json.
MATERIAL_TINTS: dict[str, tuple[float, float, float]] = {
    "surface:spar": (1.0, 1.0, 1.0),
    "surface:spar/dark": (0.42, 0.30, 0.20),      # Lignum vitae / dark seasoned hardwood
    "surface:spar/ash": (1.0, 0.96, 0.86),        # Pale oiled ash (rammer/sponge staves, handspike)
    "surface:deck": (1.0, 1.0, 1.0),
    "surface:iron": (1.0, 1.0, 1.0),
    "surface:copper": (1.0, 1.0, 1.0),
    "surface:rope": (1.0, 1.0, 1.0),
    "surface:rope/tarred": (0.16, 0.12, 0.09),    # Stockholm-tarred strops, lashings, charred match tips
    "surface:canvas": (1.0, 1.0, 1.0),            # Raw sheepskin/wool fleece & sailcloth
    "surface:tarred": (1.0, 1.0, 1.0),
    "surface:stone": (1.0, 1.0, 1.0),             # Hewn masonry blocks & carved stone basin
    "surface:stone/mortar": (0.45, 0.43, 0.39),   # Recessed lime mortar core
    "surface:rock": (1.0, 1.0, 1.0),
    "surface:painted/red": (0.40, 0.085, 0.06),
    "surface:painted/ochre": (0.60, 0.39, 0.15),
    "surface:painted/hull_blue": (0.16, 0.30, 0.40),
    "surface:painted/hull_cream": (0.82, 0.78, 0.68),
}

_SURFACE_CACHE: dict[str, dict] = {}


def read_surface(material_name: str) -> dict:
    """Load surface metadata (size, grain, boards, color, roughness, metal, look) from assets/surfaces/."""
    assert material_name.startswith("surface:"), f"Material must start with 'surface:': {material_name}"
    base = material_name.split(":", 1)[1].split("/", 1)[0]
    if base not in _SURFACE_CACHE:
        path = SURFACES_DIR / f"{base}.surface.json"
        if not path.exists():
            raise FileNotFoundError(f"Unknown shared surface '{base}' ({path})")
        _SURFACE_CACHE[base] = json.loads(path.read_text(encoding="utf-8"))
    return _SURFACE_CACHE[base]


def material_slug(material_name: str) -> str:
    """Convert 'surface:rope/tarred' -> 'rope_tarred' (matching tools/cooker/src/detail.mjs)."""
    return material_name.replace("surface:", "").replace("/", "_")


class SeededRng:
    """Deterministic FNV-1a + LCG PRNG."""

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


def _q(val: float) -> float:
    r = round(float(val), 6)
    return 0.0 if r == 0.0 else r


def _orthonormal_frame(axis: Vector, up_hint: Vector = Vector((0.0, 0.0, 1.0))) -> tuple[Vector, Vector, Vector]:
    """Return right-handed orthonormal basis (u, v, w) where w == axis.normalized()."""
    w = axis.normalized()
    if abs(w.dot(up_hint)) > 0.95:
        up_hint = Vector((1.0, 0.0, 0.0))
    u = up_hint.cross(w).normalized()
    v = w.cross(u).normalized()
    return u, v, w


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


def canonicalize_bmesh(src: bmesh.types.BMesh) -> bmesh.types.BMesh:
    """Rebuild bmesh with quantized coordinates and canonical vertex/face ordering for determinism."""
    uv0_src = src.loops.layers.uv.get("UVMap")
    uv1_src = src.loops.layers.uv.get("UVLook")

    src.verts.index_update()
    old_coords = [(_q(v.co.x), _q(v.co.y), _q(v.co.z)) for v in src.verts]
    v_order = sorted(range(len(old_coords)), key=lambda i: (old_coords[i], i))
    old_to_new = [0] * len(v_order)
    for new_i, old_i in enumerate(v_order):
        old_to_new[old_i] = new_i

    canon_faces: list[tuple[tuple[int, ...], bool, list[tuple[float, float]] | None, list[tuple[float, float]] | None]] = []
    for f in src.faces:
        ring = [old_to_new[v.index] for v in f.verts]
        kmin = min(range(len(ring)), key=ring.__getitem__)
        rot_ring = tuple(ring[kmin:] + ring[:kmin])
        loops = list(f.loops)
        rot_loops = loops[kmin:] + loops[:kmin]
        u0 = [(_q(l[uv0_src].uv[0]), _q(l[uv0_src].uv[1])) for l in rot_loops] if uv0_src is not None else None
        u1 = [(_q(l[uv1_src].uv[0]), _q(l[uv1_src].uv[1])) for l in rot_loops] if uv1_src is not None else None
        canon_faces.append((rot_ring, bool(f.smooth), u0, u1))
    canon_faces.sort(key=lambda item: item[0])

    dst = bmesh.new()
    uv0_dst = dst.loops.layers.uv.new("UVMap") if uv0_src is not None else None
    uv1_dst = dst.loops.layers.uv.new("UVLook") if uv1_src is not None else None
    new_verts = [dst.verts.new(old_coords[old_i]) for old_i in v_order]
    for ring, sm, u0, u1 in canon_faces:
        try:
            nf = dst.faces.new([new_verts[i] for i in ring])
        except ValueError:
            continue
        nf.smooth = sm
        if uv0_dst is not None and u0 is not None:
            for l, uv in zip(nf.loops, u0):
                l[uv0_dst].uv = uv
        if uv1_dst is not None and u1 is not None:
            for l, uv in zip(nf.loops, u1):
                l[uv1_dst].uv = uv
    dst.normal_update()
    src.free()
    return dst


def project_triplanar_meters(
    co: Vector,
    n: Vector,
    grain_axis: str,
    local_axes: tuple[Vector, Vector, Vector] | None = None,
    origin: Vector | None = None,
) -> tuple[float, float]:
    """Return (across_grain_m, along_grain_m) in real metres."""
    p = co - origin if origin is not None else co
    if local_axes is not None:
        ax, ay, az = local_axes
        px, py, pz = p.dot(ax), p.dot(ay), p.dot(az)
        nx, ny, nz = abs(n.dot(ax)), abs(n.dot(ay)), abs(n.dot(az))
    else:
        px, py, pz = p.x, p.y, p.z
        nx, ny, nz = abs(n.x), abs(n.y), abs(n.z)

    if grain_axis == "X":
        if nx >= ny and nx >= nz:
            return (py, pz)
        along = px
        across = py if nz >= ny else pz
    elif grain_axis == "Y":
        if ny >= nx and ny >= nz:
            return (px, pz)
        along = py
        across = px if nz >= nx else pz
    else:  # "Z"
        if nz >= nx and nz >= ny:
            return (px, py)
        along = pz
        across = px if ny >= nx else py
    return (across, along)


class PartAccumulator:
    """Collects verified watertight bmesh geometry per shared surface material for one LOD level."""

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
        local_axes: tuple[Vector, Vector, Vector] | None = None,
        uv_origin: Vector | None = None,
    ) -> None:
        """Merge a watertight bmesh into this LOD's material bucket with real-meter UVs and UVLook."""
        src.normal_update()
        bmesh.ops.recalc_face_normals(src, faces=src.faces)
        check_watertight_and_outward(src, f"{self.prop_name}_LOD{self.lod}:{piece_tag}")
        src = canonicalize_bmesh(src)
        bmesh.ops.recalc_face_normals(src, faces=src.faces)
        check_watertight_and_outward(src, f"{self.prop_name}_LOD{self.lod}:{piece_tag}:canon")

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
                    u_m, v_m = project_triplanar_meters(co, n, grain_axis, local_axes=local_axes, origin=uv_origin)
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


# ---------------------------------------------------------------------------
# Watertight primitive builders (Blender Z-up metres)
# ---------------------------------------------------------------------------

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
) -> bmesh.types.BMesh:
    """Watertight beveled rectangular prism centered at `center`."""
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    sx, sy, sz = (max(0.006, float(s)) for s in size)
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
    set_smooth(bm, True)
    return bm


def make_beam(
    p0: Sequence[float],
    p1: Sequence[float],
    width: float,
    thickness: float,
    up_hint: Sequence[float] = (0.0, 0.0, 1.0),
    bevel: float = 0.005,
    bevel_segs: int = 1,
) -> tuple[bmesh.types.BMesh, tuple[Vector, Vector, Vector], Vector]:
    """Watertight beveled rectangular timber beam from p0 to p1, returning (bm, local_axes, midpoint)."""
    a, b = Vector(p0), Vector(p1)
    delta = b - a
    length = max(0.008, delta.length)
    w = max(0.008, float(width))
    t = max(0.008, float(thickness))
    u, v, ax = _orthonormal_frame(delta, Vector(up_hint))
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    for vert in bm.verts:
        vert.co.x *= w
        vert.co.y *= t
        vert.co.z *= length
    if bevel > 0.0 and bevel_segs > 0:
        b_off = min(bevel, 0.32 * min(w, t, length))
        bevel_sharp_edges(bm, b_off, segments=bevel_segs, angle_deg=35.0)
    basis = Matrix((
        (u.x, v.x, ax.x, 0.0),
        (u.y, v.y, ax.y, 0.0),
        (u.z, v.z, ax.z, 0.0),
        (0.0, 0.0, 0.0, 1.0),
    ))
    mid = 0.5 * (a + b)
    bmesh.ops.transform(bm, matrix=Matrix.Translation(mid) @ basis, verts=bm.verts)
    set_smooth(bm, True)
    return bm, (u, v, ax), mid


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


def make_lathe(
    profile_zr: Sequence[tuple[float, float]],
    segments: int = 20,
    center: tuple[float, float, float] = (0.0, 0.0, 0.0),
    axis: str | Sequence[float] = "Z",
    cap_bottom: bool = True,
    cap_top: bool = True,
    write_uv: bool = True,
    phase_rad: float = 0.0,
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
            ang = phase_rad + 2.0 * math.pi * k / segments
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
                a0 = phase_rad + 2.0 * math.pi * k / segments
                a1 = phase_rad + 2.0 * math.pi * kn / segments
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
                a0 = phase_rad + 2.0 * math.pi * k / segments
                a1 = phase_rad + 2.0 * math.pi * kn / segments
                f.loops[0][uv_layer].uv = (0.0, 0.0)
                f.loops[1][uv_layer].uv = (math.cos(a0) * rad1, math.sin(a0) * rad1)
                f.loops[2][uv_layer].uv = (math.cos(a1) * rad1, math.sin(a1) * rad1)

    if isinstance(axis, str):
        if axis == "X":
            bmesh.ops.transform(bm, matrix=Matrix.Rotation(math.pi / 2.0, 4, "Y"), verts=bm.verts)
        elif axis == "Y":
            bmesh.ops.transform(bm, matrix=Matrix.Rotation(-math.pi / 2.0, 4, "X"), verts=bm.verts)
    else:
        u, v, w = _orthonormal_frame(Vector(axis))
        basis = Matrix((
            (u.x, v.x, w.x, 0.0),
            (u.y, v.y, w.y, 0.0),
            (u.z, v.z, w.z, 0.0),
            (0.0, 0.0, 0.0, 1.0),
        ))
        bmesh.ops.transform(bm, matrix=basis, verts=bm.verts)

    bmesh.ops.translate(bm, vec=Vector(center), verts=bm.verts)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return bm


def make_cylinder(
    p0: Sequence[float],
    p1: Sequence[float],
    r0: float,
    r1: float | None = None,
    segments: int = 16,
    cap_bevel: float = 0.003,
) -> bmesh.types.BMesh:
    """Watertight beveled tapered cylinder between arbitrary 3D points p0 and p1."""
    a, b = Vector(p0), Vector(p1)
    delta = b - a
    length = delta.length
    if r1 is None:
        r1 = r0
    cb = min(cap_bevel, length * 0.25, min(r0, r1) * 0.45)
    if cb > 1e-4:
        prof = [
            (0.0, max(0.001, r0 - cb)),
            (cb, r0),
            (length - cb, r1),
            (length, max(0.001, r1 - cb)),
        ]
    else:
        prof = [(0.0, r0), (length, r1)]
    return make_lathe(prof, segments=segments, center=tuple(a), axis=tuple(delta))


def make_hollow_ring(
    profile_zr: Sequence[tuple[float, float]],
    segments: int = 24,
    center: tuple[float, float, float] = (0.0, 0.0, 0.0),
    axis: str = "Z",
) -> bmesh.types.BMesh:
    """Watertight closed annular solid (e.g., iron hoop, copper band) from a closed 2D loop of (z, r)."""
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
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return bm


def make_tube(
    points: Sequence[Sequence[float]],
    radius: float | Callable[[float], float],
    radial_segs: int = 8,
    closed: bool = False,
    twist_lobes: int = 0,
    twist_amp: float = 0.14,
    twist_pitch: float = 0.075,
    cap_style: str = "round",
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
                        + ti * (sign * r_end * 0.42)
                        + (ui * math.cos(ang) + vi * math.sin(ang)) * (r_end * 0.65)
                    )
                    mid_ring.append(bm.verts.new(pos))
                pole = bm.verts.new(pts[end_idx] + ti * (sign * r_end * 0.70))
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
                    f = bm.faces.new([base_ring[k], base_ring[kn], pole] if sign > 0 else [pole, base_ring[kn], base_ring[k]])
                    f.smooth = False

    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return bm


def make_stave(
    z_samples: Sequence[tuple[float, float, float]],
    ang0: float,
    ang1: float,
    gap_ang: float = 0.008,
    bevel: float = 0.003,
    bevel_segs: int = 1,
) -> bmesh.types.BMesh:
    """Watertight coopered stave from [(z, r_inner, r_outer), ...] spanning [ang0, ang1] with chamfered seams."""
    a0 = ang0 + gap_ang * 0.5
    a1 = ang1 - gap_ang * 0.5
    bm = bmesh.new()
    rings = []
    for z, ri, ro in z_samples:
        v_o0 = bm.verts.new((math.cos(a0) * ro, math.sin(a0) * ro, z))
        v_o1 = bm.verts.new((math.cos(a1) * ro, math.sin(a1) * ro, z))
        v_i1 = bm.verts.new((math.cos(a1) * ri, math.sin(a1) * ri, z))
        v_i0 = bm.verts.new((math.cos(a0) * ri, math.sin(a0) * ri, z))
        rings.append((v_o0, v_o1, v_i1, v_i0))

    for i in range(len(rings) - 1):
        r0 = rings[i]
        r1 = rings[i + 1]
        for side in range(4):
            sn = (side + 1) % 4
            f = bm.faces.new([r0[side], r0[sn], r1[sn], r1[side]])
            f.smooth = side in (0, 2)

    r_bot = rings[0]
    r_top = rings[-1]
    bm.faces.new([r_bot[3], r_bot[2], r_bot[1], r_bot[0]])
    bm.faces.new([r_top[0], r_top[1], r_top[2], r_top[3]])
    bm.normal_update()
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)

    if bevel > 0.0 and bevel_segs > 0:
        bevel_sharp_edges(bm, bevel, segments=bevel_segs, angle_deg=35.0)
    set_smooth(bm, True)
    return bm


def make_sphere(
    center: Sequence[float],
    radius: float,
    u_segs: int = 18,
    v_segs: int = 12,
) -> bmesh.types.BMesh:
    """Watertight smooth sphere (e.g., cast-iron round shot) with clean spherical UVs."""
    bm = bmesh.new()
    bmesh.ops.create_uvsphere(bm, u_segments=u_segs, v_segments=v_segs, radius=radius)
    uv_layer = bm.loops.layers.uv.new("UVMap")
    circ = 2.0 * math.pi * radius
    for f in bm.faces:
        f.smooth = True
        for l in f.loops:
            p = l.vert.co
            theta = math.atan2(p.y, p.x)
            phi = math.acos(max(-1.0, min(1.0, p.z / max(radius, 1e-6))))
            l[uv_layer].uv = ((theta / (2.0 * math.pi) + 0.5) * circ, (phi / math.pi) * (math.pi * radius))
    bmesh.ops.translate(bm, vec=Vector(center), verts=bm.verts)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return bm


def make_hollow_basin(
    outer_min: Sequence[float],
    outer_max: Sequence[float],
    wall_t: float,
    floor_t: float,
    bevel: float = 0.014,
    bevel_segs: int = 2,
    inner_taper: float = 0.03,
) -> bmesh.types.BMesh:
    """Single watertight genus-0 monolithic hollowed stone basin with beveled rim & tapered cavity."""
    x0, y0, z0 = outer_min
    x1, y1, z1 = outer_max
    ix0, iy0 = x0 + wall_t, y0 + wall_t
    ix1, iy1 = x1 - wall_t, y1 - wall_t
    bx0, by0 = ix0 + inner_taper, iy0 + inner_taper
    bx1, by1 = ix1 - inner_taper, iy1 - inner_taper
    bz = z0 + floor_t

    bm = bmesh.new()
    # Bottom outer ring (0..3), top outer ring (4..7), top inner rim (8..11), cavity floor (12..15)
    ob = [bm.verts.new(p) for p in ((x0, y0, z0), (x1, y0, z0), (x1, y1, z0), (x0, y1, z0))]
    ot = [bm.verts.new(p) for p in ((x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1))]
    it = [bm.verts.new(p) for p in ((ix0, iy0, z1), (ix1, iy0, z1), (ix1, iy1, z1), (ix0, iy1, z1))]
    ib = [bm.verts.new(p) for p in ((bx0, by0, bz), (bx1, by0, bz), (bx1, by1, bz), (bx0, by1, bz))]

    bm.faces.new([ob[3], ob[2], ob[1], ob[0]])  # outer bottom
    bm.faces.new([ib[0], ib[1], ib[2], ib[3]])  # inner floor
    for k in range(4):
        kn = (k + 1) % 4
        bm.faces.new([ob[k], ob[kn], ot[kn], ot[k]])  # outer wall
        bm.faces.new([ot[k], ot[kn], it[kn], it[k]])  # top rim
        bm.faces.new([it[k], it[kn], ib[kn], ib[k]])  # inner wall

    bm.normal_update()
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    if bevel > 0.0 and bevel_segs > 0:
        b = min(bevel, wall_t * 0.32, floor_t * 0.35)
        bevel_sharp_edges(bm, b, segments=bevel_segs, angle_deg=35.0)
    set_smooth(bm, True)
    return bm


def make_swept_plank(
    frames: Sequence[tuple[Sequence[float], Sequence[float], Sequence[float], float]],
    thickness: float,
    bevel: float = 0.004,
) -> bmesh.types.BMesh:
    """Watertight swept wooden plank/strake along [(mid, up_dir, out_n, width), ...] with longitudinal UVs."""
    bm = bmesh.new()
    uv_layer = bm.loops.layers.uv.new("UVMap")
    ht = 0.5 * max(0.010, thickness)
    b = min(bevel, ht * 0.65)
    use_bev = b > 1e-4

    # Cross-section (u_across, v_normal) in 8-point chamfered or 4-point rectangular ring
    rings: list[list[bmesh.types.BMVert]] = []
    arc_s = [0.0]
    mids = [Vector(fr[0]) for fr in frames]
    for i in range(1, len(mids)):
        arc_s.append(arc_s[-1] + (mids[i] - mids[i - 1]).length)

    avg_w = sum(fr[3] for fr in frames) / max(1, len(frames))
    perim = 2.0 * (avg_w + thickness)

    for mid_s, up_s, out_s, width in frames:
        mid = Vector(mid_s)
        up = Vector(up_s).normalized()
        out = Vector(out_s).normalized()
        hw = 0.5 * max(0.012, width)
        if use_bev:
            bb = min(b, hw * 0.35)
            pts_2d = [
                (-hw + bb, -ht), (hw - bb, -ht),
                (hw, -ht + bb), (hw, ht - bb),
                (hw - bb, ht), (-hw + bb, ht),
                (-hw, ht - bb), (-hw, -ht + bb),
            ]
        else:
            pts_2d = [(-hw, -ht), (hw, -ht), (hw, ht), (-hw, ht)]
        ring = [bm.verts.new(mid + up * a + out * c) for a, c in pts_2d]
        rings.append(ring)

    m = len(rings[0])
    for i in range(len(rings) - 1):
        r0, r1 = rings[i], rings[i + 1]
        s0, s1 = arc_s[i], arc_s[i + 1]
        for k in range(m):
            kn = (k + 1) % m
            f = bm.faces.new([r0[k], r0[kn], r1[kn], r1[k]])
            f.smooth = True
            u0 = (k / m) * perim
            u1 = ((k + 1) / m) * perim
            f.loops[0][uv_layer].uv = (u0, s0)
            f.loops[1][uv_layer].uv = (u1, s0)
            f.loops[2][uv_layer].uv = (u1, s1)
            f.loops[3][uv_layer].uv = (u0, s1)

    f_start = bm.faces.new(list(reversed(rings[0])))
    f_end = bm.faces.new(rings[-1])
    f_start.smooth = False
    f_end.smooth = False
    for fc in (f_start, f_end):
        for idx_l, l in enumerate(fc.loops):
            ang = 2.0 * math.pi * idx_l / m
            l[uv_layer].uv = (math.cos(ang) * 0.04, math.sin(ang) * 0.04)

    bm.normal_update()
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return bm


# ---------------------------------------------------------------------------
# Convex collision solid helpers (Blender Z-up -> glTF Y-up)
# ---------------------------------------------------------------------------

def blender_to_gltf(p: Sequence[float]) -> list[float]:
    """Convert Blender Z-up (x, y, z) -> glTF/Bevy Y-up (x, z, -y), rounded to 6 decimals."""
    return [_q(p[0]), _q(p[2]), _q(-p[1])]


def solid_box_bl(
    center_bl: Sequence[float],
    half_bl: Sequence[float],
    turn_z_rad: float = 0.0,
) -> dict:
    """Create a tools/cooker readySolid box from Blender Z-up center & half-extents."""
    entry: dict = {
        "at": blender_to_gltf(center_bl),
        "half": [_q(half_bl[0]), _q(half_bl[2]), _q(half_bl[1])],
    }
    if abs(turn_z_rad) > 1e-6:
        entry["turn"] = [0.0, _q(math.sin(0.5 * turn_z_rad)), 0.0, _q(math.cos(0.5 * turn_z_rad))]
    return {"box": entry}


def solid_minmax_bl(
    min_pt: Sequence[float],
    max_pt: Sequence[float],
    turn_z_rad: float = 0.0,
) -> dict:
    """Create a tools/cooker readySolid box from Blender Z-up min/max corners."""
    c = (0.5 * (min_pt[0] + max_pt[0]), 0.5 * (min_pt[1] + max_pt[1]), 0.5 * (min_pt[2] + max_pt[2]))
    h = (0.5 * abs(max_pt[0] - min_pt[0]), 0.5 * abs(max_pt[1] - min_pt[1]), 0.5 * abs(max_pt[2] - min_pt[2]))
    return solid_box_bl(c, h, turn_z_rad=turn_z_rad)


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


# ---------------------------------------------------------------------------
# Deterministic GLB export + cooker recipe / solids emission
# ---------------------------------------------------------------------------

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
    """Build LOD0/LOD1/LOD2 in fresh Blender scene, validate, export GLB + recipe + solids JSON."""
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
            bmesh.ops.triangulate(bm, faces=bm.faces, quad_method="FIXED", ngon_method="BEAUTY")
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

    if abs(bbox_min.z) > 0.005:
        raise ValueError(f"{prop_name}: expected min_y == 0.0 m (Blender min_z={bbox_min.z:.5f} m)")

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
        "solids": f"{prop_name}.solids.json",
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
            "solids": f"{prop_name}.solids.json",
            "surfaces": {
                "from": rel_from_recipes,
                "link": surfaces_link,
            },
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
