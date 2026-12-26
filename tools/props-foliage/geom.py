"""Deterministic headless Blender (bpy 5.3.1) geometry & organic/masonry helpers for tools/props-foliage.

Conventions:
- Authoring space: Blender right-handed Z-up (+Z up, -Y forward, +X right), metres, ground at z = 0.
- Export space (glTF, Y-up): right-handed Y-up (+Y up, -Z forward, +X right), ground at y = 0.
  Exact mapping: Blender (x, y, z) -> glTF (x, z, -y) (det = +1, preserves CCW winding).
- Every solid component is built as a closed, watertight, manifold, beveled volume with thickness >= 12 mm.
- Masonry rubble stones and wind-sheared foliage pads use half-space plane cleavage (`bisect_plane` +
  `contextual_create`) + beveling — ZERO smooth egg-blobs or lollipop spheres.
- Materials strictly reference shared names from assets/surfaces/*.surface.json with ZERO embedded textures.
"""

from __future__ import annotations

import json
import math
import random
import struct
from dataclasses import dataclass, field
from pathlib import Path
from typing import Iterable, Sequence

import bmesh
import bpy
import numpy as np
from mathutils import Euler, Matrix, Vector

SURFACE_REPEAT_M: dict[str, float] = {
    "canvas": 0.27,
    "copper": 2.20,
    "deck": 1.50,
    "iron": 1.00,
    "painted": 1.60,
    "rope": 0.268,
    "spar": 1.20,
    "tarred": 1.60,
}

# Shared surface material specs (preview BSDF colors + baseColorFactor tints preserved by tools/cooker).
# ZERO embedded image textures.
MATERIAL_SPECS: dict[str, dict[str, object]] = {
    "surface:deck": {"base": (0.48, 0.43, 0.37, 1.0), "rough": 0.80, "metal": 0.0},
    "surface:spar": {"base": (0.34, 0.23, 0.14, 1.0), "rough": 0.68, "metal": 0.0},
    "surface:tarred": {"base": (0.12, 0.11, 0.10, 1.0), "rough": 0.72, "metal": 0.0},
    "surface:iron": {"base": (0.16, 0.15, 0.14, 1.0), "rough": 0.52, "metal": 0.82},
    "surface:copper": {"base": (0.48, 0.31, 0.18, 1.0), "rough": 0.42, "metal": 0.85},
    "surface:rope": {"base": (0.58, 0.48, 0.33, 1.0), "rough": 0.88, "metal": 0.0},
    "surface:canvas": {"base": (0.78, 0.73, 0.63, 1.0), "rough": 0.85, "metal": 0.0},
    # Tinted variants of assets/surfaces/painted.surface.json for northern masonry, foliage & painted signs:
    "surface:painted/granite": {"base": (0.42, 0.41, 0.39, 1.0), "rough": 0.86, "metal": 0.0},
    "surface:painted/slate": {"base": (0.26, 0.29, 0.32, 1.0), "rough": 0.82, "metal": 0.0},
    "surface:painted/lichen_rock": {"base": (0.46, 0.45, 0.37, 1.0), "rough": 0.88, "metal": 0.0},
    "surface:painted/pine_needle": {"base": (0.13, 0.22, 0.14, 1.0), "rough": 0.84, "metal": 0.0},
    "surface:painted/pine_crown": {"base": (0.20, 0.30, 0.17, 1.0), "rough": 0.82, "metal": 0.0},
    "surface:painted/gorse_green": {"base": (0.16, 0.24, 0.12, 1.0), "rough": 0.86, "metal": 0.0},
    "surface:painted/gorse_bloom": {"base": (0.62, 0.48, 0.10, 1.0), "rough": 0.78, "metal": 0.0},
    "surface:painted/sign_cream": {"base": (0.68, 0.65, 0.57, 1.0), "rough": 0.76, "metal": 0.0},
}


def surface_base_name(mat_name: str) -> str:
    if not mat_name.startswith("surface:"):
        raise ValueError(f"Material {mat_name!r} must start with 'surface:'")
    base = mat_name[len("surface:") :].split("/", 1)[0]
    if base not in SURFACE_REPEAT_M:
        raise ValueError(f"Unknown shared surface {base!r} in {mat_name!r}")
    return base


def get_or_create_material(mat_name: str) -> bpy.types.Material:
    surface_base_name(mat_name)
    mat = bpy.data.materials.get(mat_name)
    if mat is not None:
        return mat
    spec = MATERIAL_SPECS[mat_name]
    mat = bpy.data.materials.new(name=mat_name)
    mat.use_nodes = True
    nt = mat.node_tree
    nt.nodes.clear()
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    bsdf.inputs["Base Color"].default_value = spec["base"]
    bsdf.inputs["Roughness"].default_value = spec["rough"]
    bsdf.inputs["Metallic"].default_value = spec["metal"]
    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])
    return mat


def reset_scene() -> None:
    bpy.ops.wm.read_factory_settings(use_empty=True)
    for coll in (bpy.data.objects, bpy.data.meshes, bpy.data.materials, bpy.data.cameras, bpy.data.lights):
        for item in list(coll):
            coll.remove(item)


def blender_to_gltf_pt(p: Sequence[float]) -> list[float]:
    return [round(float(p[0]), 6), round(float(p[2]), 6), round(float(-p[1]), 6)]


def box_collider_blender(
    min_pt: Sequence[float], max_pt: Sequence[float], turn_z_rad: float = 0.0
) -> dict[str, object]:
    cx = 0.5 * (min_pt[0] + max_pt[0])
    cy = 0.5 * (min_pt[1] + max_pt[1])
    cz = 0.5 * (min_pt[2] + max_pt[2])
    hx = 0.5 * abs(max_pt[0] - min_pt[0])
    hy = 0.5 * abs(max_pt[1] - min_pt[1])
    hz = 0.5 * abs(max_pt[2] - min_pt[2])
    entry: dict[str, object] = {
        "at": blender_to_gltf_pt((cx, cy, cz)),
        "half": [round(float(hx), 6), round(float(hz), 6), round(float(hy), 6)],
    }
    if abs(turn_z_rad) > 1e-6:
        entry["turn"] = [0.0, round(math.sin(0.5 * turn_z_rad), 6), 0.0, round(math.cos(0.5 * turn_z_rad), 6)]
    return {"box": entry}


def hull_collider_blender(points: Sequence[Sequence[float]]) -> dict[str, object]:
    return {"hull": [blender_to_gltf_pt(p) for p in points]}


def _orthonormal_frame(axis: Vector, up_hint: Vector = Vector((0.0, 0.0, 1.0))) -> tuple[Vector, Vector, Vector]:
    w = axis.normalized()
    if abs(w.dot(up_hint)) > 0.95:
        up_hint = Vector((1.0, 0.0, 0.0))
    u = up_hint.cross(w).normalized()
    v = w.cross(u).normalized()
    return u, v, w


@dataclass
class SolidCollector:
    """Accumulates verified watertight triangulated bmesh pieces into one multi-material Blender mesh."""

    name: str
    seed: int = 1
    _rng: random.Random = field(init=False)
    _materials: list[str] = field(default_factory=list)
    _mat_index: dict[str, int] = field(default_factory=dict)
    _bm: bmesh.types.BMesh = field(init=False)
    _uv0: object = field(init=False)
    _uv1: object = field(init=False)

    def __post_init__(self) -> None:
        self._rng = random.Random(self.seed)
        self._bm = bmesh.new()
        self._uv0 = self._bm.loops.layers.uv.new("UVMap")
        self._uv1 = self._bm.loops.layers.uv.new("UVMap_Look")

    def _mat_slot(self, mat_name: str) -> int:
        surface_base_name(mat_name)
        idx = self._mat_index.get(mat_name)
        if idx is None:
            idx = len(self._materials)
            self._materials.append(mat_name)
            self._mat_index[mat_name] = idx
        return idx

    def _next_board_id(self, board_id: float | None) -> float:
        return float(board_id) if board_id is not None else round(0.05 + 0.9 * self._rng.random(), 4)

    def _absorb(
        self,
        sub: bmesh.types.BMesh,
        mat_name: str,
        wear: float = 0.5,
        board_id: float | None = None,
        uv_mode: str = "box",
        uv_origin: Vector | None = None,
        uv_axes: tuple[Vector, Vector, Vector] | None = None,
        smooth: bool = False,
    ) -> list[tuple[float, float, float]]:
        bmesh.ops.recalc_face_normals(sub, faces=list(sub.faces))
        bad_edges = [e for e in sub.edges if len(e.link_faces) != 2]
        if bad_edges:
            sub.free()
            raise RuntimeError(f"{self.name}: non-watertight piece ({len(bad_edges)} bad edges)")

        def _q(val: float) -> float:
            r = round(float(val), 6)
            return 0.0 if r == 0.0 else r

        sub.verts.index_update()
        old_coords = [(_q(v.co.x), _q(v.co.y), _q(v.co.z)) for v in sub.verts]
        v_order = sorted(range(len(old_coords)), key=lambda i: (old_coords[i], i))
        old_to_new = [0] * len(v_order)
        for new_i, old_i in enumerate(v_order):
            old_to_new[old_i] = new_i

        canon_faces: list[tuple[int, ...]] = []
        for f in sub.faces:
            ring = [old_to_new[v.index] for v in f.verts]
            kmin = min(range(len(ring)), key=ring.__getitem__)
            canon_faces.append(tuple(ring[kmin:] + ring[:kmin]))
        canon_faces.sort()
        sub.free()

        sub = bmesh.new()
        ordered_coords = [old_coords[old_i] for old_i in v_order]
        new_verts = [sub.verts.new(pt) for pt in ordered_coords]
        for ring in canon_faces:
            sub.faces.new([new_verts[i] for i in ring])
        sub.verts.index_update()

        bmesh.ops.triangulate(sub, faces=list(sub.faces), quad_method="FIXED", ngon_method="BEAUTY")
        bmesh.ops.recalc_face_normals(sub, faces=list(sub.faces))

        vol6 = 0.0
        for f in sub.faces:
            v0, v1, v2 = (v.co for v in f.verts)
            vol6 += v0.dot(v1.cross(v2))
        if vol6 < 0.0:
            bmesh.ops.reverse_faces(sub, faces=list(sub.faces))
            sub.normal_update()

        mat_idx = self._mat_slot(mat_name)
        repeat = SURFACE_REPEAT_M[surface_base_name(mat_name)]
        inv_rep = 1.0 / repeat
        bid = self._next_board_id(board_id)
        wear_clamped = max(0.0, min(1.0, float(wear)))
        origin = uv_origin if uv_origin is not None else Vector((0.0, 0.0, 0.0))

        v_map: list[bmesh.types.BMVert] = [self._bm.verts.new(pt) for pt in ordered_coords]
        sub.verts.index_update()

        tri_list: list[tuple[tuple[int, int, int], Vector]] = []
        for f in sub.faces:
            ring = [v.index for v in f.verts]
            kmin = min(range(3), key=ring.__getitem__)
            tri_list.append(((ring[kmin], ring[(kmin + 1) % 3], ring[(kmin + 2) % 3]), f.normal.copy()))
        tri_list.sort(key=lambda item: item[0])

        for (i0, i1, i2), n in tri_list:
            nf = self._bm.faces.new((v_map[i0], v_map[i1], v_map[i2]))
            nf.material_index = mat_idx
            nf.smooth = smooth
            an = (abs(n.x), abs(n.y), abs(n.z))
            for loop in nf.loops:
                p = loop.vert.co - origin
                if uv_mode == "local" and uv_axes is not None:
                    ax, ay, az = uv_axes
                    lx, ly, lz = p.dot(ax), p.dot(ay), p.dot(az)
                    ln = (abs(n.dot(ax)), abs(n.dot(ay)), abs(n.dot(az)))
                    if ln[2] >= ln[0] and ln[2] >= ln[1]:
                        u_co, v_co = lx * inv_rep, ly * inv_rep
                    elif ln[1] >= ln[0]:
                        u_co, v_co = lx * inv_rep, lz * inv_rep
                    else:
                        u_co, v_co = ly * inv_rep, lz * inv_rep
                else:
                    if an[2] >= an[0] and an[2] >= an[1]:
                        u_co, v_co = p.x * inv_rep, p.y * inv_rep
                    elif an[1] >= an[0]:
                        u_co, v_co = p.x * inv_rep, p.z * inv_rep
                    else:
                        u_co, v_co = p.y * inv_rep, p.z * inv_rep
                loop[self._uv0].uv = (u_co, v_co)
                loop[self._uv1].uv = (bid, wear_clamped)

        sub.free()
        return ordered_coords

    def add_cleaved_volume(
        self,
        center: Sequence[float],
        extents: Sequence[float],
        mat: str,
        seed: int,
        rot_euler: Sequence[float] = (0.0, 0.0, 0.0),
        n_cleave: int = 9,
        flat_base_z: float | None = None,
        bevel: float = 0.012,
        bevel_segs: int = 1,
        wear: float = 0.72,
    ) -> list[tuple[float, float, float]]:
        """Build a faceted, beveled, watertight polyhedral rock or wind-sheared foliage pad via half-space cuts."""
        rng = random.Random(seed)
        rx, ry, rz = (max(0.05, 0.5 * float(e)) for e in extents)
        sub = bmesh.new()
        bmesh.ops.create_cube(sub, size=2.0)
        bmesh.ops.scale(sub, vec=(rx * 1.18, ry * 1.18, rz * 1.18), verts=list(sub.verts))

        planes: list[tuple[Vector, Vector]] = [
            (Vector((0.0, 0.0, rz * rng.uniform(0.84, 1.0))), Vector((rng.uniform(-0.14, 0.14), rng.uniform(-0.14, 0.14), 1.0)).normalized()),
            (Vector((0.0, 0.0, -rz * rng.uniform(0.82, 0.98))), Vector((rng.uniform(-0.10, 0.10), rng.uniform(-0.10, 0.10), -1.0)).normalized()),
        ]
        n_side = max(5, n_cleave // 2)
        for k in range(n_side):
            ang = (2.0 * math.pi * k) / n_side + rng.uniform(-0.24, 0.24)
            tilt = rng.uniform(-0.24, 0.34)
            nrm = Vector((math.cos(ang) * math.cos(tilt), math.sin(ang) * math.cos(tilt), math.sin(tilt))).normalized()
            supp = math.sqrt((rx * nrm.x) ** 2 + (ry * nrm.y) ** 2 + (rz * nrm.z) ** 2) * rng.uniform(0.80, 0.96)
            planes.append((nrm * supp, nrm))

        n_upper = max(3, n_cleave - n_side)
        for k in range(n_upper):
            ang = (2.0 * math.pi * k) / n_upper + rng.uniform(0.12, 0.52)
            elev = rng.uniform(0.42, 0.92)
            nrm = Vector((math.cos(ang) * math.cos(elev), math.sin(ang) * math.cos(elev), math.sin(elev))).normalized()
            supp = math.sqrt((rx * nrm.x) ** 2 + (ry * nrm.y) ** 2 + (rz * nrm.z) ** 2) * rng.uniform(0.76, 0.94)
            planes.append((nrm * supp, nrm))

        def _bisect_and_cap(plane_co: Vector, plane_no: Vector) -> None:
            geom = list(sub.verts) + list(sub.edges) + list(sub.faces)
            if not geom:
                return
            ret = bmesh.ops.bisect_plane(sub, geom=geom, plane_co=plane_co, plane_no=plane_no, clear_outer=True, clear_inner=False)
            cut_edges = [g for g in ret["geom_cut"] if isinstance(g, bmesh.types.BMEdge)]
            if cut_edges:
                bmesh.ops.contextual_create(sub, geom=cut_edges)

        for pt, nrm in planes:
            _bisect_and_cap(pt, nrm)

        bmesh.ops.remove_doubles(sub, verts=list(sub.verts), dist=max(0.006, 0.015 * min(rx, ry, rz)))
        bmesh.ops.dissolve_degenerate(sub, edges=list(sub.edges), dist=0.003)
        bmesh.ops.recalc_face_normals(sub, faces=list(sub.faces))

        xf = Matrix.Translation(Vector(center)) @ Euler(rot_euler, "XYZ").to_matrix().to_4x4()
        bmesh.ops.transform(sub, matrix=xf, verts=list(sub.verts))

        if flat_base_z is not None:
            min_z = min(v.co.z for v in sub.verts)
            max_z = max(v.co.z for v in sub.verts)
            if min_z < flat_base_z < max_z - 0.04:
                _bisect_and_cap(Vector((0.0, 0.0, flat_base_z)), Vector((0.0, 0.0, -1.0)))
                bmesh.ops.remove_doubles(sub, verts=list(sub.verts), dist=0.005)
                bmesh.ops.dissolve_degenerate(sub, edges=list(sub.edges), dist=0.003)

        if bevel > 1e-4 and bevel_segs > 0:
            bmesh.ops.bevel(
                sub, geom=list(sub.edges), offset=float(bevel), offset_type="OFFSET",
                segments=bevel_segs, profile=0.5, affect="EDGES", clamp_overlap=True,
            )
            bmesh.ops.remove_doubles(sub, verts=list(sub.verts), dist=0.001)

        return self._absorb(sub, mat, wear=wear, uv_mode="box", smooth=False)

    def add_box(
        self,
        center: Sequence[float],
        size: Sequence[float],
        mat: str,
        rot_euler: Sequence[float] = (0.0, 0.0, 0.0),
        bevel: float = 0.008,
        bevel_segs: int = 1,
        wear: float = 0.5,
        board_id: float | None = None,
    ) -> list[tuple[float, float, float]]:
        sx, sy, sz = (max(0.012, float(s)) for s in size)
        sub = bmesh.new()
        bmesh.ops.create_cube(sub, size=1.0)
        bmesh.ops.scale(sub, vec=(sx, sy, sz), verts=list(sub.verts))
        b_off = min(bevel, 0.35 * min(sx, sy, sz))
        if b_off > 1e-4 and bevel_segs > 0:
            bmesh.ops.bevel(
                sub, geom=list(sub.edges), offset=b_off, offset_type="OFFSET",
                segments=bevel_segs, profile=0.5, affect="EDGES", clamp_overlap=True,
            )
        rot_m = Euler(rot_euler, "XYZ").to_matrix().to_4x4()
        bmesh.ops.transform(sub, matrix=Matrix.Translation(Vector(center)) @ rot_m, verts=list(sub.verts))
        ax = (rot_m.to_3x3() @ Vector((1, 0, 0)), rot_m.to_3x3() @ Vector((0, 1, 0)), rot_m.to_3x3() @ Vector((0, 0, 1)))
        return self._absorb(sub, mat, wear=wear, board_id=board_id, uv_mode="local", uv_origin=Vector(center), uv_axes=ax)

    def add_beam(
        self,
        p0: Sequence[float],
        p1: Sequence[float],
        width: float,
        thickness: float,
        mat: str,
        up_hint: Sequence[float] = (0.0, 0.0, 1.0),
        bevel: float = 0.006,
        bevel_segs: int = 1,
        wear: float = 0.5,
        board_id: float | None = None,
    ) -> list[tuple[float, float, float]]:
        a, b = Vector(p0), Vector(p1)
        delta = b - a
        length = delta.length
        if length < 0.012:
            return []
        w, t = max(0.012, float(width)), max(0.012, float(thickness))
        u, v, ax = _orthonormal_frame(delta, Vector(up_hint))
        sub = bmesh.new()
        bmesh.ops.create_cube(sub, size=1.0)
        bmesh.ops.scale(sub, vec=(w, t, length), verts=list(sub.verts))
        b_off = min(bevel, 0.32 * min(w, t, length))
        if b_off > 1e-4 and bevel_segs > 0:
            bmesh.ops.bevel(
                sub, geom=list(sub.edges), offset=b_off, offset_type="OFFSET",
                segments=bevel_segs, profile=0.5, affect="EDGES", clamp_overlap=True,
            )
        basis = Matrix((
            (u.x, v.x, ax.x, 0.0),
            (u.y, v.y, ax.y, 0.0),
            (u.z, v.z, ax.z, 0.0),
            (0.0, 0.0, 0.0, 1.0),
        ))
        mid = 0.5 * (a + b)
        bmesh.ops.transform(sub, matrix=Matrix.Translation(mid) @ basis, verts=list(sub.verts))
        return self._absorb(sub, mat, wear=wear, board_id=board_id, uv_mode="local", uv_origin=mid, uv_axes=(u, v, ax))

    def add_tapered_prism(
        self,
        bot_xy: Sequence[tuple[float, float]],
        top_xy: Sequence[tuple[float, float]],
        z0: float,
        z1: float,
        mat: str,
        bevel: float = 0.008,
        bevel_segs: int = 1,
        wear: float = 0.65,
    ) -> list[tuple[float, float, float]]:
        """Build a battered/tapered watertight prism between `bot_xy` at z0 and `top_xy` at z1."""
        assert len(bot_xy) == len(top_xy) and len(bot_xy) >= 3 and (z1 - z0) >= 0.012
        n = len(bot_xy)
        sub = bmesh.new()
        bot = [sub.verts.new((float(x), float(y), float(z0))) for x, y in bot_xy]
        top = [sub.verts.new((float(x), float(y), float(z1))) for x, y in top_xy]
        for i in range(n):
            j = (i + 1) % n
            sub.faces.new((bot[i], bot[j], top[j], top[i]))
        sub.faces.new(list(reversed(bot)))
        sub.faces.new(top)
        b_off = min(bevel, 0.25 * (z1 - z0))
        if b_off > 1e-4 and bevel_segs > 0:
            bmesh.ops.bevel(
                sub, geom=list(sub.edges), offset=b_off, offset_type="OFFSET",
                segments=bevel_segs, profile=0.5, affect="EDGES", clamp_overlap=True,
            )
        return self._absorb(sub, mat, wear=wear, uv_mode="box")

    def add_lathe(
        self,
        origin: Sequence[float],
        axis: Sequence[float],
        profile_zr: Sequence[tuple[float, float]],
        sides: int,
        mat: str,
        wear: float = 0.5,
        board_id: float | None = None,
        phase_rad: float = 0.0,
    ) -> list[tuple[float, float, float]]:
        assert len(profile_zr) >= 2 and sides >= 3
        o = Vector(origin)
        u, v, w = _orthonormal_frame(Vector(axis))
        sub = bmesh.new()
        rings = [
            [
                sub.verts.new(o + w * float(z_val) + (u * math.cos(phase_rad + 2.0 * math.pi * k / sides) + v * math.sin(phase_rad + 2.0 * math.pi * k / sides)) * max(0.004, float(r_val)))
                for k in range(sides)
            ]
            for z_val, r_val in profile_zr
        ]
        for r0, r1 in zip(rings[:-1], rings[1:]):
            for k in range(sides):
                kn = (k + 1) % sides
                sub.faces.new((r0[k], r0[kn], r1[kn], r1[k]))
        p_bot = sub.verts.new(o + w * float(profile_zr[0][0]))
        p_top = sub.verts.new(o + w * float(profile_zr[-1][0]))
        for k in range(sides):
            kn = (k + 1) % sides
            sub.faces.new((p_bot, rings[0][kn], rings[0][k]))
            sub.faces.new((p_top, rings[-1][k], rings[-1][kn]))
        return self._absorb(sub, mat, wear=wear, board_id=board_id, uv_mode="local", uv_origin=o, uv_axes=(u, v, w), smooth=(sides >= 8))

    def add_cylinder(
        self,
        p0: Sequence[float],
        p1: Sequence[float],
        r0: float,
        r1: float,
        sides: int,
        mat: str,
        cap_bevel: float = 0.004,
        wear: float = 0.5,
        board_id: float | None = None,
    ) -> list[tuple[float, float, float]]:
        a, b = Vector(p0), Vector(p1)
        length = (b - a).length
        if length < 0.012:
            return []
        r0, r1 = max(0.006, float(r0)), max(0.006, float(r1))
        cb = min(cap_bevel, 0.25 * length, 0.35 * min(r0, r1))
        prof = (
            [(0.0, max(0.004, r0 - cb)), (cb, r0), (length - cb, r1), (length, max(0.004, r1 - cb))]
            if cb > 1e-4
            else [(0.0, r0), (length, r1)]
        )
        return self.add_lathe(a, b - a, prof, sides=sides, mat=mat, wear=wear, board_id=board_id)

    def add_tube(
        self,
        points: Sequence[Sequence[float]],
        radii: float | Sequence[float],
        sides: int,
        mat: str,
        closed_loop: bool = False,
        cap_bevel: float = 0.003,
        flute_amp: float = 0.0,
        flute_freq: int = 5,
        wear: float = 0.5,
        board_id: float | None = None,
        smooth: bool | None = None,
    ) -> list[tuple[float, float, float]]:
        pts = [Vector(p) for p in points]
        n = len(pts)
        assert n >= (3 if closed_loop else 2) and sides >= 3
        r_list = [max(0.006, float(radii))] * n if isinstance(radii, (int, float)) else [max(0.006, float(r)) for r in radii]

        tans: list[Vector] = []
        for i in range(n):
            d = pts[(i + 1) % n] - pts[(i - 1) % n] if closed_loop else (pts[1] - pts[0] if i == 0 else (pts[-1] - pts[-2] if i == n - 1 else pts[i + 1] - pts[i - 1]))
            tans.append(d.normalized() if d.length > 1e-9 else Vector((0.0, 0.0, 1.0)))

        u0, v0, _ = _orthonormal_frame(tans[0])
        frames: list[tuple[Vector, Vector]] = [(u0, v0)]
        for i in range(1, n):
            u_i = tans[i - 1].rotation_difference(tans[i]) @ frames[-1][0]
            u_i = (u_i - tans[i] * u_i.dot(tans[i])).normalized()
            frames.append((u_i, tans[i].cross(u_i).normalized()))

        sub = bmesh.new()
        rings: list[list[bmesh.types.BMVert]] = []

        def make_ring(center: Vector, ui: Vector, vi: Vector, r: float, phase: float) -> list[bmesh.types.BMVert]:
            return [
                sub.verts.new(center + (ui * math.cos(2.0 * math.pi * k / sides) + vi * math.sin(2.0 * math.pi * k / sides)) * max(0.004, r * (1.0 + flute_amp * math.sin(flute_freq * 2.0 * math.pi * k / sides + phase) if flute_amp > 0 else 1.0)))
                for k in range(sides)
            ]

        if not closed_loop and cap_bevel > 1e-4:
            cb0 = min(cap_bevel, 0.35 * r_list[0])
            rings.append(make_ring(pts[0] - tans[0] * cb0, frames[0][0], frames[0][1], max(0.004, r_list[0] - cb0), 0.0))
        for i in range(n):
            rings.append(make_ring(pts[i], frames[i][0], frames[i][1], r_list[i], i * 0.4))
        if not closed_loop and cap_bevel > 1e-4:
            cb1 = min(cap_bevel, 0.35 * r_list[-1])
            rings.append(make_ring(pts[-1] + tans[-1] * cb1, frames[-1][0], frames[-1][1], max(0.004, r_list[-1] - cb1), n * 0.4))

        m = len(rings)
        for i in range(m if closed_loop else m - 1):
            r_a, r_b = rings[i], rings[(i + 1) % m]
            for k in range(sides):
                kn = (k + 1) % sides
                sub.faces.new((r_a[k], r_a[kn], r_b[kn], r_b[k]))
        if not closed_loop:
            p0 = sub.verts.new(sum((v.co for v in rings[0]), Vector()) / sides)
            p1 = sub.verts.new(sum((v.co for v in rings[-1]), Vector()) / sides)
            for k in range(sides):
                kn = (k + 1) % sides
                sub.faces.new((p0, rings[0][kn], rings[0][k]))
                sub.faces.new((p1, rings[-1][k], rings[-1][kn]))

        return self._absorb(sub, mat, wear=wear, board_id=board_id, uv_mode="box", smooth=(sides >= 6) if smooth is None else smooth)

    def add_swept_beam(
        self,
        centers: Sequence[Sequence[float]],
        width: float,
        height: float,
        mat: str,
        bevel: float = 0.006,
        wear: float = 0.65,
    ) -> list[tuple[float, float, float]]:
        """Sweep a closed beveled rectangular beam along a curved 3D path (e.g. arched bridge stringer)."""
        pts = [Vector(p) for p in centers]
        assert len(pts) >= 2
        hw, hh = 0.5 * max(0.012, float(width)), 0.5 * max(0.012, float(height))
        b = min(float(bevel), 0.28 * min(hw, hh))
        prof = (
            [(-hw + b, -hh), (hw - b, -hh), (hw, -hh + b), (hw, hh - b), (hw - b, hh), (-hw + b, hh), (-hw, hh - b), (-hw, -hh + b)]
            if b > 1e-4
            else [(-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh)]
        )
        sub = bmesh.new()
        rings = []
        for i, p in enumerate(pts):
            d = (pts[1] - pts[0]) if i == 0 else ((pts[-1] - pts[-2]) if i == len(pts) - 1 else (pts[i + 1] - pts[i - 1]))
            fwd = d.normalized()
            side = Vector((0.0, 1.0, 0.0))
            if abs(fwd.dot(side)) > 0.9:
                side = Vector((1.0, 0.0, 0.0))
            up = fwd.cross(side).normalized()
            if up.z < 0:
                up = -up
            side = up.cross(fwd).normalized()
            rings.append([sub.verts.new(p + side * px + up * pz) for px, pz in prof])
        kl = len(prof)
        for r0, r1 in zip(rings[:-1], rings[1:]):
            for k in range(kl):
                kn = (k + 1) % kl
                sub.faces.new((r0[k], r0[kn], r1[kn], r1[k]))
        p0 = sub.verts.new(sum((v.co for v in rings[0]), Vector()) / kl)
        p1 = sub.verts.new(sum((v.co for v in rings[-1]), Vector()) / kl)
        for k in range(kl):
            kn = (k + 1) % kl
            sub.faces.new((p0, rings[0][kn], rings[0][k]))
            sub.faces.new((p1, rings[-1][k], rings[-1][kn]))
        return self._absorb(sub, mat, wear=wear, uv_mode="box")

    def ground_all(self, target_z: float = 0.0) -> float:
        min_z = min(v.co.z for v in self._bm.verts)
        dz = target_z - min_z
        if abs(dz) > 1e-9:
            for v in self._bm.verts:
                v.co.z += dz
        return dz

    def finalize_object(self, collection: bpy.types.Collection) -> bpy.types.Object:
        mesh = bpy.data.meshes.new(self.name)
        self._bm.to_mesh(mesh)
        self._bm.free()
        mesh.update()
        for mat_name in self._materials:
            mesh.materials.append(get_or_create_material(mat_name))
        obj = bpy.data.objects.new(self.name, mesh)
        obj["private"] = False
        collection.objects.link(obj)
        return obj


def export_glb_deterministic(objects: Iterable[bpy.types.Object], out_path: Path) -> None:
    """Export finalized Blender mesh objects to a bit-exact deterministic Y-up glTF 2.0 binary (.glb)."""
    out_path.parent.mkdir(parents=True, exist_ok=True)
    obj_list = list(objects)

    materials_json: list[dict[str, object]] = []
    mat_name_to_idx: dict[str, int] = {}

    def register_mat(mat: bpy.types.Material) -> int:
        idx = mat_name_to_idx.get(mat.name)
        if idx is not None:
            return idx
        spec = MATERIAL_SPECS[mat.name]
        idx = len(materials_json)
        mat_name_to_idx[mat.name] = idx
        materials_json.append({
            "name": mat.name,
            "pbrMetallicRoughness": {
                "baseColorFactor": [round(float(v), 5) for v in spec["base"]],
                "metallicFactor": round(float(spec["metal"]), 5),
                "roughnessFactor": round(float(spec["rough"]), 5),
            },
        })
        return idx

    bin_buf = bytearray()
    buffer_views, accessors, meshes_json, nodes_json = [], [], [], []

    def append_buffer(arr: np.ndarray, target: int) -> int:
        raw = arr.tobytes()
        while len(bin_buf) % 4:
            bin_buf.append(0)
        off = len(bin_buf)
        bin_buf.extend(raw)
        while len(bin_buf) % 4:
            bin_buf.append(0)
        bv = len(buffer_views)
        buffer_views.append({"buffer": 0, "byteOffset": off, "byteLength": len(raw), "target": target})
        return bv

    def _f32(v: float) -> float:
        r = float(np.float32(round(float(v), 6)))
        return 0.0 if r == 0.0 else r

    for obj in obj_list:
        mesh: bpy.types.Mesh = obj.data
        mesh.calc_loop_triangles()
        cn = mesh.corner_normals
        uv0_data = mesh.uv_layers["UVMap"].data
        uv1_data = mesh.uv_layers["UVMap_Look"].data
        verts = mesh.vertices

        by_mat: dict[int, list[bpy.types.MeshLoopTriangle]] = {}
        for lt in mesh.loop_triangles:
            by_mat.setdefault(lt.material_index, []).append(lt)

        primitives_json = []
        for local_mi in sorted(by_mat):
            mat_idx = register_mat(mesh.materials[local_mi])
            vert_dedup: dict[tuple[float, ...], int] = {}
            pos_rows, nrm_rows, uv0_rows, uv1_rows, tri_indices = [], [], [], [], []
            for lt in by_mat[local_mi]:
                for li, vi in zip(lt.loops, lt.vertices):
                    co = verts[vi].co
                    nv = cn[li].vector
                    nlen = nv.length
                    if nlen > 1e-9:
                        nv = nv / nlen
                    px, py, pz = _f32(co.x), _f32(co.z), _f32(-co.y)
                    nx, ny, nz = _f32(nv.x), _f32(nv.z), _f32(-nv.y)
                    u0, v0 = _f32(uv0_data[li].uv.x), _f32(1.0 - uv0_data[li].uv.y)
                    u1, v1 = _f32(uv1_data[li].uv.x), _f32(1.0 - uv1_data[li].uv.y)
                    key = (px, py, pz, nx, ny, nz, u0, v0, u1, v1)
                    idx = vert_dedup.get(key)
                    if idx is None:
                        idx = len(pos_rows)
                        vert_dedup[key] = idx
                        pos_rows.append((px, py, pz))
                        nrm_rows.append((nx, ny, nz))
                        uv0_rows.append((u0, v0))
                        uv1_rows.append((u1, v1))
                    tri_indices.append(idx)

            pos_a = np.array(pos_rows, dtype="<f4")
            nrm_a = np.array(nrm_rows, dtype="<f4")
            uv0_a = np.array(uv0_rows, dtype="<f4")
            uv1_a = np.array(uv1_rows, dtype="<f4")
            use_u16 = len(pos_rows) < 65535
            idx_a = np.array(tri_indices, dtype="<u2" if use_u16 else "<u4")

            bv_p, bv_n, bv_u0, bv_u1, bv_i = (
                append_buffer(pos_a, 34962),
                append_buffer(nrm_a, 34962),
                append_buffer(uv0_a, 34962),
                append_buffer(uv1_a, 34962),
                append_buffer(idx_a, 34963),
            )
            acc_p = len(accessors)
            accessors.append({"bufferView": bv_p, "componentType": 5126, "count": len(pos_rows), "type": "VEC3", "min": [float(x) for x in pos_a.min(axis=0)], "max": [float(x) for x in pos_a.max(axis=0)]})
            acc_n = len(accessors)
            accessors.append({"bufferView": bv_n, "componentType": 5126, "count": len(nrm_rows), "type": "VEC3"})
            acc_u0 = len(accessors)
            accessors.append({"bufferView": bv_u0, "componentType": 5126, "count": len(uv0_rows), "type": "VEC2"})
            acc_u1 = len(accessors)
            accessors.append({"bufferView": bv_u1, "componentType": 5126, "count": len(uv1_rows), "type": "VEC2"})
            acc_i = len(accessors)
            accessors.append({"bufferView": bv_i, "componentType": 5123 if use_u16 else 5125, "count": len(tri_indices), "type": "SCALAR"})
            primitives_json.append({"attributes": {"POSITION": acc_p, "NORMAL": acc_n, "TEXCOORD_0": acc_u0, "TEXCOORD_1": acc_u1}, "indices": acc_i, "material": mat_idx, "mode": 4})

        mesh_idx = len(meshes_json)
        meshes_json.append({"name": mesh.name, "primitives": primitives_json})
        nodes_json.append({"name": obj.name, "mesh": mesh_idx, "extras": {"private": False}})

    gltf_doc = {
        "asset": {"version": "2.0", "generator": f"Game-engine tools/props-foliage (bpy {bpy.app.version_string})", "copyright": "Original procedural model (tools/props-foliage)"},
        "scene": 0,
        "scenes": [{"name": "Scene", "nodes": list(range(len(nodes_json)))}],
        "nodes": nodes_json,
        "meshes": meshes_json,
        "materials": materials_json,
        "buffers": [{"byteLength": len(bin_buf)}],
        "bufferViews": buffer_views,
        "accessors": accessors,
    }
    j_bytes = json.dumps(gltf_doc, separators=(",", ":")).encode("utf-8")
    j_bytes += b" " * ((4 - (len(j_bytes) % 4)) % 4)
    b_bytes = bytes(bin_buf) + b"\x00" * ((4 - (len(bin_buf) % 4)) % 4)
    total_len = 12 + 8 + len(j_bytes) + 8 + len(b_bytes)
    glb = bytearray(struct.pack("<III", 0x46546C67, 2, total_len))
    glb += struct.pack("<II", len(j_bytes), 0x4E4F534A) + j_bytes
    glb += struct.pack("<II", len(b_bytes), 0x004E4942) + b_bytes
    out_path.write_bytes(bytes(glb))


def write_json_deterministic(path: Path, payload: object) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(payload, indent=2, sort_keys=False) + "\n", encoding="utf-8")
