"""Deterministic headless Blender (bpy 5.3.1) geometry & material helpers for tools/props-land.

Conventions:
- Authoring space: Blender right-handed Z-up (+Z up, -Y forward, +X right), metres, ground at z = 0.
- Export space (glTF, export_yup=True): right-handed Y-up (+Y up, -Z forward, +X right), ground at y = 0.
  Exact mapping: Blender (x, y, z) -> glTF (x, z, -y).
- Every solid component is built as a closed, watertight, manifold, beveled volume with thickness >= 12 mm,
  triangulated cleanly before merging into a LOD mesh.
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

# Surface repeat sizes (in metres) copied from assets/surfaces/*.surface.json for world-scale UV mapping.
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

# Preview Principled BSDF colors/roughness/metallic used ONLY for Blender Cycles renders
# (and preserved as baseColorFactor tints on `surface:painted/<variant>` by tools/cooker).
# ZERO image textures are attached.
MATERIAL_SPECS: dict[str, dict[str, object]] = {
    "surface:deck": {"base": (0.46, 0.41, 0.35, 1.0), "rough": 0.78, "metal": 0.0},
    "surface:spar": {"base": (0.36, 0.24, 0.14, 1.0), "rough": 0.62, "metal": 0.0},
    "surface:tarred": {"base": (0.11, 0.10, 0.09, 1.0), "rough": 0.68, "metal": 0.0},
    "surface:iron": {"base": (0.16, 0.15, 0.14, 1.0), "rough": 0.52, "metal": 0.82},
    "surface:copper": {"base": (0.48, 0.31, 0.18, 1.0), "rough": 0.42, "metal": 0.85},
    "surface:rope": {"base": (0.58, 0.48, 0.32, 1.0), "rough": 0.88, "metal": 0.0},
    "surface:canvas": {"base": (0.78, 0.73, 0.63, 1.0), "rough": 0.85, "metal": 0.0},
    # Tinted variants of the shared `painted` surface (valid per assets/surfaces/README.md):
    "surface:painted/stone": {"base": (0.58, 0.56, 0.52, 1.0), "rough": 0.86, "metal": 0.0},
    "surface:painted/mortar": {"base": (0.42, 0.40, 0.36, 1.0), "rough": 0.92, "metal": 0.0},
    "surface:painted/hull_blue": {"base": (0.20, 0.33, 0.42, 1.0), "rough": 0.66, "metal": 0.0},
    "surface:painted/hull_cream": {"base": (0.76, 0.72, 0.63, 1.0), "rough": 0.72, "metal": 0.0},
}


def surface_base_name(mat_name: str) -> str:
    if not mat_name.startswith("surface:"):
        raise ValueError(f"Material {mat_name!r} must start with 'surface:'")
    base = mat_name[len("surface:") :].split("/", 1)[0]
    if base not in SURFACE_REPEAT_M:
        raise ValueError(f"Unknown shared surface {base!r} in {mat_name!r}")
    return base


def get_or_create_material(mat_name: str) -> bpy.types.Material:
    """Create or fetch a deterministic Blender material referencing an existing shared surface."""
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
    """Clear all Blender scene data cleanly for deterministic builds."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    # Remove any default orphan data blocks.
    for coll in (bpy.data.objects, bpy.data.meshes, bpy.data.materials, bpy.data.cameras, bpy.data.lights):
        for item in list(coll):
            coll.remove(item)


def blender_to_gltf_pt(p: Sequence[float]) -> list[float]:
    """Convert Blender Z-up point (x, y, z) to glTF Y-up point (x, z, -y)."""
    return [round(float(p[0]), 6), round(float(p[2]), 6), round(float(-p[1]), 6)]


def box_collider_blender(
    min_pt: Sequence[float], max_pt: Sequence[float], turn_z_rad: float = 0.0
) -> dict[str, object]:
    """Build a cooker `solids` box entry from Blender Z-up min/max bounds."""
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
        # Rotation around Blender +Z == rotation around glTF +Y.
        s = math.sin(0.5 * turn_z_rad)
        c = math.cos(0.5 * turn_z_rad)
        entry["turn"] = [0.0, round(s, 6), 0.0, round(c, 6)]
    return {"box": entry}


def hull_collider_blender(points: Sequence[Sequence[float]]) -> dict[str, object]:
    """Build a cooker `solids` convex hull entry from Blender Z-up 3D points."""
    return {"hull": [blender_to_gltf_pt(p) for p in points]}


def _orthonormal_frame(axis: Vector, up_hint: Vector = Vector((0.0, 0.0, 1.0))) -> tuple[Vector, Vector, Vector]:
    """Return right-handed orthonormal basis (u, v, w) where w == axis.normalized()."""
    w = axis.normalized()
    if abs(w.dot(up_hint)) > 0.95:
        up_hint = Vector((1.0, 0.0, 0.0))
    u = up_hint.cross(w).normalized()
    v = w.cross(u).normalized()
    return u, v, w


@dataclass
class SolidCollector:
    """Collects verified watertight triangulated bmesh pieces into one multi-material Blender mesh."""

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
    ) -> None:
        """Verify sub-mesh is closed & outward-facing, canonicalize order, triangulate, UV-map, and append."""
        bmesh.ops.recalc_face_normals(sub, faces=list(sub.faces))
        # Ensure strictly closed manifold before triangulating.
        bad_edges = [e for e in sub.edges if len(e.link_faces) != 2]
        if bad_edges:
            sub.free()
            raise RuntimeError(f"{self.name}: non-watertight piece ({len(bad_edges)} bad edges)")

        # Canonicalize vertex & face order so bmesh.ops.bevel's C++ pointer hashing never affects triangulation.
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
        new_verts = [sub.verts.new(old_coords[old_i]) for old_i in v_order]
        for ring in canon_faces:
            sub.faces.new([new_verts[i] for i in ring])
        sub.verts.index_update()

        bmesh.ops.triangulate(sub, faces=list(sub.faces), quad_method="FIXED", ngon_method="BEAUTY")
        bmesh.ops.recalc_face_normals(sub, faces=list(sub.faces))

        # Check positive signed volume to guarantee outward winding (never inverted).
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

        # Copy vertices & faces cleanly into self._bm in canonical sorted order.
        v_map: list[bmesh.types.BMVert] = []
        for v in sub.verts:
            v_map.append(self._bm.verts.new((_q(v.co.x), _q(v.co.y), _q(v.co.z))))
        sub.verts.index_update()

        tri_list: list[tuple[tuple[int, int, int], Vector]] = []
        for f in sub.faces:
            ring = [v.index for v in f.verts]
            kmin = min(range(3), key=ring.__getitem__)
            rot_ring = (ring[kmin], ring[(kmin + 1) % 3], ring[(kmin + 2) % 3])
            tri_list.append((rot_ring, f.normal.copy()))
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
                    # Triplanar world-metre box mapping (zero distortion on any orientation).
                    if an[2] >= an[0] and an[2] >= an[1]:
                        u_co, v_co = p.x * inv_rep, p.y * inv_rep
                    elif an[1] >= an[0]:
                        u_co, v_co = p.x * inv_rep, p.z * inv_rep
                    else:
                        u_co, v_co = p.y * inv_rep, p.z * inv_rep
                loop[self._uv0].uv = (u_co, v_co)
                loop[self._uv1].uv = (bid, wear_clamped)

        sub.free()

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
    ) -> None:
        sx, sy, sz = (max(0.012, float(s)) for s in size)
        sub = bmesh.new()
        bmesh.ops.create_cube(sub, size=1.0)
        bmesh.ops.scale(sub, vec=(sx, sy, sz), verts=list(sub.verts))
        max_b = 0.35 * min(sx, sy, sz)
        b_off = min(bevel, max_b)
        if b_off > 1e-4 and bevel_segs > 0:
            bmesh.ops.bevel(
                sub,
                geom=list(sub.edges),
                offset=b_off,
                offset_type="OFFSET",
                segments=bevel_segs,
                profile=0.5,
                affect="EDGES",
                clamp_overlap=True,
            )
        rot_m = Euler(rot_euler, "XYZ").to_matrix().to_4x4()
        xf = Matrix.Translation(Vector(center)) @ rot_m
        bmesh.ops.transform(sub, matrix=xf, verts=list(sub.verts))
        ax = (rot_m.to_3x3() @ Vector((1, 0, 0)), rot_m.to_3x3() @ Vector((0, 1, 0)), rot_m.to_3x3() @ Vector((0, 0, 1)))
        self._absorb(sub, mat, wear=wear, board_id=board_id, uv_mode="local", uv_origin=Vector(center), uv_axes=ax)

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
    ) -> None:
        a, b = Vector(p0), Vector(p1)
        delta = b - a
        length = delta.length
        if length < 0.012:
            return
        w = max(0.012, float(width))
        t = max(0.012, float(thickness))
        u, v, ax = _orthonormal_frame(delta, Vector(up_hint))
        sub = bmesh.new()
        bmesh.ops.create_cube(sub, size=1.0)
        bmesh.ops.scale(sub, vec=(w, t, length), verts=list(sub.verts))
        b_off = min(bevel, 0.32 * min(w, t, length))
        if b_off > 1e-4 and bevel_segs > 0:
            bmesh.ops.bevel(
                sub,
                geom=list(sub.edges),
                offset=b_off,
                offset_type="OFFSET",
                segments=bevel_segs,
                profile=0.5,
                affect="EDGES",
                clamp_overlap=True,
            )
        basis = Matrix((
            (u.x, v.x, ax.x, 0.0),
            (u.y, v.y, ax.y, 0.0),
            (u.z, v.z, ax.z, 0.0),
            (0.0, 0.0, 0.0, 1.0),
        ))
        mid = 0.5 * (a + b)
        bmesh.ops.transform(sub, matrix=Matrix.Translation(mid) @ basis, verts=list(sub.verts))
        self._absorb(sub, mat, wear=wear, board_id=board_id, uv_mode="local", uv_origin=mid, uv_axes=(u, v, ax))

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
    ) -> None:
        """Watertight solid of revolution along `axis` from `origin`. `profile_zr` is [(z, r), ...], r > 0."""
        assert len(profile_zr) >= 2 and sides >= 3
        o = Vector(origin)
        u, v, w = _orthonormal_frame(Vector(axis))
        sub = bmesh.new()
        rings: list[list[bmesh.types.BMVert]] = []
        for z_val, r_val in profile_zr:
            r = max(0.004, float(r_val))
            ring = []
            for k in range(sides):
                ang = phase_rad + (2.0 * math.pi * k) / sides
                pt = o + w * float(z_val) + (u * math.cos(ang) + v * math.sin(ang)) * r
                ring.append(sub.verts.new(pt))
            rings.append(ring)

        for r0, r1 in zip(rings[:-1], rings[1:]):
            for k in range(sides):
                kn = (k + 1) % sides
                sub.faces.new((r0[k], r0[kn], r1[kn], r1[k]))

        # Clean pole caps so the volume is strictly closed and manifold.
        p_bot = sub.verts.new(o + w * float(profile_zr[0][0]))
        p_top = sub.verts.new(o + w * float(profile_zr[-1][0]))
        for k in range(sides):
            kn = (k + 1) % sides
            sub.faces.new((p_bot, rings[0][kn], rings[0][k]))
            sub.faces.new((p_top, rings[-1][k], rings[-1][kn]))

        self._absorb(
            sub,
            mat,
            wear=wear,
            board_id=board_id,
            uv_mode="local",
            uv_origin=o,
            uv_axes=(u, v, w),
            smooth=(sides >= 8),
        )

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
    ) -> None:
        a, b = Vector(p0), Vector(p1)
        length = (b - a).length
        if length < 0.012:
            return
        r0 = max(0.006, float(r0))
        r1 = max(0.006, float(r1))
        cb = min(cap_bevel, 0.25 * length, 0.35 * min(r0, r1))
        if cb > 1e-4:
            prof = [
                (0.0, max(0.004, r0 - cb)),
                (cb, r0),
                (length - cb, r1),
                (length, max(0.004, r1 - cb)),
            ]
        else:
            prof = [(0.0, r0), (length, r1)]
        self.add_lathe(a, b - a, prof, sides=sides, mat=mat, wear=wear, board_id=board_id)

    def add_tube(
        self,
        points: Sequence[Sequence[float]],
        radii: float | Sequence[float],
        sides: int,
        mat: str,
        closed_loop: bool = False,
        cap_bevel: float = 0.003,
        wear: float = 0.5,
        board_id: float | None = None,
    ) -> None:
        """Sweep a watertight circular tube along a 3D polyline using Bishop parallel-transport frames."""
        pts = [Vector(p) for p in points]
        n = len(pts)
        assert n >= (3 if closed_loop else 2) and sides >= 3
        r_list = [max(0.006, float(radii))] * n if isinstance(radii, (int, float)) else [max(0.006, float(r)) for r in radii]

        # Compute tangents at each sample point.
        tans: list[Vector] = []
        for i in range(n):
            if closed_loop:
                d = pts[(i + 1) % n] - pts[(i - 1) % n]
            elif i == 0:
                d = pts[1] - pts[0]
            elif i == n - 1:
                d = pts[-1] - pts[-2]
            else:
                d = pts[i + 1] - pts[i - 1]
            tans.append(d.normalized() if d.length > 1e-9 else Vector((0.0, 0.0, 1.0)))

        # Parallel-transport frame along the polyline to prevent twisting.
        u0, v0, _ = _orthonormal_frame(tans[0])
        frames: list[tuple[Vector, Vector]] = [(u0, v0)]
        for i in range(1, n):
            prev_t, curr_t = tans[i - 1], tans[i]
            prev_u, _ = frames[-1]
            rot_q = prev_t.rotation_difference(curr_t)
            u_i = (rot_q @ prev_u)
            u_i = (u_i - curr_t * u_i.dot(curr_t)).normalized()
            v_i = curr_t.cross(u_i).normalized()
            frames.append((u_i, v_i))

        # Close twist smoothly for closed loops.
        if closed_loop:
            u_end, _ = frames[-1]
            rot_q = tans[-1].rotation_difference(tans[0])
            u_back = rot_q @ u_end
            u_back = (u_back - tans[0] * u_back.dot(tans[0])).normalized()
            twist = math.atan2(u_back.dot(frames[0][1]), u_back.dot(frames[0][0]))
            for i in range(n):
                ang = -twist * (i / n)
                c, s = math.cos(ang), math.sin(ang)
                ui, vi = frames[i]
                frames[i] = (ui * c + vi * s, -ui * s + vi * c)

        sub = bmesh.new()
        rings: list[list[bmesh.types.BMVert]] = []

        def make_ring(center: Vector, ui: Vector, vi: Vector, r: float) -> list[bmesh.types.BMVert]:
            return [
                sub.verts.new(center + (ui * math.cos(2.0 * math.pi * k / sides) + vi * math.sin(2.0 * math.pi * k / sides)) * r)
                for k in range(sides)
            ]

        if not closed_loop and cap_bevel > 1e-4:
            cb0 = min(cap_bevel, 0.35 * r_list[0])
            rings.append(make_ring(pts[0] - tans[0] * cb0, frames[0][0], frames[0][1], max(0.004, r_list[0] - cb0)))

        for i in range(n):
            rings.append(make_ring(pts[i], frames[i][0], frames[i][1], r_list[i]))

        if not closed_loop and cap_bevel > 1e-4:
            cb1 = min(cap_bevel, 0.35 * r_list[-1])
            rings.append(make_ring(pts[-1] + tans[-1] * cb1, frames[-1][0], frames[-1][1], max(0.004, r_list[-1] - cb1)))

        m = len(rings)
        seg_count = m if closed_loop else m - 1
        for i in range(seg_count):
            r_a, r_b = rings[i], rings[(i + 1) % m]
            for k in range(sides):
                kn = (k + 1) % sides
                sub.faces.new((r_a[k], r_a[kn], r_b[kn], r_b[k]))

        if not closed_loop:
            c0 = sum((v.co for v in rings[0]), Vector()) / sides
            c1 = sum((v.co for v in rings[-1]), Vector()) / sides
            p0 = sub.verts.new(c0)
            p1 = sub.verts.new(c1)
            for k in range(sides):
                kn = (k + 1) % sides
                sub.faces.new((p0, rings[0][kn], rings[0][k]))
                sub.faces.new((p1, rings[-1][k], rings[-1][kn]))

        self._absorb(sub, mat, wear=wear, board_id=board_id, uv_mode="box")

    def add_swept_plank(
        self,
        frames: Sequence[tuple[Sequence[float], Sequence[float], Sequence[float], float]],
        thickness: float,
        mat: str,
        bevel: float = 0.003,
        wear: float = 0.5,
        board_id: float | None = None,
    ) -> None:
        """Sweep a closed, beveled rectangular plank along `frames = [(center, side_dir, normal_dir, width), ...]`.

        Produces an 8-edge chamfered section when `bevel > 0`, or 4-edge rectangle at low LOD, capped watertightly.
        """
        assert len(frames) >= 2
        ht = 0.5 * max(0.012, float(thickness))
        sub = bmesh.new()
        rings: list[list[bmesh.types.BMVert]] = []

        for center, side_v, norm_v, width in frames:
            c = Vector(center)
            s = Vector(side_v).normalized()
            n = Vector(norm_v).normalized()
            hw = 0.5 * max(0.012, float(width))
            b = min(float(bevel), 0.30 * min(hw, ht))
            if b > 1e-4:
                profile = [
                    (-hw + b, -ht),
                    (hw - b, -ht),
                    (hw, -ht + b),
                    (hw, ht - b),
                    (hw - b, ht),
                    (-hw + b, ht),
                    (-hw, ht - b),
                    (-hw, -ht + b),
                ]
            else:
                profile = [(-hw, -ht), (hw, -ht), (hw, ht), (-hw, ht)]
            rings.append([sub.verts.new(c + s * px + n * py) for px, py in profile])

        k_len = len(rings[0])
        for r0, r1 in zip(rings[:-1], rings[1:]):
            for k in range(k_len):
                kn = (k + 1) % k_len
                sub.faces.new((r0[k], r0[kn], r1[kn], r1[k]))

        # Cap both ends cleanly with centroid fans (watertight even on non-coplanar ends).
        c0 = sum((v.co for v in rings[0]), Vector()) / k_len
        c1 = sum((v.co for v in rings[-1]), Vector()) / k_len
        v0 = sub.verts.new(c0)
        v1 = sub.verts.new(c1)
        for k in range(k_len):
            kn = (k + 1) % k_len
            sub.faces.new((v0, rings[0][kn], rings[0][k]))
            sub.faces.new((v1, rings[-1][k], rings[-1][kn]))

        self._absorb(sub, mat, wear=wear, board_id=board_id, uv_mode="box")

    def add_prism(
        self,
        xy_loop: Sequence[tuple[float, float]],
        z0: float,
        z1: float,
        mat: str,
        bevel: float = 0.008,
        bevel_segs: int = 1,
        wear: float = 0.5,
        board_id: float | None = None,
    ) -> None:
        """Extrude a 2D convex or simple CCW polygon from z0 to z1 with beveled edges."""
        assert len(xy_loop) >= 3 and (z1 - z0) >= 0.012
        # Ensure CCW winding in XY.
        area2 = sum(
            xy_loop[i][0] * xy_loop[(i + 1) % len(xy_loop)][1]
            - xy_loop[(i + 1) % len(xy_loop)][0] * xy_loop[i][1]
            for i in range(len(xy_loop))
        )
        pts = list(xy_loop) if area2 > 0 else list(reversed(xy_loop))
        sub = bmesh.new()
        bot = [sub.verts.new((float(x), float(y), float(z0))) for x, y in pts]
        top = [sub.verts.new((float(x), float(y), float(z1))) for x, y in pts]
        n = len(pts)
        for i in range(n):
            inext = (i + 1) % n
            sub.faces.new((bot[i], bot[inext], top[inext], top[i]))
        sub.faces.new(list(reversed(bot)))
        sub.faces.new(top)
        b_off = min(bevel, 0.28 * (z1 - z0))
        if b_off > 1e-4 and bevel_segs > 0:
            bmesh.ops.bevel(
                sub,
                geom=list(sub.edges),
                offset=b_off,
                offset_type="OFFSET",
                segments=bevel_segs,
                profile=0.5,
                affect="EDGES",
                clamp_overlap=True,
            )
        self._absorb(sub, mat, wear=wear, board_id=board_id, uv_mode="box")

    def add_hollow_basin(
        self,
        outer_min: Sequence[float],
        outer_max: Sequence[float],
        wall_t: float,
        floor_t: float,
        mat: str,
        bevel: float = 0.014,
        bevel_segs: int = 2,
        inner_taper: float = 0.035,
        wear: float = 0.5,
    ) -> None:
        """Build a single-piece watertight carved stone basin (genus-0 hollow solid) with beveled rim."""
        x0, y0, z0 = (float(v) for v in outer_min)
        x1, y1, z1 = (float(v) for v in outer_max)
        # Outer 8 corners + inner top 4 corners + inner floor 4 corners = 16 vertices, 18 quad faces.
        ix0_t, ix1_t = x0 + wall_t, x1 - wall_t
        iy0_t, iy1_t = y0 + wall_t, y1 - wall_t
        ix0_b, ix1_b = ix0_t + inner_taper, ix1_t - inner_taper
        iy0_b, iy1_b = iy0_t + inner_taper, iy1_t - inner_taper
        iz_b = z0 + floor_t

        sub = bmesh.new()
        ob = [sub.verts.new(p) for p in ((x0, y0, z0), (x1, y0, z0), (x1, y1, z0), (x0, y1, z0))]
        ot = [sub.verts.new(p) for p in ((x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1))]
        it = [sub.verts.new(p) for p in ((ix0_t, iy0_t, z1), (ix1_t, iy0_t, z1), (ix1_t, iy1_t, z1), (ix0_t, iy1_t, z1))]
        ib = [sub.verts.new(p) for p in ((ix0_b, iy0_b, iz_b), (ix1_b, iy0_b, iz_b), (ix1_b, iy1_b, iz_b), (ix0_b, iy1_b, iz_b))]

        # Outer bottom & 4 outer walls.
        sub.faces.new((ob[0], ob[3], ob[2], ob[1]))
        for i in range(4):
            j = (i + 1) % 4
            sub.faces.new((ob[i], ob[j], ot[j], ot[i]))
            # Top rim (4 trapezoids).
            sub.faces.new((ot[i], ot[j], it[j], it[i]))
            # Inner walls (facing inward into cavity).
            sub.faces.new((it[i], it[j], ib[j], ib[i]))
        # Inner floor (facing +Z).
        sub.faces.new((ib[0], ib[1], ib[2], ib[3]))

        b_off = min(bevel, 0.28 * min(wall_t, floor_t))
        if b_off > 1e-4 and bevel_segs > 0:
            bmesh.ops.bevel(
                sub,
                geom=list(sub.edges),
                offset=b_off,
                offset_type="OFFSET",
                segments=bevel_segs,
                profile=0.5,
                affect="EDGES",
                clamp_overlap=True,
            )
        self._absorb(sub, mat, wear=wear, uv_mode="box")

    def finalize_object(self, collection: bpy.types.Collection) -> bpy.types.Object:
        """Convert accumulated bmesh into a Blender Mesh Object linked to `collection`."""
        mesh = bpy.data.meshes.new(self.name)
        self._bm.to_mesh(mesh)
        self._bm.free()
        mesh.update()
        for mat_name in self._materials:
            mesh.materials.append(get_or_create_material(mat_name))

        obj = bpy.data.objects.new(self.name, mesh)
        obj["private"] = False  # Marks asset public for tools/cooker (`isPublic`).
        collection.objects.link(obj)
        return obj


def export_glb_deterministic(objects: Iterable[bpy.types.Object], out_path: Path) -> None:
    """Export finalized Blender mesh objects to a bit-exact deterministic Y-up glTF 2.0 binary (.glb).

    Uses Blender's evaluated `loop_triangles`, `corner_normals`, UV layers (`UVMap`, `UVMap_Look`),
    and material definitions directly, converting Blender Z-up `(x, y, z)` to glTF Y-up `(x, z, -y)`
    with zero embedded textures and canonical vertex/index ordering independent of memory addresses.
    """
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
    buffer_views: list[dict[str, object]] = []
    accessors: list[dict[str, object]] = []
    meshes_json: list[dict[str, object]] = []
    nodes_json: list[dict[str, object]] = []

    def append_buffer(arr: np.ndarray, target: int) -> int:
        raw = arr.tobytes()
        while len(bin_buf) % 4:
            bin_buf.append(0)
        off = len(bin_buf)
        bin_buf.extend(raw)
        while len(bin_buf) % 4:
            bin_buf.append(0)
        bv_idx = len(buffer_views)
        buffer_views.append({"buffer": 0, "byteOffset": off, "byteLength": len(raw), "target": target})
        return bv_idx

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

        # Group loop triangles by local material index in deterministic order.
        by_mat: dict[int, list[bpy.types.MeshLoopTriangle]] = {}
        for lt in mesh.loop_triangles:
            by_mat.setdefault(lt.material_index, []).append(lt)

        primitives_json: list[dict[str, object]] = []
        for local_mi in sorted(by_mat):
            mat_idx = register_mat(mesh.materials[local_mi])
            vert_dedup: dict[tuple[float, ...], int] = {}
            pos_rows: list[tuple[float, float, float]] = []
            nrm_rows: list[tuple[float, float, float]] = []
            uv0_rows: list[tuple[float, float]] = []
            uv1_rows: list[tuple[float, float]] = []
            tri_indices: list[int] = []

            for lt in by_mat[local_mi]:
                for li, vi in zip(lt.loops, lt.vertices):
                    co = verts[vi].co
                    nv = cn[li].vector
                    nlen = nv.length
                    if nlen > 1e-9:
                        nv = nv / nlen
                    # Blender Z-up (x, y, z) -> glTF Y-up (x, z, -y) (det = +1, preserves CCW winding).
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

            bv_p = append_buffer(pos_a, 34962)
            bv_n = append_buffer(nrm_a, 34962)
            bv_u0 = append_buffer(uv0_a, 34962)
            bv_u1 = append_buffer(uv1_a, 34962)
            bv_i = append_buffer(idx_a, 34963)

            acc_p = len(accessors)
            accessors.append({
                "bufferView": bv_p,
                "componentType": 5126,
                "count": len(pos_rows),
                "type": "VEC3",
                "min": [float(x) for x in pos_a.min(axis=0)],
                "max": [float(x) for x in pos_a.max(axis=0)],
            })
            acc_n = len(accessors)
            accessors.append({"bufferView": bv_n, "componentType": 5126, "count": len(nrm_rows), "type": "VEC3"})
            acc_u0 = len(accessors)
            accessors.append({"bufferView": bv_u0, "componentType": 5126, "count": len(uv0_rows), "type": "VEC2"})
            acc_u1 = len(accessors)
            accessors.append({"bufferView": bv_u1, "componentType": 5126, "count": len(uv1_rows), "type": "VEC2"})
            acc_i = len(accessors)
            accessors.append({
                "bufferView": bv_i,
                "componentType": 5123 if use_u16 else 5125,
                "count": len(tri_indices),
                "type": "SCALAR",
            })

            primitives_json.append({
                "attributes": {
                    "POSITION": acc_p,
                    "NORMAL": acc_n,
                    "TEXCOORD_0": acc_u0,
                    "TEXCOORD_1": acc_u1,
                },
                "indices": acc_i,
                "material": mat_idx,
                "mode": 4,
            })

        mesh_idx = len(meshes_json)
        meshes_json.append({"name": mesh.name, "primitives": primitives_json})
        nodes_json.append({
            "name": obj.name,
            "mesh": mesh_idx,
            "extras": {"private": False},
        })

    gltf_doc = {
        "asset": {
            "version": "2.0",
            "generator": f"Game-engine tools/props-land (bpy {bpy.app.version_string})",
            "copyright": "Original procedural model (tools/props-land)",
        },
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
    j_pad = (4 - (len(j_bytes) % 4)) % 4
    j_bytes += b" " * j_pad
    b_pad = (4 - (len(bin_buf) % 4)) % 4
    b_bytes = bytes(bin_buf) + b"\x00" * b_pad
    total_len = 12 + 8 + len(j_bytes) + 8 + len(b_bytes)

    glb = bytearray(struct.pack("<III", 0x46546C67, 2, total_len))
    glb += struct.pack("<II", len(j_bytes), 0x4E4F534A) + j_bytes
    glb += struct.pack("<II", len(b_bytes), 0x004E4942) + b_bytes
    out_path.write_bytes(bytes(glb))


def write_json_deterministic(path: Path, payload: object) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(payload, indent=2, sort_keys=False) + "\n", encoding="utf-8")
