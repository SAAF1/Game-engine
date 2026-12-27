#!/usr/bin/env python3
"""
build_plants.py — Build all 8 northern coastal bent-card botanical 3D assets
in Blender (bpy==5.3.1) using the ONE packed G18 foliage atlas.

ZERO solid leaves: every leaf/needle/frond/blade/sprig/seaweed/moss surface is
an open, curved multi-segment bent card with custom radial/upward-blended vertex
normals and subtle vertex-color AO. Woody trunks/stems (pine, gorse, heather)
use a separate opaque bark material.

Outputs:
  models/<asset>.glb        (3 LODs: <asset>_LOD0, <asset>_LOD1, <asset>_LOD2)
  models/<asset>.cook.json  (cooker recipe linking shared ../atlas/*.webp)
  models/manifest.json      (exact tri counts, LOD budgets, bounding boxes)
"""
from __future__ import annotations

import argparse
import json
import math
from pathlib import Path
from typing import Dict, List, Sequence, Tuple

import bpy
import numpy as np
from mathutils import Matrix, Vector

ROOT_DIR = Path(__file__).resolve().parent
DEFAULT_ATLAS_JSON = ROOT_DIR / "atlas" / "foliage.atlas.json"
DEFAULT_OUT_DIR = ROOT_DIR / "models"

# LOD budgets matching spec (windswept_pine strictly <= 12,000 / 3,000 / 600)
LOD_BUDGETS = {
    "grass_tuft":     (600,   250,  100),
    "marram_tussock": (850,   360,  140),
    "heather_shrub":  (1800,  700,  260),
    "gorse_bush":     (3400, 1200,  420),
    "bracken_patch":  (1200,  480,  180),
    "kelp_drift":     (750,   320,  130),
    "ivy_moss_mat":   (750,   320,  130),
    "windswept_pine": (12000, 3000, 600),
}

LOD_SCREEN_HEIGHTS = {
    "grass_tuft":     [0.18, 0.06, 0.0],
    "marram_tussock": [0.24, 0.08, 0.0],
    "heather_shrub":  [0.26, 0.09, 0.0],
    "gorse_bush":     [0.32, 0.12, 0.0],
    "bracken_patch":  [0.28, 0.10, 0.0],
    "kelp_drift":     [0.20, 0.07, 0.0],
    "ivy_moss_mat":   [0.24, 0.08, 0.0],
    "windswept_pine": [0.45, 0.16, 0.0],
}


class MeshBuilder:
    """
    Accumulates vertices, triangles, UVs, custom vertex normals, and vertex colors
    for a single material mesh, then commits cleanly to a Blender Mesh datablock
    with exact split normals and zero non-deterministic state.
    """

    def __init__(self) -> None:
        self.verts: List[Tuple[float, float, float]] = []
        self.tris: List[Tuple[int, int, int]] = []
        self.uvs: List[Tuple[float, float]] = []
        self.normals: List[Tuple[float, float, float]] = []
        self.colors: List[Tuple[float, float, float, float]] = []

    def add_bent_card(
        self,
        sprig: dict,
        origin: Vector,
        direction: Vector,
        up_hint: Vector,
        length: float,
        width_scale: float = 1.0,
        segs_u: int = 2,
        segs_v: int = 3,
        arch: float = 0.22,
        cup: float = 0.08,
        twist_rad: float = 0.12,
        wind_bend: float = 0.0,
        roll_rad: float = 0.0,
        flip_u: bool = False,
        root_sink: float = 0.04,
        ao_base: float = 0.62,
        ao_tip: float = 1.0,
        tint_rgb: Tuple[float, float, float] = (1.0, 1.0, 1.0),
        normal_center: Vector | None = None,
        normal_blend: float = 0.80,
        up_bias: float = 0.45,
        crown_center: Vector | None = None,
        crown_blend: float = 0.0,
    ) -> None:
        """
        Append a curved, multi-segment open bent card mapped strictly to `sprig['uv_rect']`.
        Local stem pivot (pivot_x_norm, pivot_y_norm) sits right at `origin` (sunk by `root_sink`).
        """
        u0, v_bot, u1, v_top = sprig["uv_rect"]
        px = float(sprig["pivot_x_norm"])
        py = float(sprig["pivot_y_norm"])
        aspect = float(sprig["aspect"])
        width = length * aspect * width_scale

        # Build orthonormal card basis:
        #   fwd  = direction along stem->tip
        #   side = transverse card width axis
        #   nrm  = perpendicular to card face
        fwd = direction.normalized()
        if fwd.length < 1e-6:
            fwd = Vector((0.0, 0.0, 1.0))
        ref = up_hint.normalized()
        if abs(fwd.dot(ref)) > 0.96:
            ref = Vector((0.0, 1.0, 0.0)) if abs(fwd.y) < 0.85 else Vector((1.0, 0.0, 0.0))
        side = fwd.cross(ref).normalized()
        nrm = side.cross(fwd).normalized()

        if abs(roll_rad) > 1e-5:
            c_r, s_r = math.cos(roll_rad), math.sin(roll_rad)
            side_r = side * c_r + nrm * s_r
            nrm_r = -side * s_r + nrm * c_r
            side, nrm = side_r.normalized(), nrm_r.normalized()

        base_idx = len(self.verts)
        grid_pos: List[List[Vector]] = []
        grid_uv: List[List[Tuple[float, float]]] = []
        grid_ao: List[List[float]] = []

        for iv in range(segs_v + 1):
            t = iv / segs_v
            # Length coordinate shifted so detected sprig stem base sits at origin
            y_loc = (t - py - root_sink) * length
            # Smooth gravity/droop arch along card normal
            arch_off = -arch * length * (t ** 1.75)
            # Subtle prevailing wind bend toward +X
            wind_off = Vector((wind_bend * length * (t ** 1.9), 0.0, 0.0))

            row_p: List[Vector] = []
            row_uv: List[Tuple[float, float]] = []
            row_ao: List[float] = []
            for iu in range(segs_u + 1):
                s = iu / segs_u
                x_loc = (s - px) * width
                # Transverse cup / V-trough so card never vanishes edge-on
                s_centered = 2.0 * s - 1.0
                cup_off = cup * width * (s_centered * s_centered - 0.35) * (0.25 + 0.75 * t)
                # Helical twist around stem axis
                tw = twist_rad * t
                ct, st = math.cos(tw), math.sin(tw)
                loc_side = side * ct + nrm * st
                loc_nrm = -side * st + nrm * ct

                pos = (
                    origin
                    + fwd * y_loc
                    + loc_side * x_loc
                    + loc_nrm * (arch_off + cup_off)
                    + wind_off
                )
                u_tex = (u1 - s * (u1 - u0)) if flip_u else (u0 + s * (u1 - u0))
                v_tex = v_bot + t * (v_top - v_bot)
                ao = ao_base + (ao_tip - ao_base) * (t ** 0.85)
                row_p.append(pos)
                row_uv.append((u_tex, v_tex))
                row_ao.append(ao)
            grid_pos.append(row_p)
            grid_uv.append(row_uv)
            grid_ao.append(row_ao)

        # Compute local smooth card geometric normals from grid tangents, then blend
        # heavily with radial/upward dome normal so intersecting cards shade smoothly!
        for iv in range(segs_v + 1):
            for iu in range(segs_u + 1):
                p = grid_pos[iv][iu]
                p_u0 = grid_pos[iv][max(0, iu - 1)]
                p_u1 = grid_pos[iv][min(segs_u, iu + 1)]
                p_v0 = grid_pos[max(0, iv - 1)][iu]
                p_v1 = grid_pos[min(segs_v, iv + 1)][iu]
                du = p_u1 - p_u0
                dv = p_v1 - p_v0
                geo_n = du.cross(dv)
                if geo_n.length < 1e-8:
                    geo_n = nrm.copy()
                else:
                    geo_n.normalize()
                # Ensure geometric normal points generally upward/outward
                if geo_n.z < -0.25:
                    geo_n = -geo_n

                if normal_center is not None:
                    d_rad = p - normal_center
                    dome = Vector((d_rad.x, d_rad.y, max(d_rad.z, 0.0) * 0.8 + up_bias))
                    if dome.length < 1e-6:
                        dome = Vector((0.0, 0.0, 1.0))
                    else:
                        dome.normalize()
                    if crown_center is not None and crown_blend > 0.0:
                        dc = p - crown_center
                        cdome = Vector((dc.x, dc.y, max(dc.z, -0.15) * 0.75 + up_bias * 1.1))
                        if cdome.length > 1e-6:
                            cdome.normalize()
                            dome = (dome * (1.0 - crown_blend) + cdome * crown_blend).normalized()
                    final_n = (geo_n * (1.0 - normal_blend) + dome * normal_blend).normalized()
                else:
                    final_n = (geo_n * 0.3 + Vector((0.0, 0.0, 1.0)) * 0.7).normalized()

                ao = grid_ao[iv][iu]
                tr, tg, tb = tint_rgb
                self.verts.append((p.x, p.y, p.z))
                self.uvs.append(grid_uv[iv][iu])
                self.normals.append((final_n.x, final_n.y, final_n.z))
                self.colors.append((
                    min(1.0, ao * tr),
                    min(1.0, ao * tg),
                    min(1.0, ao * tb),
                    1.0,
                ))

        stride = segs_u + 1
        for iv in range(segs_v):
            for iu in range(segs_u):
                a = base_idx + iv * stride + iu
                b = a + 1
                c = a + stride
                d = c + 1
                # Alternate diagonal slightly for cleaner silhouette curvature
                if (iu + iv) % 2 == 0:
                    self.tris.append((a, b, d))
                    self.tris.append((a, d, c))
                else:
                    self.tris.append((a, b, c))
                    self.tris.append((b, d, c))

    def add_wood_tube(
        self,
        points: Sequence[Vector],
        radii: Sequence[float],
        radial_segs: int = 8,
        uv_v_scale: float = 1.6,
        uv_u_scale: float = 1.0,
        fluting: float = 0.0,
        flute_freq: int = 5,
        twist_per_m: float = 0.35,
        ao_bottom: float = 0.58,
        ao_top: float = 0.96,
        cap_tip: bool = True,
        rng: np.random.Generator | None = None,
        knot_amp: float = 0.0,
    ) -> None:
        """
        Sweep a smooth tapered organic bark tube along `points` with parallel-transport
        frames (zero twist pinching), bark fluting at roots, and clean tiled UVs.
        """
        n_pts = len(points)
        if n_pts < 2:
            return

        # Compute parallel-transport frames along polyline
        tangents: List[Vector] = []
        for i in range(n_pts):
            if i == 0:
                t = (points[1] - points[0]).normalized()
            elif i == n_pts - 1:
                t = (points[-1] - points[-2]).normalized()
            else:
                t = (points[i + 1] - points[i - 1]).normalized()
            if t.length < 1e-6:
                t = Vector((0.0, 0.0, 1.0))
            tangents.append(t)

        ref = Vector((1.0, 0.0, 0.0)) if abs(tangents[0].x) < 0.85 else Vector((0.0, 1.0, 0.0))
        u_axis = tangents[0].cross(ref).normalized()
        v_axis = tangents[0].cross(u_axis).normalized()

        frames: List[Tuple[Vector, Vector]] = [(u_axis, v_axis)]
        for i in range(1, n_pts):
            t_prev, t_cur = tangents[i - 1], tangents[i]
            axis = t_prev.cross(t_cur)
            if axis.length > 1e-6:
                angle = math.acos(max(-1.0, min(1.0, t_prev.dot(t_cur))))
                rot = Matrix.Rotation(angle, 3, axis.normalized())
                u_axis = (rot @ u_axis).normalized()
            v_axis = t_cur.cross(u_axis).normalized()
            u_axis = v_axis.cross(t_cur).normalized()
            frames.append((u_axis, v_axis))

        base_idx = len(self.verts)
        ring_stride = radial_segs + 1  # Duplicate seam vertex for seamless UV wrap
        cum_len = 0.0

        for i in range(n_pts):
            if i > 0:
                cum_len += (points[i] - points[i - 1]).length
            t_frac = i / max(n_pts - 1, 1)
            r_base = radii[i]
            ua, va = frames[i]
            p_c = points[i]
            twist = cum_len * twist_per_m
            flute_weight = fluting * ((1.0 - t_frac) ** 2.2)
            ao = ao_bottom + (ao_top - ao_bottom) * min(1.0, t_frac * 1.4)

            knot_phase = float(rng.uniform(0, math.tau)) if (rng is not None and knot_amp > 0) else 0.0

            for j in range(ring_stride):
                u_frac = j / radial_segs
                ang = u_frac * math.tau + twist
                r_mod = 1.0 + flute_weight * math.cos(flute_freq * u_frac * math.tau)
                if knot_amp > 0.0 and 0 < i < n_pts - 1:
                    r_mod += knot_amp * math.sin(2.0 * u_frac * math.tau + knot_phase)
                r = max(0.0025, r_base * r_mod)
                radial = ua * math.cos(ang) + va * math.sin(ang)
                pos = p_c + radial * r
                nrm = radial.normalized()

                self.verts.append((pos.x, pos.y, pos.z))
                self.uvs.append((u_frac * uv_u_scale, cum_len * uv_v_scale))
                self.normals.append((nrm.x, nrm.y, nrm.z))
                self.colors.append((ao, ao, ao, 1.0))

        for i in range(n_pts - 1):
            r0 = base_idx + i * ring_stride
            r1 = base_idx + (i + 1) * ring_stride
            for j in range(radial_segs):
                a = r0 + j
                b = r0 + j + 1
                c = r1 + j
                d = r1 + j + 1
                self.tris.append((a, b, d))
                self.tris.append((a, d, c))

        if cap_tip:
            tip_idx = len(self.verts)
            tip_p = points[-1] + tangents[-1] * (radii[-1] * 0.6)
            tn = tangents[-1]
            self.verts.append((tip_p.x, tip_p.y, tip_p.z))
            self.uvs.append((0.5, cum_len * uv_v_scale + 0.05))
            self.normals.append((tn.x, tn.y, tn.z))
            self.colors.append((ao_top, ao_top, ao_top, 1.0))
            last_ring = base_idx + (n_pts - 1) * ring_stride
            for j in range(radial_segs):
                self.tris.append((last_ring + j, last_ring + j + 1, tip_idx))

    def to_blender_object(self, name: str, material: bpy.types.Material) -> bpy.types.Object:
        mesh = bpy.data.meshes.new(name)
        mesh.from_pydata(self.verts, [], self.tris)
        mesh.materials.append(material)

        # Assign UVs per corner loop
        uv_layer = mesh.uv_layers.new(name="UVMap")
        col_attr = mesh.color_attributes.new(name="Color", type="BYTE_COLOR", domain="CORNER")
        loop_normals: List[Tuple[float, float, float]] = []

        for poly in mesh.polygons:
            poly.use_smooth = True
            for li in poly.loop_indices:
                vi = mesh.loops[li].vertex_index
                uv_layer.data[li].uv = self.uvs[vi]
                col_attr.data[li].color = self.colors[vi]
                loop_normals.append(self.normals[vi])

        mesh.normals_split_custom_set(loop_normals)
        mesh.validate(verbose=False)
        mesh.update()

        obj = bpy.data.objects.new(name, mesh)
        bpy.context.collection.objects.link(obj)
        return obj


def _make_materials() -> Tuple[bpy.types.Material, bpy.types.Material]:
    """Create lean placeholder glTF PBR materials (`foliage` MASK doubleSided, `bark` OPAQUE)."""
    fol = bpy.data.materials.new("foliage")
    fol.use_nodes = True
    fol.use_backface_culling = False
    fol.blend_method = "CLIP"
    fol.alpha_threshold = 0.42
    bsdf = fol.node_tree.nodes.get("Principled BSDF")
    if bsdf:
        bsdf.inputs["Base Color"].default_value = (1.0, 1.0, 1.0, 1.0)
        bsdf.inputs["Metallic"].default_value = 0.0
        bsdf.inputs["Roughness"].default_value = 0.65

    bark = bpy.data.materials.new("bark")
    bark.use_nodes = True
    bark.use_backface_culling = True
    bark.blend_method = "OPAQUE"
    bsdf_b = bark.node_tree.nodes.get("Principled BSDF")
    if bsdf_b:
        bsdf_b.inputs["Base Color"].default_value = (1.0, 1.0, 1.0, 1.0)
        bsdf_b.inputs["Metallic"].default_value = 0.0
        bsdf_b.inputs["Roughness"].default_value = 0.88
    return fol, bark


def _join_or_create(
    lod_name: str,
    fol_builder: MeshBuilder,
    bark_builder: MeshBuilder | None,
    fol_mat: bpy.types.Material,
    bark_mat: bpy.types.Material,
) -> bpy.types.Object:
    """
    Create a single LOD object containing both `bark` (if present) and `foliage`
    primitives with their distinct materials and exact custom split normals.
    """
    objs: List[bpy.types.Object] = []
    if bark_builder is not None and len(bark_builder.tris) > 0:
        objs.append(bark_builder.to_blender_object(f"{lod_name}_bark", bark_mat))
    if len(fol_builder.tris) > 0:
        objs.append(fol_builder.to_blender_object(f"{lod_name}_fol", fol_mat))

    if len(objs) == 1:
        obj = objs[0]
        obj.name = lod_name
        obj.data.name = lod_name
        obj["private"] = False
        return obj

    bpy.ops.object.select_all(action="DESELECT")
    for o in objs:
        o.select_set(True)
    bpy.context.view_layer.objects.active = objs[0]
    bpy.ops.object.join()
    joined = bpy.context.view_layer.objects.active
    joined.name = lod_name
    joined.data.name = lod_name
    joined["private"] = False
    return joined


def _sprigs_by(atlas: dict, species: str, variant: str | None = None) -> List[dict]:
    out = [s for s in atlas["sprigs"] if s["species"] == species]
    if variant is not None:
        sub = [s for s in out if s["variant"] == variant]
        if sub:
            return sub
    return out


def _spherical_dir(azimuth: float, elev_from_horiz: float) -> Vector:
    ce = math.cos(elev_from_horiz)
    return Vector((math.cos(azimuth) * ce, math.sin(azimuth) * ce, math.sin(elev_from_horiz))).normalized()


# ---------------------------------------------------------------------------
# 1. GRASS TUFT (25-42 cm coastal grass blades & tufts)
# ---------------------------------------------------------------------------
def build_grass_tuft(atlas: dict, lod: int) -> Tuple[MeshBuilder, MeshBuilder | None]:
    rng = np.random.default_rng(1001 + lod * 17)
    tufts = _sprigs_by(atlas, "grass", "tuft")
    blades = _sprigs_by(atlas, "grass", "blade")
    fol = MeshBuilder()

    center = Vector((0.0, 0.0, 0.05))
    if lod == 0:
        n_tufts, n_blades, su, sv = 7, 10, 2, 4
    elif lod == 1:
        n_tufts, n_blades, su, sv = 5, 5, 1, 3
    else:
        n_tufts, n_blades, su, sv = 4, 2, 1, 2

    # Inner dense crossing curved grass tufts
    for i in range(n_tufts):
        az = (i / n_tufts) * math.tau + float(rng.uniform(-0.22, 0.22))
        rad = float(rng.uniform(0.01, 0.065))
        orig = Vector((math.cos(az) * rad, math.sin(az) * rad, -0.015))
        tilt = float(rng.uniform(0.95, 1.32))  # ~55..75 deg from horiz
        d = _spherical_dir(az, tilt)
        # Bend outward from tuft center
        outward = Vector((math.cos(az), math.sin(az), 0.15)).normalized()
        fol.add_bent_card(
            sprig=tufts[i % len(tufts)],
            origin=orig,
            direction=d,
            up_hint=-outward,
            length=float(rng.uniform(0.28, 0.39)),
            width_scale=float(rng.uniform(0.95, 1.18)),
            segs_u=su,
            segs_v=sv,
            arch=float(rng.uniform(0.18, 0.34)),
            cup=float(rng.uniform(0.08, 0.16)),
            twist_rad=float(rng.uniform(-0.22, 0.22)),
            wind_bend=0.14,
            roll_rad=float(rng.uniform(-0.30, 0.30)),
            flip_u=(i % 2 == 1),
            root_sink=0.06,
            ao_base=0.58,
            ao_tip=1.0,
            normal_center=center,
            normal_blend=0.82,
            up_bias=0.65,
        )

    # Outer wispy arching single-blade pairs
    for i in range(n_blades):
        az = (i / max(n_blades, 1)) * math.tau + float(rng.uniform(-0.28, 0.28))
        rad = float(rng.uniform(0.04, 0.12))
        orig = Vector((math.cos(az) * rad, math.sin(az) * rad, -0.015))
        tilt = float(rng.uniform(0.68, 1.12))
        d = _spherical_dir(az, tilt)
        outward = Vector((math.cos(az), math.sin(az), 0.10)).normalized()
        fol.add_bent_card(
            sprig=blades[i % len(blades)],
            origin=orig,
            direction=d,
            up_hint=-outward,
            length=float(rng.uniform(0.30, 0.44)),
            width_scale=float(rng.uniform(0.90, 1.15)),
            segs_u=max(1, su - 1),
            segs_v=sv,
            arch=float(rng.uniform(0.28, 0.48)),
            cup=0.10,
            twist_rad=float(rng.uniform(-0.35, 0.35)),
            wind_bend=0.22,
            roll_rad=float(rng.uniform(-0.45, 0.45)),
            flip_u=(i % 2 == 0),
            root_sink=0.05,
            ao_base=0.62,
            ao_tip=1.0,
            normal_center=center,
            normal_blend=0.80,
            up_bias=0.60,
        )
    return fol, None


# ---------------------------------------------------------------------------
# 2. MARRAM TUSSOCK (65-92 cm tall wind-swept dune grass)
# ---------------------------------------------------------------------------
def build_marram_tussock(atlas: dict, lod: int) -> Tuple[MeshBuilder, MeshBuilder | None]:
    rng = np.random.default_rng(2002 + lod * 19)
    sprigs = _sprigs_by(atlas, "marram")
    fol = MeshBuilder()
    center = Vector((0.04, 0.0, 0.12))

    if lod == 0:
        rings = [(5, 0.03, 0.07, 1.15, 1.38, 0.72, 0.88, 2, 4),
                 (10, 0.08, 0.17, 0.72, 1.05, 0.64, 0.84, 2, 4)]
    elif lod == 1:
        rings = [(4, 0.03, 0.07, 1.15, 1.36, 0.74, 0.88, 1, 3),
                 (6, 0.08, 0.16, 0.75, 1.05, 0.66, 0.84, 1, 3)]
    else:
        rings = [(5, 0.04, 0.11, 0.90, 1.25, 0.72, 0.86, 1, 2)]

    idx = 0
    for count, r_min, r_max, el_min, el_max, l_min, l_max, su, sv in rings:
        for i in range(count):
            az = (i / count) * math.tau + float(rng.uniform(-0.20, 0.20))
            rad = float(rng.uniform(r_min, r_max))
            orig = Vector((math.cos(az) * rad, math.sin(az) * rad, -0.025))
            d = _spherical_dir(az, float(rng.uniform(el_min, el_max)))
            outward = Vector((math.cos(az), math.sin(az), 0.1)).normalized()
            # Vary straw/sage/olive tint & bend per card so similar G18 marram sprigs never repeat
            tint_r = float(rng.uniform(0.90, 1.08))
            tint_g = float(rng.uniform(0.92, 1.04))
            tint_b = float(rng.uniform(0.84, 1.02))
            fol.add_bent_card(
                sprig=sprigs[idx % len(sprigs)],
                origin=orig,
                direction=d,
                up_hint=-outward,
                length=float(rng.uniform(l_min, l_max)),
                width_scale=float(rng.uniform(0.84, 1.24)),
                segs_u=su,
                segs_v=sv,
                arch=float(rng.uniform(0.20, 0.54)),
                cup=float(rng.uniform(0.08, 0.22)),
                twist_rad=float(rng.uniform(-0.42, 0.42)),
                wind_bend=float(rng.uniform(0.16, 0.34)),
                roll_rad=float(rng.uniform(-0.42, 0.42)),
                flip_u=bool(rng.integers(0, 2)),
                root_sink=0.07,
                ao_base=0.72,
                ao_tip=1.0,
                tint_rgb=(tint_r, tint_g, tint_b),
                normal_center=center,
                normal_blend=0.84,
                up_bias=0.68,
            )
            idx += 1
    return fol, None


# ---------------------------------------------------------------------------
# 3. HEATHER SHRUB (low woody twisted base stems + dense layered heather sprigs)
# ---------------------------------------------------------------------------
def build_heather_shrub(atlas: dict, lod: int) -> Tuple[MeshBuilder, MeshBuilder | None]:
    rng = np.random.default_rng(3003 + lod * 23)
    olive = _sprigs_by(atlas, "heather", "olive")
    flowering = _sprigs_by(atlas, "heather", "flowering")
    fol = MeshBuilder()
    bark = MeshBuilder()

    center = Vector((0.04, 0.0, 0.10))

    # Low gnarled woody stem base spreading across soil
    n_stems = 7 if lod == 0 else (4 if lod == 1 else 2)
    r_segs = 5 if lod == 0 else 4
    stem_tips: List[Tuple[Vector, Vector]] = []

    for i in range(n_stems):
        az = (i / n_stems) * math.tau + float(rng.uniform(-0.25, 0.25))
        reach = float(rng.uniform(0.18, 0.30))
        h_tip = float(rng.uniform(0.10, 0.18))
        pts = [
            Vector((math.cos(az) * 0.02, math.sin(az) * 0.02, -0.03)),
            Vector((math.cos(az) * reach * 0.45 + 0.02, math.sin(az) * reach * 0.45, h_tip * 0.42)),
            Vector((math.cos(az + 0.18) * reach * 0.80 + 0.04, math.sin(az + 0.18) * reach * 0.80, h_tip * 0.82)),
            Vector((math.cos(az + 0.10) * reach + 0.06, math.sin(az + 0.10) * reach, h_tip)),
        ]
        rads = [0.015, 0.011, 0.007, 0.004]
        bark.add_wood_tube(pts, rads, radial_segs=r_segs, uv_v_scale=4.0, ao_bottom=0.48, ao_top=0.80)
        stem_tips.append((pts[-1], (pts[-1] - pts[-2]).normalized()))
        stem_tips.append((pts[2], (pts[2] - pts[1]).normalized()))

    # Dense domed heather sprig layers: olive/russet base & inner, flowering lilac crest
    if lod == 0:
        n_outer, n_inner, su, sv = 32, 18, 2, 2
    elif lod == 1:
        n_outer, n_inner, su, sv = 16, 10, 1, 2
    else:
        n_outer, n_inner, su, sv = 10, 5, 1, 2

    # Outer skirt & mid dome
    for i in range(n_outer):
        az = (i / n_outer) * math.tau + float(rng.uniform(-0.18, 0.18))
        rad = float(rng.uniform(0.06, 0.26))
        z0 = float(rng.uniform(0.01, 0.10))
        orig = Vector((math.cos(az) * rad + 0.02, math.sin(az) * rad, z0))
        el = float(rng.uniform(0.26, 0.90))
        d = _spherical_dir(az + float(rng.uniform(-0.22, 0.22)), el)
        use_flower = (i % 2 == 0)
        pool = flowering if use_flower else olive
        fol.add_bent_card(
            sprig=pool[i % len(pool)],
            origin=orig,
            direction=d,
            up_hint=Vector((0.0, 0.0, 1.0)),
            length=float(rng.uniform(0.28, 0.42)),
            width_scale=float(rng.uniform(1.12, 1.35)),
            segs_u=su,
            segs_v=sv,
            arch=float(rng.uniform(0.14, 0.28)),
            cup=float(rng.uniform(0.10, 0.18)),
            twist_rad=float(rng.uniform(-0.25, 0.25)),
            wind_bend=0.14,
            roll_rad=float(rng.uniform(-0.55, 0.55)),
            flip_u=(i % 2 == 1),
            root_sink=0.08,
            ao_base=0.76,
            ao_tip=1.0,
            normal_center=center,
            normal_blend=0.86,
            up_bias=0.60,
        )

    # Upper flowering crown tufts
    for i in range(n_inner):
        az = (i / max(n_inner, 1)) * math.tau + float(rng.uniform(-0.30, 0.30))
        rad = float(rng.uniform(0.01, 0.13))
        orig = Vector((math.cos(az) * rad + 0.03, math.sin(az) * rad, float(rng.uniform(0.07, 0.16))))
        el = float(rng.uniform(0.72, 1.28))
        d = _spherical_dir(az, el)
        pool = flowering if (i % 3 != 0) else olive
        fol.add_bent_card(
            sprig=pool[i % len(pool)],
            origin=orig,
            direction=d,
            up_hint=Vector((-math.cos(az), -math.sin(az), 0.35)),
            length=float(rng.uniform(0.30, 0.44)),
            width_scale=float(rng.uniform(1.12, 1.32)),
            segs_u=su,
            segs_v=sv,
            arch=float(rng.uniform(0.12, 0.25)),
            cup=0.14,
            twist_rad=float(rng.uniform(-0.30, 0.30)),
            wind_bend=0.16,
            roll_rad=float(rng.uniform(-0.45, 0.45)),
            flip_u=(i % 2 == 0),
            root_sink=0.08,
            ao_base=0.80,
            ao_tip=1.0,
            normal_center=center,
            normal_blend=0.86,
            up_bias=0.72,
        )
    return fol, bark


# ---------------------------------------------------------------------------
# 4. GORSE BUSH (gnarled woody branch skeleton + spiny & yellow-flowering cards)
# ---------------------------------------------------------------------------
def build_gorse_bush(atlas: dict, lod: int) -> Tuple[MeshBuilder, MeshBuilder | None]:
    rng = np.random.default_rng(4004 + lod * 29)
    spiny = _sprigs_by(atlas, "gorse", "spiny")
    flowering = _sprigs_by(atlas, "gorse", "flowering")
    fol = MeshBuilder()
    bark = MeshBuilder()

    center = Vector((0.08, 0.0, 0.34))

    # Gnarled, wind-leaned woody gorse branch skeleton (low mounded coastal habit)
    n_main = 8 if lod == 0 else (5 if lod == 1 else 3)
    r_segs = 6 if lod == 0 else (5 if lod == 1 else 4)
    branch_nodes: List[Tuple[Vector, Vector, bool]] = []  # (pos, dir, is_upper)

    for i in range(n_main):
        az = (i / n_main) * math.tau + float(rng.uniform(-0.22, 0.22))
        lean_x = 0.14 + 0.08 * math.cos(az)
        reach = float(rng.uniform(0.42, 0.62))
        h_top = float(rng.uniform(0.48, 0.74))
        p0 = Vector((math.cos(az) * 0.04, math.sin(az) * 0.04, -0.05))
        p1 = Vector((math.cos(az) * reach * 0.40 + lean_x * 0.35, math.sin(az) * reach * 0.40, h_top * 0.28))
        p2 = Vector((math.cos(az + 0.14) * reach * 0.76 + lean_x * 0.72, math.sin(az + 0.14) * reach * 0.76, h_top * 0.66))
        p3 = Vector((math.cos(az + 0.08) * reach + lean_x, math.sin(az + 0.08) * reach, h_top))
        bark.add_wood_tube(
            [p0, p1, p2, p3],
            [0.028, 0.020, 0.013, 0.006],
            radial_segs=r_segs,
            uv_v_scale=2.8,
            ao_bottom=0.62,
            ao_top=0.88,
            rng=rng,
            knot_amp=0.10,
        )
        branch_nodes.append((p1, (p2 - p1).normalized(), False))
        branch_nodes.append((p2, (p3 - p2).normalized(), True))
        branch_nodes.append((p3, (p3 - p2).normalized(), True))

        # Secondary woody forks at LOD0 & LOD1
        if lod <= 1:
            for side_sign in (-1.0, 1.0):
                sub_az = az + side_sign * float(rng.uniform(0.45, 0.75))
                sub_len = float(rng.uniform(0.20, 0.32))
                s0 = p1.lerp(p2, 0.55)
                s1 = s0 + _spherical_dir(sub_az, float(rng.uniform(0.25, 0.65))) * (sub_len * 0.55) + Vector((0.04, 0.0, 0.0))
                s2 = s1 + _spherical_dir(sub_az, float(rng.uniform(0.18, 0.55))) * (sub_len * 0.55) + Vector((0.05, 0.0, 0.0))
                bark.add_wood_tube([s0, s1, s2], [0.012, 0.008, 0.004], radial_segs=4, uv_v_scale=3.2, ao_bottom=0.68, ao_top=0.90)
                branch_nodes.append((s1, (s2 - s1).normalized(), False))
                branch_nodes.append((s2, (s2 - s1).normalized(), True))

    # Populate dense layered bent gorse cards around branch nodes (2x2 = 8 tris/card allows richer density!)
    if lod == 0:
        cards_per_node, su, sv = 4, 2, 2
    elif lod == 1:
        cards_per_node, su, sv = 2, 1, 2
    else:
        cards_per_node, su, sv = 3, 1, 2

    idx = 0
    for pos, bdir, is_upper in branch_nodes:
        for k in range(cards_per_node):
            az_off = float(rng.uniform(-0.85, 0.85))
            base_az = math.atan2(pos.y, pos.x - 0.06) + az_off
            el = float(rng.uniform(0.32, 1.05)) if is_upper else float(rng.uniform(0.08, 0.62))
            d = (_spherical_dir(base_az, el) * 0.74 + bdir * 0.26).normalized()
            jitter = Vector((float(rng.uniform(-0.08, 0.08)), float(rng.uniform(-0.08, 0.08)), float(rng.uniform(-0.05, 0.05))))
            # Rich golden-yellow blooms across sunlit upper/outer bush, spiny dark green inside/base
            use_flower = (is_upper and ((idx % 4) < 3)) or (not is_upper and (idx % 3 == 0))
            pool = flowering if use_flower else spiny
            card_len = float(rng.uniform(0.42, 0.60)) if lod == 0 else float(rng.uniform(0.50, 0.68))
            fol.add_bent_card(
                sprig=pool[idx % len(pool)],
                origin=pos + jitter,
                direction=d,
                up_hint=Vector((0.0, 0.0, 1.0)),
                length=card_len,
                width_scale=float(rng.uniform(1.08, 1.32)),
                segs_u=su,
                segs_v=sv,
                arch=float(rng.uniform(0.12, 0.26)),
                cup=float(rng.uniform(0.10, 0.18)),
                twist_rad=float(rng.uniform(-0.28, 0.28)),
                wind_bend=0.14,
                roll_rad=float(rng.uniform(-0.70, 0.70)),
                flip_u=(idx % 2 == 1),
                root_sink=0.12,
                ao_base=0.74 if not is_upper else 0.84,
                ao_tip=1.0,
                normal_center=center,
                normal_blend=0.88,
                up_bias=0.65,
            )
            idx += 1

    # Low ground-hugging spiny skirt hiding bare base stems + sunlit golden crown cap
    n_skirt = 16 if lod == 0 else (10 if lod == 1 else 6)
    for i in range(n_skirt):
        az = (i / n_skirt) * math.tau + float(rng.uniform(-0.18, 0.18))
        rad = float(rng.uniform(0.10, 0.34))
        orig = Vector((math.cos(az) * rad + 0.06, math.sin(az) * rad, float(rng.uniform(0.03, 0.18))))
        d = _spherical_dir(az, float(rng.uniform(0.16, 0.58)))
        pool = flowering if (i % 3 == 0) else spiny
        fol.add_bent_card(
            sprig=pool[i % len(pool)],
            origin=orig,
            direction=d,
            up_hint=Vector((0.0, 0.0, 1.0)),
            length=float(rng.uniform(0.42, 0.56)),
            width_scale=1.22,
            segs_u=su,
            segs_v=sv,
            arch=0.16,
            cup=0.14,
            twist_rad=float(rng.uniform(-0.25, 0.25)),
            wind_bend=0.14,
            roll_rad=float(rng.uniform(-0.55, 0.55)),
            flip_u=(i % 2 == 1),
            root_sink=0.10,
            ao_base=0.72,
            ao_tip=1.0,
            normal_center=center,
            normal_blend=0.88,
            up_bias=0.65,
        )

    n_cap = 14 if lod == 0 else (8 if lod == 1 else 5)
    for i in range(n_cap):
        az = (i / n_cap) * math.tau + float(rng.uniform(-0.25, 0.25))
        rad = float(rng.uniform(0.04, 0.28))
        orig = Vector((math.cos(az) * rad + 0.10, math.sin(az) * rad, float(rng.uniform(0.38, 0.58))))
        d = _spherical_dir(az, float(rng.uniform(0.55, 1.15)))
        pool = flowering if (i % 4 != 0) else spiny
        fol.add_bent_card(
            sprig=pool[i % len(pool)],
            origin=orig,
            direction=d,
            up_hint=Vector((0.0, 0.0, 1.0)),
            length=float(rng.uniform(0.46, 0.60)),
            width_scale=1.22,
            segs_u=su,
            segs_v=sv,
            arch=0.18,
            cup=0.15,
            twist_rad=float(rng.uniform(-0.25, 0.25)),
            wind_bend=0.15,
            roll_rad=float(rng.uniform(-0.55, 0.55)),
            flip_u=(i % 2 == 0),
            root_sink=0.10,
            ao_base=0.84,
            ao_tip=1.0,
            normal_center=center,
            normal_blend=0.90,
            up_bias=0.78,
        )
    return fol, bark


# ---------------------------------------------------------------------------
# 5. BRACKEN PATCH (fanned overarching bracken fronds green -> ochre -> rust)
# ---------------------------------------------------------------------------
def build_bracken_patch(atlas: dict, lod: int) -> Tuple[MeshBuilder, MeshBuilder | None]:
    rng = np.random.default_rng(5005 + lod * 31)
    greens = _sprigs_by(atlas, "bracken", "green")
    ochres = _sprigs_by(atlas, "bracken", "ochre")
    rusts = _sprigs_by(atlas, "bracken", "rust")
    all_bracken = _sprigs_by(atlas, "bracken")
    fol = MeshBuilder()

    center = Vector((0.06, 0.0, 0.20))

    # 3 natural rhizome root clumps forming an authentic coastal bracken stand
    clumps = [
        Vector((0.0, 0.0, -0.02)),
        Vector((-0.22, 0.16, -0.02)),
        Vector((0.20, -0.15, -0.02)),
    ]
    if lod == 0:
        counts = [8, 6, 6]
        su, sv = 2, 5
    elif lod == 1:
        counts = [5, 4, 3]
        su, sv = 2, 3
    else:
        counts = [4, 2, 2]
        su, sv = 1, 2

    idx = 0
    for c_i, (clump_orig, cnt) in enumerate(zip(clumps, counts)):
        for i in range(cnt):
            az = (i / cnt) * math.tau + c_i * 0.75 + float(rng.uniform(-0.24, 0.24))
            rad = float(rng.uniform(0.02, 0.10))
            orig = clump_orig + Vector((math.cos(az) * rad, math.sin(az) * rad, 0.0))
            is_inner = (i % 3 == 0)
            el = float(rng.uniform(0.82, 1.18)) if is_inner else float(rng.uniform(0.48, 0.85))
            d = _spherical_dir(az, el)
            # Keep frond top facing skyward so fern arches gracefully over!
            outward = Vector((math.cos(az), math.sin(az), 0.15)).normalized()

            # Authentic late-summer northern coast bracken mix: green inner, ochre mid, rust outer
            if is_inner:
                sprig = greens[idx % len(greens)]
            elif idx % 3 == 1 and ochres:
                sprig = ochres[idx % len(ochres)]
            elif idx % 2 == 0:
                sprig = rusts[idx % len(rusts)]
            else:
                sprig = all_bracken[idx % len(all_bracken)]

            fol.add_bent_card(
                sprig=sprig,
                origin=orig,
                direction=d,
                up_hint=-outward,  # Arch bends outward & downward like real fern frond
                length=float(rng.uniform(0.72, 1.06)),
                width_scale=float(rng.uniform(0.95, 1.16)),
                segs_u=su,
                segs_v=sv,
                arch=float(rng.uniform(0.32, 0.54)),
                cup=float(rng.uniform(0.08, 0.14)),
                twist_rad=float(rng.uniform(-0.18, 0.18)),
                wind_bend=0.14,
                roll_rad=float(rng.uniform(-0.20, 0.20)),
                flip_u=(idx % 2 == 1),
                root_sink=0.05,
                ao_base=0.58,
                ao_tip=1.0,
                normal_center=center,
                normal_blend=0.72,
                up_bias=0.80,
            )
            idx += 1
    return fol, None


# ---------------------------------------------------------------------------
# 6. KELP DRIFT (ground-draped wet glossy seaweed & bladderwrack tideline mat)
# ---------------------------------------------------------------------------
def build_kelp_drift(atlas: dict, lod: int) -> Tuple[MeshBuilder, MeshBuilder | None]:
    rng = np.random.default_rng(6006 + lod * 37)
    wracks = _sprigs_by(atlas, "kelp", "bladderwrack")
    fronds = _sprigs_by(atlas, "kelp", "frond")
    fol = MeshBuilder()

    center = Vector((0.0, 0.0, -0.35))
    if lod == 0:
        n_wrack, n_frond, su, sv = 7, 8, 2, 4
    elif lod == 1:
        n_wrack, n_frond, su, sv = 5, 4, 2, 3
    else:
        n_wrack, n_frond, su, sv = 4, 3, 1, 2

    # Elongated tideline drift line along X
    for i in range(n_wrack):
        px = float(rng.uniform(-0.42, 0.42))
        py = float(rng.uniform(-0.20, 0.20))
        pz = 0.015 + 0.010 * (i % 3)
        az = float(rng.uniform(0.0, math.tau))
        # Draped nearly horizontal over coastal shingle with slight wavy lift
        d = _spherical_dir(az, float(rng.uniform(0.05, 0.18)))
        fol.add_bent_card(
            sprig=wracks[i % len(wracks)],
            origin=Vector((px, py, pz)),
            direction=d,
            up_hint=Vector((0.0, 0.0, 1.0)),
            length=float(rng.uniform(0.32, 0.46)),
            width_scale=float(rng.uniform(0.95, 1.15)),
            segs_u=su,
            segs_v=sv,
            arch=float(rng.uniform(0.08, 0.16)),
            cup=float(rng.uniform(-0.10, 0.12)),
            twist_rad=float(rng.uniform(-0.22, 0.22)),
            roll_rad=float(rng.uniform(-0.20, 0.20)),
            flip_u=(i % 2 == 1),
            root_sink=0.02,
            ao_base=0.78,
            ao_tip=1.0,
            normal_center=center,
            normal_blend=0.65,
            up_bias=1.2,
        )

    for i in range(n_frond):
        px = float(rng.uniform(-0.48, 0.35))
        py = float(rng.uniform(-0.22, 0.22))
        pz = 0.022 + 0.012 * (i % 4)
        # Long wavy kelp blades streaming along the drift wave direction
        az = float(rng.uniform(-0.65, 0.65)) + (math.pi if i % 2 == 0 else 0.0)
        d = _spherical_dir(az, float(rng.uniform(0.04, 0.16)))
        fol.add_bent_card(
            sprig=fronds[i % len(fronds)],
            origin=Vector((px, py, pz)),
            direction=d,
            up_hint=Vector((0.0, 0.0, 1.0)),
            length=float(rng.uniform(0.45, 0.68)),
            width_scale=float(rng.uniform(0.95, 1.25)),
            segs_u=su,
            segs_v=sv,
            arch=float(rng.uniform(0.06, 0.14)),
            cup=float(rng.uniform(-0.12, 0.14)),
            twist_rad=float(rng.uniform(-0.35, 0.35)),
            roll_rad=float(rng.uniform(-0.18, 0.18)),
            flip_u=(i % 2 == 0),
            root_sink=0.02,
            ao_base=0.80,
            ao_tip=1.0,
            normal_center=center,
            normal_blend=0.60,
            up_bias=1.2,
        )
    return fol, None


# ---------------------------------------------------------------------------
# 7. IVY & MOSS MAT (draped stone-wall English ivy creepers & moss cushions)
# ---------------------------------------------------------------------------
def build_ivy_moss_mat(atlas: dict, lod: int) -> Tuple[MeshBuilder, MeshBuilder | None]:
    rng = np.random.default_rng(7007 + lod * 41)
    ivies = _sprigs_by(atlas, "ivy_moss", "ivy")
    mosses = _sprigs_by(atlas, "ivy_moss", "moss")
    fol = MeshBuilder()

    # Wall-hugging mat oriented facing -Y (front) with base on Z=0 and height along +Z
    center = Vector((0.0, 0.35, 0.35))
    if lod == 0:
        n_moss, n_ivy, su, sv = 7, 8, 2, 4
    elif lod == 1:
        n_moss, n_ivy, su, sv = 5, 5, 2, 3
    else:
        n_moss, n_ivy, su, sv = 3, 4, 1, 2

    # Velvety cupped moss cushion cards along wall base & lower stones
    for i in range(n_moss):
        x = -0.36 + 0.72 * (i / max(n_moss - 1, 1)) + float(rng.uniform(-0.05, 0.05))
        z = float(rng.uniform(0.04, 0.32))
        y = float(rng.uniform(-0.05, 0.02))
        d = Vector((float(rng.uniform(-0.22, 0.22)), float(rng.uniform(-0.28, -0.05)), 1.0)).normalized()
        fol.add_bent_card(
            sprig=mosses[i % len(mosses)],
            origin=Vector((x, y, z)),
            direction=d,
            up_hint=Vector((0.0, -1.0, 0.25)),
            length=float(rng.uniform(0.26, 0.38)),
            width_scale=float(rng.uniform(1.0, 1.18)),
            segs_u=su,
            segs_v=max(2, sv - 1),
            arch=float(rng.uniform(0.14, 0.24)),
            cup=float(rng.uniform(0.18, 0.28)),  # Convex velvety cushion pillow
            twist_rad=float(rng.uniform(-0.15, 0.15)),
            roll_rad=float(rng.uniform(-0.20, 0.20)),
            flip_u=(i % 2 == 1),
            root_sink=0.04,
            ao_base=0.68,
            ao_tip=1.0,
            normal_center=center,
            normal_blend=0.78,
            up_bias=0.35,
        )

    # Trailing/climbing English ivy creepers draping over wall face
    for i in range(n_ivy):
        x = -0.38 + 0.76 * (i / max(n_ivy - 1, 1)) + float(rng.uniform(-0.06, 0.06))
        z = float(rng.uniform(0.08, 0.34))
        y = float(rng.uniform(-0.09, -0.02))
        d = Vector((float(rng.uniform(-0.35, 0.35)), float(rng.uniform(-0.22, 0.08)), 0.95)).normalized()
        fol.add_bent_card(
            sprig=ivies[i % len(ivies)],
            origin=Vector((x, y, z)),
            direction=d,
            up_hint=Vector((0.0, -1.0, 0.2)),
            length=float(rng.uniform(0.46, 0.68)),
            width_scale=float(rng.uniform(0.95, 1.16)),
            segs_u=su,
            segs_v=sv,
            arch=float(rng.uniform(0.12, 0.28)),
            cup=float(rng.uniform(0.08, 0.16)),
            twist_rad=float(rng.uniform(-0.25, 0.25)),
            roll_rad=float(rng.uniform(-0.30, 0.30)),
            flip_u=(i % 2 == 0),
            root_sink=0.05,
            ao_base=0.65,
            ao_tip=1.0,
            normal_center=center,
            normal_blend=0.72,
            up_bias=0.40,
        )
    return fol, None


# ---------------------------------------------------------------------------
# 8. HERO: WINDSWEPT NORTHERN SCOTS PINE
#    Gnarled leaning trunk + buttress roots + primary/secondary limbs +
#    multi-layered bent pine-bough needle cards (strictly <= 12,000 tris!)
# ---------------------------------------------------------------------------
def _eval_cubic_bezier(p0: Vector, p1: Vector, p2: Vector, p3: Vector, t: float) -> Vector:
    u = 1.0 - t
    return (u ** 3) * p0 + 3.0 * (u ** 2) * t * p1 + 3.0 * u * (t ** 2) * p2 + (t ** 3) * p3


def build_windswept_pine(atlas: dict, lod: int) -> Tuple[MeshBuilder, MeshBuilder | None]:
    rng = np.random.default_rng(8008)  # Same skeleton layout across all 3 LODs!
    lush = _sprigs_by(atlas, "pine", "lush")
    weathered = _sprigs_by(atlas, "pine", "weathered")
    all_pine = _sprigs_by(atlas, "pine")

    fol = MeshBuilder()
    bark = MeshBuilder()

    # 1) Graceful gnarled wind-bent coastal Scots pine trunk (~4.6 m tall, sweeping +X)
    t_p0 = Vector((0.0, 0.0, -0.14))
    t_p1 = Vector((0.28, 0.12, 1.40))
    t_p2 = Vector((1.12, -0.14, 2.95))
    t_p3 = Vector((1.62, 0.06, 4.32))

    trunk_segs = 18 if lod == 0 else (11 if lod == 1 else 7)
    trunk_rad_segs = 10 if lod == 0 else (7 if lod == 1 else 5)
    trunk_pts: List[Vector] = []
    trunk_rads: List[float] = []
    for i in range(trunk_segs + 1):
        t = i / trunk_segs
        p = _eval_cubic_bezier(t_p0, t_p1, t_p2, t_p3, t)
        if 0 < i < trunk_segs:
            p += Vector((0.045 * math.sin(t * 9.5), 0.055 * math.cos(t * 7.8), 0.0))
        # Natural Scots pine root flare (slender coastal trunk, NOT oversized oak cone)
        flare = 0.075 * ((1.0 - min(1.0, t / 0.20)) ** 2.2)
        r = 0.185 * ((1.0 - 0.78 * t) ** 0.85) + flare
        trunk_pts.append(p)
        trunk_rads.append(r)

    bark.add_wood_tube(
        trunk_pts,
        trunk_rads,
        radial_segs=trunk_rad_segs,
        uv_v_scale=0.95,
        uv_u_scale=2.0,
        fluting=0.14 if lod == 0 else 0.06,
        flute_freq=5,
        twist_per_m=0.45,
        ao_bottom=0.68,
        ao_top=0.96,
        rng=rng,
        knot_amp=0.05 if lod == 0 else 0.0,
    )

    # 2) 5 Gnarled surface buttress roots gripping the coastal slope cleanly (LOD0 & LOD1)
    if lod <= 1:
        n_roots = 5 if lod == 0 else 3
        for r_i in range(n_roots):
            az = (r_i / n_roots) * math.tau + 0.32 + float(rng.uniform(-0.18, 0.18))
            reach = float(rng.uniform(0.54, 0.78)) * (1.20 if math.cos(az) < 0 else 0.92)
            r0 = Vector((math.cos(az) * 0.12, math.sin(az) * 0.12, 0.20))
            r1 = Vector((math.cos(az) * reach * 0.48, math.sin(az) * reach * 0.48, 0.04))
            r2 = Vector((math.cos(az + 0.12) * reach * 0.85, math.sin(az + 0.12) * reach * 0.85, -0.06))
            r3 = Vector((math.cos(az + 0.08) * reach, math.sin(az + 0.08) * reach, -0.16))
            bark.add_wood_tube(
                [r0, r1, r2, r3],
                [0.082, 0.056, 0.032, 0.012],
                radial_segs=6 if lod == 0 else 4,
                uv_v_scale=1.3,
                ao_bottom=0.68,
                ao_top=0.82,
            )

    def sample_trunk(t: float) -> Tuple[Vector, float]:
        f = max(0.0, min(1.0, t)) * trunk_segs
        i0 = min(trunk_segs - 1, int(f))
        frac = f - i0
        return (
            trunk_pts[i0].lerp(trunk_pts[i0 + 1], frac),
            trunk_rads[i0] * (1.0 - frac) + trunk_rads[i0 + 1] * frac,
        )

    # 3) Asymmetric Wind-Flagged Scots Pine Limbs (sparse windward -X, sweeping leeward +X!)
    limb_specs = [
        (0.42,  165.0, 0.88,  0.10,  0.04, True),   # Lower windward weathered stub
        (0.48,  -35.0, 2.05,  0.18,  0.14, False),  # Sweeping lower leeward bough
        (0.55,   48.0, 1.98,  0.14,  0.18, False),  # Sweeping lateral-leeward bough
        (0.61,  125.0, 1.28,  0.09,  0.20, False),  # Wind-pruned north-west bough
        (0.67,  -12.0, 2.25,  0.12,  0.24, False),  # Hero main leeward flagging bough!
        (0.73,  -80.0, 1.68,  0.10,  0.22, False),  # South-leeward mid bough
        (0.79,   26.0, 1.92,  0.08,  0.26, False),  # Upper leeward crown shelf
        (0.85,  155.0, 1.12,  0.05,  0.24, False),  # Upper windward bent-back bough
        (0.90,  -45.0, 1.48,  0.04,  0.28, False),  # High leeward crown limb
        (0.96,    8.0, 1.32,  0.02,  0.30, False),  # Apex wind-flagged crown leader
    ]

    clusters: List[Tuple[Vector, Vector, float, bool]] = []

    limb_rad_segs = 6 if lod == 0 else (5 if lod == 1 else 4)
    limb_steps = 7 if lod == 0 else (5 if lod == 1 else 3)

    for l_idx, (t_tr, az_deg, length, droop_mid, lift_tip, is_stub) in enumerate(limb_specs):
        if lod == 2 and l_idx in (0, 3, 7):
            continue
        base_p, tr_r = sample_trunk(t_tr)
        az = math.radians(az_deg)
        dir_xy = Vector((math.cos(az), math.sin(az), 0.0))
        wind_pull = Vector((0.55 if math.cos(az) >= -0.2 else 0.72, 0.0, 0.0))

        l_p0 = base_p - dir_xy * (tr_r * 0.35)
        l_p1 = base_p + dir_xy * (length * 0.35) + Vector((0.0, 0.0, -droop_mid * 0.6))
        l_p2 = base_p + (dir_xy * 0.72 + wind_pull * 0.28) * (length * 0.72) + Vector((0.0, 0.0, -droop_mid + lift_tip * 0.35))
        l_p3 = base_p + (dir_xy * 0.64 + wind_pull * 0.44) * length + Vector((0.0, 0.0, lift_tip))

        l_pts: List[Vector] = []
        l_rads: List[float] = []
        r_start = min(tr_r * 0.62, 0.078 if not is_stub else 0.045)
        r_end = 0.012 if not is_stub else 0.008
        for s in range(limb_steps + 1):
            st = s / limb_steps
            p = _eval_cubic_bezier(l_p0, l_p1, l_p2, l_p3, st)
            if 0 < s < limb_steps:
                p += Vector((0.0, 0.035 * math.sin(st * 7.0 + l_idx), 0.025 * math.cos(st * 6.0)))
            l_pts.append(p)
            l_rads.append(r_start * ((1.0 - st) ** 0.72) + r_end * st)

        bark.add_wood_tube(
            l_pts,
            l_rads,
            radial_segs=limb_rad_segs,
            uv_v_scale=1.45,
            ao_bottom=0.72,
            ao_top=0.92,
            rng=rng,
            knot_amp=0.04 if lod == 0 else 0.0,
        )

        if is_stub:
            clusters.append((l_pts[-1], (l_pts[-1] - l_pts[-2]).normalized(), 0.68, False))
            continue

        tip_dir = (l_pts[-1] - l_pts[-2]).normalized()
        is_top = t_tr >= 0.76
        clusters.append((l_pts[-1], tip_dir, 1.12 if not is_top else 1.05, is_top))
        clusters.append((l_pts[max(1, int(limb_steps * 0.66))], tip_dir, 0.96, is_top))

        # 4) Secondary sub-branches fanning horizontally into Scots pine crown shelves
        n_subs = 3 if (lod == 0 and length > 1.55) else (2 if lod <= 1 else 0)
        for sub_i in range(n_subs):
            st_attach = 0.42 + 0.24 * sub_i
            fi = min(limb_steps - 1, int(st_attach * limb_steps))
            s_base = l_pts[fi]
            side_sign = 1.0 if ((sub_i + l_idx) % 2 == 0) else -1.0
            sub_az = math.atan2(tip_dir.y, tip_dir.x) + side_sign * float(rng.uniform(0.50, 0.85))
            sub_len = length * float(rng.uniform(0.35, 0.50))
            s_dir = Vector((math.cos(sub_az), math.sin(sub_az), 0.14)).normalized()
            s_dir = (s_dir + Vector((0.30, 0.0, 0.08))).normalized()

            s_pts = [
                s_base,
                s_base + s_dir * (sub_len * 0.52) + Vector((0.0, 0.0, -0.04)),
                s_base + s_dir * sub_len + Vector((0.07, 0.0, 0.09)),
            ]
            s_rads = [l_rads[fi] * 0.60, l_rads[fi] * 0.35, 0.008]
            bark.add_wood_tube(
                s_pts,
                s_rads,
                radial_segs=4,
                uv_v_scale=1.9,
                ao_bottom=0.76,
                ao_top=0.94,
            )
            clusters.append((s_pts[-1], (s_pts[-1] - s_pts[-2]).normalized(), 0.96, is_top))
            if lod == 0 and sub_len > 0.62:
                clusters.append((s_pts[1], (s_pts[2] - s_pts[0]).normalized(), 0.84, is_top))

    # Lush apex & upper crown clusters
    clusters.append((trunk_pts[-1] + Vector((0.12, 0.0, 0.10)), Vector((0.75, 0.05, 0.65)).normalized(), 1.18, True))
    clusters.append((trunk_pts[-2] + Vector((0.08, -0.16, 0.10)), Vector((0.65, -0.50, 0.55)).normalized(), 1.02, True))
    clusters.append((trunk_pts[-2] + Vector((0.04,  0.18, 0.06)), Vector((0.62,  0.52, 0.55)).normalized(), 0.98, True))

    # 5) Rich Multi-Layered Bent Pine-Bough Needle Cards (ZERO solid blobs!)
    # Using 2x2 curved cards (8 tris/card) on LOD0 enables ~950 lush overlapping
    # pine-bough cards strictly inside <= 12,000 total triangles!
    crown_center = Vector((1.90, 0.0, 3.40))

    if lod == 0:
        su, sv = 2, 2
        cards_per_cluster = 12
        card_scale_mult = 1.02
    elif lod == 1:
        su, sv = 1, 2
        cards_per_cluster = 7
        card_scale_mult = 1.24
    else:
        su, sv = 1, 2
        cards_per_cluster = 4
        card_scale_mult = 1.58

    card_idx = 0
    for cl_i, (c_pos, c_dir, c_scale, is_top) in enumerate(clusters):
        cl_dome_center = c_pos - Vector((0.0, 0.0, 0.28 * c_scale))
        base_az = math.atan2(c_dir.y, c_dir.x)

        for k in range(cards_per_cluster):
            layer = k % 4  # 0: horizontal shelf, 1: raised crown puff, 2: outer spray, 3: angled volume cross-fill
            az = base_az + (k * 2.39996) + float(rng.uniform(-0.22, 0.22))
            if layer == 0:
                elev = float(rng.uniform(-0.06, 0.24))
                rad_off = float(rng.uniform(0.04, 0.22)) * c_scale
                z_off = float(rng.uniform(-0.04, 0.08)) * c_scale
                roll = float(rng.uniform(-0.38, 0.38))
                arch = float(rng.uniform(0.14, 0.26))
            elif layer == 1:
                elev = float(rng.uniform(0.26, 0.68))
                rad_off = float(rng.uniform(0.02, 0.16)) * c_scale
                z_off = float(rng.uniform(0.04, 0.16)) * c_scale
                roll = float(rng.uniform(-0.55, 0.55))
                arch = float(rng.uniform(0.18, 0.30))
            elif layer == 2:
                elev = float(rng.uniform(-0.22, 0.10))
                rad_off = float(rng.uniform(0.08, 0.26)) * c_scale
                z_off = float(rng.uniform(-0.08, 0.04)) * c_scale
                roll = float(rng.uniform(-0.52, 0.52))
                arch = float(rng.uniform(0.20, 0.34))
            else:
                # Steeply rolled volume-fill bough card so side views look dense & 3D!
                elev = float(rng.uniform(0.08, 0.48))
                rad_off = float(rng.uniform(0.02, 0.18)) * c_scale
                z_off = float(rng.uniform(-0.02, 0.12)) * c_scale
                roll = float(rng.uniform(0.68, 1.15)) * (1.0 if (k % 2 == 0) else -1.0)
                arch = float(rng.uniform(0.16, 0.28))

            d = (_spherical_dir(az, elev) + Vector((0.30, 0.0, 0.04))).normalized()
            orig = c_pos + Vector((math.cos(az) * rad_off, math.sin(az) * rad_off, z_off))

            if layer == 2 and (card_idx % 4 == 0):
                sprig = weathered[card_idx % len(weathered)]
            elif is_top or (card_idx % 3 != 0):
                sprig = lush[card_idx % len(lush)]
            else:
                sprig = all_pine[card_idx % len(all_pine)]

            card_len = float(rng.uniform(0.60, 0.88)) * c_scale * card_scale_mult
            tr = float(rng.uniform(0.92, 1.08))
            tg = float(rng.uniform(0.94, 1.06))
            tb = float(rng.uniform(0.90, 1.04))
            fol.add_bent_card(
                sprig=sprig,
                origin=orig,
                direction=d,
                up_hint=Vector((0.0, 0.0, 1.0)),
                length=card_len,
                width_scale=float(rng.uniform(0.94, 1.16)),
                segs_u=su,
                segs_v=sv,
                arch=arch,
                cup=float(rng.uniform(0.12, 0.22)),
                twist_rad=float(rng.uniform(-0.26, 0.26)),
                wind_bend=0.10,
                roll_rad=roll,
                flip_u=(card_idx % 2 == 1),
                root_sink=0.16,
                ao_base=0.74 if layer == 2 else 0.84,
                ao_tip=1.0,
                tint_rgb=(tr, tg, tb),
                normal_center=cl_dome_center,
                normal_blend=0.88,
                up_bias=0.65,
                crown_center=crown_center,
                crown_blend=0.40,
            )
            card_idx += 1

    return fol, bark


PLANT_BUILDERS = {
    "grass_tuft":     build_grass_tuft,
    "marram_tussock": build_marram_tussock,
    "heather_shrub":  build_heather_shrub,
    "gorse_bush":     build_gorse_bush,
    "bracken_patch":  build_bracken_patch,
    "kelp_drift":     build_kelp_drift,
    "ivy_moss_mat":   build_ivy_moss_mat,
    "windswept_pine": build_windswept_pine,
}


def _clear_scene() -> None:
    bpy.ops.wm.read_factory_settings(use_empty=True)


def _mesh_tri_count(obj: bpy.types.Object) -> int:
    return sum(len(p.vertices) - 2 for p in obj.data.polygons)


def _mesh_bounds(obj: bpy.types.Object) -> Tuple[List[float], List[float]]:
    coords = np.array([v.co[:] for v in obj.data.vertices], dtype=np.float32)
    if len(coords) == 0:
        return [0.0, 0.0, 0.0], [0.0, 0.0, 0.0]
    mn = [round(float(x), 4) for x in coords.min(axis=0)]
    mx = [round(float(x), 4) for x in coords.max(axis=0)]
    return mn, mx


def export_asset(
    name: str,
    atlas: dict,
    out_dir: Path,
    atlas_rel_dir: str = "../atlas",
) -> dict:
    _clear_scene()
    fol_mat, bark_mat = _make_materials()
    builder_fn = PLANT_BUILDERS[name]

    lod_objs: List[bpy.types.Object] = []
    lod_stats: Dict[str, dict] = {}
    uses_bark = False

    for lod in (0, 1, 2):
        fol_b, bark_b = builder_fn(atlas, lod)
        if bark_b is not None and len(bark_b.tris) > 0:
            uses_bark = True
        lod_name = f"{name}_LOD{lod}"
        obj = _join_or_create(lod_name, fol_b, bark_b, fol_mat, bark_mat)
        lod_objs.append(obj)

        tri_count = _mesh_tri_count(obj)
        budget = LOD_BUDGETS[name][lod]
        if tri_count > budget:
            raise RuntimeError(f"{lod_name}: {tri_count} tris exceeds budget {budget}")
        bmin, bmax = _mesh_bounds(obj)
        lod_stats[f"LOD{lod}"] = {
            "triangles": tri_count,
            "foliage_triangles": len(fol_b.tris),
            "bark_triangles": len(bark_b.tris) if bark_b is not None else 0,
            "budget": budget,
            "vertices": len(obj.data.vertices),
            "bbox_min": bmin,
            "bbox_max": bmax,
            "dimensions_m": [round(bmax[i] - bmin[i], 3) for i in range(3)],
        }

    # Export all 3 LODs into a single lean GLB
    bpy.ops.object.select_all(action="DESELECT")
    for obj in lod_objs:
        obj.select_set(True)
    bpy.context.view_layer.objects.active = lod_objs[0]

    glb_path = out_dir / f"{name}.glb"
    bpy.ops.export_scene.gltf(
        filepath=str(glb_path),
        export_format="GLB",
        use_selection=True,
        export_yup=True,
        export_normals=True,
        export_texcoords=True,
        export_vertex_color="ACTIVE",
        export_materials="EXPORT",
        export_extras=True,
        export_animations=False,
    )

    # Write cooker recipe linking shared ../atlas/ textures (zero texture duplication!)
    textures_cfg = {
        "foliage": {
            "baseColor": f"{atlas_rel_dir}/foliage_diff.webp",
            "normal": f"{atlas_rel_dir}/foliage_nor.webp",
            "occlusion": f"{atlas_rel_dir}/foliage_arm.webp",
            "metallicRoughness": f"{atlas_rel_dir}/foliage_arm.webp",
            "alphaMode": "MASK",
            "alphaCutoff": 0.42,
        }
    }
    if uses_bark:
        textures_cfg["bark"] = {
            "baseColor": f"{atlas_rel_dir}/bark_diff.webp",
            "normal": f"{atlas_rel_dir}/bark_nor.webp",
            "occlusion": f"{atlas_rel_dir}/bark_arm.webp",
            "metallicRoughness": f"{atlas_rel_dir}/bark_arm.webp",
            "alphaMode": "OPAQUE",
        }

    recipe = {
        "source": f"{name}.glb",
        "forward": "+Z",
        "maxTextureSize": 2048,
        "lodScreenHeights": LOD_SCREEN_HEIGHTS[name],
        "textures": textures_cfg,
    }
    recipe_path = out_dir / f"{name}.cook.json"
    with open(recipe_path, "w", encoding="utf-8") as f:
        json.dump(recipe, f, indent=2)
        f.write("\n")

    return {
        "name": name,
        "glb": f"{name}.glb",
        "glb_bytes": glb_path.stat().st_size,
        "cook_recipe": f"{name}.cook.json",
        "uses_bark": uses_bark,
        "lods": lod_stats,
    }


def build_all(atlas_json: Path, out_dir: Path) -> dict:
    with open(atlas_json, "r", encoding="utf-8") as f:
        atlas = json.load(f)
    out_dir.mkdir(parents=True, exist_ok=True)

    # Compute relative path from out_dir to atlas_json.parent
    try:
        atlas_rel = str(atlas_json.parent.relative_to(out_dir))
    except ValueError:
        import os
        atlas_rel = os.path.relpath(atlas_json.parent, out_dir)

    assets = []
    for name in PLANT_BUILDERS:
        info = export_asset(name, atlas, out_dir, atlas_rel_dir=atlas_rel)
        assets.append(info)
        l0 = info["lods"]["LOD0"]
        l1 = info["lods"]["LOD1"]
        l2 = info["lods"]["LOD2"]
        dims = l0["dimensions_m"]
        print(
            f"  {name:15s} | LOD0={l0['triangles']:5d} (fol={l0['foliage_triangles']:4d}, bark={l0['bark_triangles']:4d}) "
            f"| LOD1={l1['triangles']:4d} | LOD2={l2['triangles']:3d} "
            f"| {dims[0]:.2f}x{dims[1]:.2f}x{dims[2]:.2f}m | {info['glb_bytes']/1024:.1f} KB"
        )

    manifest = {
        "schema": "foliage-cards-models/v1",
        "blender_version": bpy.app.version_string,
        "atlas_schema": atlas["schema"],
        "asset_count": len(assets),
        "assets": assets,
    }
    with open(out_dir / "manifest.json", "w", encoding="utf-8") as f:
        json.dump(manifest, f, indent=2)
        f.write("\n")
    return manifest


def main() -> None:
    ap = argparse.ArgumentParser(description="Build 8 bent-card botanical 3D models in Blender")
    ap.add_argument("--atlas-json", type=Path, default=DEFAULT_ATLAS_JSON)
    ap.add_argument("--out-dir", type=Path, default=DEFAULT_OUT_DIR)
    args = ap.parse_args()
    build_all(args.atlas_json, args.out_dir)


if __name__ == "__main__":
    main()
