"""Blender 5.3.1 Cycles CPU pipeline: high-poly -> LOD0/1/2 decimation, UV unwrap,
1024x1024 OpenGL (+Y) tangent-space normal map & AO cavity bake, <=8 convex colliders,
and glTF/GLB + cooker recipe export.
"""

from __future__ import annotations

import json
import math
import os
import time
from pathlib import Path
from typing import Sequence

import bpy
import bmesh
import numpy as np
from mathutils import Vector
from PIL import Image
from scipy.ndimage import distance_transform_edt
from scipy.spatial import ConvexHull

from rock_sculpt import MIN_HIGHPOLY_TRIS, RockSpec, sculpt_highpoly_rock

REPO_ROOT = Path(__file__).resolve().parents[2]
SURFACES_DIR = REPO_ROOT / "assets" / "surfaces"

LOD_TRI_LIMITS = {0: 6000, 1: 1500, 2: 300}
LOD_TARGETS = {0: 5400, 1: 1320, 2: 265}
MAX_COLLISION_HULLS = 8
BAKE_RES = 1024
UV_ISLAND_MARGIN = 0.015


def blender_to_gltf(p: Sequence[float]) -> list[float]:
    """Convert Blender Z-up (x, y, z) -> glTF/Bevy Y-up (x, z, -y)."""
    return [round(float(p[0]), 6), round(float(p[2]), 6), round(float(-p[1]), 6)]


def _mesh_topology_stats(mesh: bpy.types.Mesh) -> dict:
    """Return watertightness, volume, and triangle stats for a Blender mesh."""
    bm = bmesh.new()
    bm.from_mesh(mesh)
    bm.verts.ensure_lookup_table()
    bm.edges.ensure_lookup_table()
    bm.faces.ensure_lookup_table()
    bmesh.ops.triangulate(bm, faces=bm.faces, quad_method="BEAUTY", ngon_method="EAR_CLIP")
    bm.normal_update()
    boundary = sum(1 for e in bm.edges if e.is_boundary)
    non_manifold = sum(1 for e in bm.edges if len(e.link_faces) != 2)
    vol = bm.calc_volume(signed=True)
    n_tris = len(bm.faces)
    n_verts = len(bm.verts)
    zs = [v.co.z for v in bm.verts] if bm.verts else [0.0]
    min_z, max_z = min(zs), max(zs)
    bm.free()
    return {
        "tris": n_tris,
        "verts": n_verts,
        "boundary": boundary,
        "non_manifold": non_manifold,
        "volume": vol,
        "min_z": min_z,
        "max_z": max_z,
    }


def _clean_and_verify_watertight(obj: bpy.types.Object, label: str, snap_ground: bool = True) -> dict:
    """Triangulate, weld tiny duplicates, fix outward normals, snap min_z=0, and verify watertight."""
    mesh = obj.data
    bm = bmesh.new()
    bm.from_mesh(mesh)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)
    bmesh.ops.triangulate(bm, faces=bm.faces, quad_method="BEAUTY", ngon_method="EAR_CLIP")

    # Remove any zero-area / degenerate faces created by collapse
    bmesh.ops.dissolve_degenerate(bm, dist=1e-5, edges=bm.edges)
    bmesh.ops.triangulate(bm, faces=bm.faces, quad_method="BEAUTY", ngon_method="EAR_CLIP")

    # Fill any tiny accidental boundary loop if collapse opened one (should be 0)
    boundary_edges = [e for e in bm.edges if e.is_boundary]
    if boundary_edges:
        bmesh.ops.holes_fill(bm, edges=boundary_edges, sides=0)
        bmesh.ops.triangulate(bm, faces=bm.faces, quad_method="BEAUTY", ngon_method="EAR_CLIP")

    for f in bm.faces:
        f.smooth = True
    bm.normal_update()
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)

    vol = bm.calc_volume(signed=True)
    if vol < 0:
        bmesh.ops.reverse_faces(bm, faces=bm.faces)
        bm.normal_update()
        vol = bm.calc_volume(signed=True)

    # Deterministically unpinch any rare sliver triangle folded past 90° during decimation
    for _ in range(12):
        bm.normal_update()
        bad_verts = set()
        for f in bm.faces:
            if len(f.verts) != 3:
                continue
            vsum = f.verts[0].normal + f.verts[1].normal + f.verts[2].normal
            if f.normal.dot(vsum) < 0.08:
                for v in f.verts:
                    bad_verts.add(v)
        if not bad_verts:
            break
        updates = {}
        for v in bad_verts:
            if v.link_edges:
                avg = Vector((0.0, 0.0, 0.0))
                for e in v.link_edges:
                    avg += e.other_vert(v).co
                avg /= len(v.link_edges)
                updates[v] = v.co.lerp(avg, 0.45)
        for v, co in updates.items():
            v.co = co
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)

    z_shift = 0.0
    if snap_ground and bm.verts:
        min_z = min(v.co.z for v in bm.verts)
        if abs(min_z) > 1e-7:
            z_shift = -min_z
            for v in bm.verts:
                v.co.z += z_shift

    bm.to_mesh(mesh)
    bm.free()
    mesh.update()

    stats = _mesh_topology_stats(mesh)
    stats["z_shift"] = z_shift
    if stats["boundary"] != 0 or stats["non_manifold"] != 0:
        raise RuntimeError(
            f"{label}: mesh not watertight after decimation "
            f"(boundary={stats['boundary']}, non_manifold={stats['non_manifold']})"
        )
    if stats["volume"] <= 1e-6:
        raise RuntimeError(f"{label}: invalid signed volume {stats['volume']}")
    return stats


def _decimate_copy(
    src_obj: bpy.types.Object,
    name: str,
    target_tris: int,
    max_tris: int,
    preserve_uv: bool = False,
) -> tuple[bpy.types.Object, dict]:
    """Create a collapsed-decimated duplicate of src_obj guaranteed within <= max_tris and watertight."""
    src_tris = len(src_obj.data.polygons)
    ratio = min(1.0, max(0.001, target_tris / max(src_tris, 1)))

    for attempt in range(4):
        mesh_copy = src_obj.data.copy()
        mesh_copy.name = name
        obj = bpy.data.objects.new(name, mesh_copy)
        bpy.context.collection.objects.link(obj)

        mod = obj.modifiers.new(name="Decimate", type="DECIMATE")
        mod.decimate_type = "COLLAPSE"
        mod.ratio = ratio
        mod.use_collapse_triangulate = True
        if preserve_uv:
            mod.delimit = {"UV"} if attempt == 0 else set()

        bpy.ops.object.select_all(action="DESELECT")
        obj.select_set(True)
        bpy.context.view_layer.objects.active = obj
        bpy.ops.object.modifier_apply(modifier=mod.name)

        stats = _clean_and_verify_watertight(obj, name, snap_ground=True)
        if 0 < stats["tris"] <= max_tris:
            return obj, stats

        # Overshot limit (e.g. due to UV seam preservation): retry with tighter ratio
        bpy.data.objects.remove(obj, do_unlink=True)
        bpy.data.meshes.remove(mesh_copy, do_unlink=True)
        ratio = max(0.001, ratio * (target_tris / max(stats["tris"], 1)) * 0.92)

    raise RuntimeError(f"{name}: failed to decimate below {max_tris} tris (last={stats['tris']})")


def _smart_uv_unwrap(obj: bpy.types.Object, margin: float = UV_ISLAND_MARGIN) -> int:
    """Partition closed rock into 6 contiguous cube-face patches via smooth ellipsoid
    position (never noisy normals), mark clean seams, angle-based unwrap, and pack
    strictly inside [0, 1] with zero overlap. Returns island count (6).
    """
    mesh = obj.data
    while len(mesh.uv_layers) > 0:
        mesh.uv_layers.remove(mesh.uv_layers[0])
    uv_layer = mesh.uv_layers.new(name="UVMap")
    mesh.uv_layers.active = uv_layer

    bm = bmesh.new()
    bm.from_mesh(mesh)
    bm.verts.ensure_lookup_table()
    bm.edges.ensure_lookup_table()
    bm.faces.ensure_lookup_table()

    # Compute rock bounding box center & half-extents for smooth normalized position
    coords = np.array([[v.co.x, v.co.y, v.co.z] for v in bm.verts], dtype=np.float64)
    cmin = coords.min(axis=0)
    cmax = coords.max(axis=0)
    center = 0.5 * (cmin + cmax)
    half = np.maximum(0.5 * (cmax - cmin), 1e-4)

    # Assign each face to one of 6 directional cube-face sectors (+X,-X,+Y,-Y,+Z,-Z)
    # using normalized face centroid (smooth, monotonic -> contiguous shells!)
    face_patch: dict[int, int] = {}
    for f in bm.faces:
        fc = f.calc_center_median()
        nx = (fc.x - center[0]) / half[0]
        ny = (fc.y - center[1]) / half[1]
        nz = (fc.z - center[2]) / half[2]
        ax, ay, az = abs(nx), abs(ny), abs(nz)
        if ax >= ay and ax >= az:
            patch = 0 if nx >= 0 else 1
        elif ay >= ax and ay >= az:
            patch = 2 if ny >= 0 else 3
        else:
            patch = 4 if nz >= 0 else 5
        face_patch[f.index] = patch

    # Remove any accidental disconnected micro-components (e.g. deep overhang)
    # so every patch is strictly 1 large contiguous island (6 islands total).
    for _ in range(3):
        visited: set[int] = set()
        comps_by_patch: dict[int, list[list[int]]] = {p: [] for p in range(6)}
        for f in bm.faces:
            if f.index in visited:
                continue
            p = face_patch[f.index]
            stack = [f]
            comp = []
            visited.add(f.index)
            while stack:
                cur = stack.pop()
                comp.append(cur.index)
                for e in cur.edges:
                    for nf in e.link_faces:
                        if nf.index not in visited and face_patch[nf.index] == p:
                            visited.add(nf.index)
                            stack.append(nf)
            comps_by_patch[p].append(comp)

        changed = False
        for p, comps in comps_by_patch.items():
            if len(comps) <= 1:
                continue
            comps.sort(key=len, reverse=True)
            for small_comp in comps[1:]:
                # Relabel small component to most frequent neighboring patch
                neighbor_counts: dict[int, int] = {}
                small_set = set(small_comp)
                for fi in small_comp:
                    for e in bm.faces[fi].edges:
                        for nf in e.link_faces:
                            if nf.index not in small_set:
                                npatch = face_patch[nf.index]
                                if npatch != p:
                                    neighbor_counts[npatch] = neighbor_counts.get(npatch, 0) + 1
                if neighbor_counts:
                    best = max(neighbor_counts.items(), key=lambda kv: kv[1])[0]
                    for fi in small_comp:
                        face_patch[fi] = best
                    changed = True
        if not changed:
            break

    # Mark seams strictly along edges separating two different patches
    for e in bm.edges:
        if len(e.link_faces) == 2:
            e.seam = face_patch[e.link_faces[0].index] != face_patch[e.link_faces[1].index]
        else:
            e.seam = False

    bm.to_mesh(mesh)
    bm.free()
    mesh.update()

    bpy.ops.object.select_all(action="DESELECT")
    obj.select_set(True)
    bpy.context.view_layer.objects.active = obj

    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.unwrap(
        method="ANGLE_BASED",
        fill_holes=True,
        correct_aspect=True,
        use_subsurf_data=False,
        margin=margin,
    )
    bpy.ops.uv.select_all(action="SELECT")
    bpy.ops.uv.pack_islands(
        margin=margin,
        rotate=True,
        scale=True,
    )
    bpy.ops.object.mode_set(mode="OBJECT")

    # Clamp tiny floating-point overshoot strictly inside [0.002, 0.998]
    uv_data = mesh.uv_layers["UVMap"].data
    for loop in uv_data:
        loop.uv.x = max(0.002, min(0.998, float(loop.uv.x)))
        loop.uv.y = max(0.002, min(0.998, float(loop.uv.y)))
    mesh.update()
    return len(set(face_patch.values()))


def _create_ray_cage(low_obj: bpy.types.Object, extrusion: float) -> bpy.types.Object:
    """Build a smooth outward-displaced ray cage with identical topology to low_obj.

    Pre-smoothing the cage vertex positions slightly before outward normal push prevents
    cage self-folding inside sharp concave crevices and undercuts.
    """
    cage_mesh = low_obj.data.copy()
    cage_mesh.name = f"{low_obj.name}_CAGE"
    cage_obj = bpy.data.objects.new(cage_mesh.name, cage_mesh)
    bpy.context.collection.objects.link(cage_obj)

    bm = bmesh.new()
    bm.from_mesh(cage_mesh)
    bm.normal_update()

    # 3 gentle Laplacian smoothing passes on cage copy to flatten acute inward crevices
    for _ in range(3):
        new_cos = []
        for v in bm.verts:
            if not v.link_edges:
                new_cos.append(v.co.copy())
                continue
            avg = Vector((0.0, 0.0, 0.0))
            for e in v.link_edges:
                avg += e.other_vert(v).co
            avg /= len(v.link_edges)
            new_cos.append(v.co.lerp(avg, 0.35))
        for v, co in zip(bm.verts, new_cos):
            v.co = co
    bm.normal_update()

    # Push outward along 1-ring averaged smooth normals
    v_norms = [v.normal.copy() for v in bm.verts]
    smooth_norms = []
    for i, v in enumerate(bm.verts):
        acc = v_norms[i] * 2.0
        for e in v.link_edges:
            other = e.other_vert(v)
            acc += other.normal
        if acc.length > 1e-8:
            acc.normalize()
        else:
            acc = v_norms[i]
        smooth_norms.append(acc)

    for v, n in zip(bm.verts, smooth_norms):
        v.co = v.co + n * extrusion

    bm.normal_update()
    bm.to_mesh(cage_mesh)
    bm.free()
    cage_mesh.update()
    return cage_obj


def _setup_cycles_bake_scene(seed: int) -> None:
    """Configure deterministic Cycles CPU baking settings."""
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.use_adaptive_sampling = False
    scene.cycles.use_denoising = False
    scene.cycles.seed = seed
    scene.cycles.use_animated_seed = False
    scene.cycles.max_bounces = 2
    scene.cycles.diffuse_bounces = 1
    scene.cycles.glossy_bounces = 0
    scene.cycles.transmission_bounces = 0
    scene.cycles.volume_bounces = 0
    scene.cycles.transparent_max_bounces = 0
    scene.render.threads_mode = "FIXED"
    scene.render.threads = 4


def _build_highpoly_bake_material(spec: RockSpec, mode: str) -> bpy.types.Material:
    """Create high-poly material for normal bake (fine crystalline micro-grain) or AO cavity bake."""
    mat = bpy.data.materials.new(name=f"_hp_bake_{mode}")
    mat.use_nodes = True
    nt = mat.node_tree
    nt.nodes.clear()

    out_node = nt.nodes.new("ShaderNodeOutputMaterial")
    if mode == "normal":
        bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
        tex_coord = nt.nodes.new("ShaderNodeTexCoord")
        # Fine sub-centimeter crystalline rock grain (deterministic object coords)
        noise = nt.nodes.new("ShaderNodeTexNoise")
        noise.noise_dimensions = "3D"
        noise.inputs["Scale"].default_value = 34.0
        noise.inputs["Detail"].default_value = 6.0
        noise.inputs["Roughness"].default_value = 0.62

        bump = nt.nodes.new("ShaderNodeBump")
        bump.inputs["Strength"].default_value = 0.14
        bump.inputs["Distance"].default_value = 0.008

        nt.links.new(tex_coord.outputs["Object"], noise.inputs["Vector"])
        nt.links.new(noise.outputs["Fac"], bump.inputs["Height"])
        nt.links.new(bump.outputs["Normal"], bsdf.inputs["Normal"])
        nt.links.new(bsdf.outputs["BSDF"], out_node.inputs["Surface"])
    elif mode == "ao":
        # Tight crevice/cavity AO emitted directly so cracks & undercuts pop cleanly
        ao = nt.nodes.new("ShaderNodeAmbientOcclusion")
        ao.samples = 8
        ao.only_local = True
        ao.inputs["Distance"].default_value = 0.35

        ramp = nt.nodes.new("ShaderNodeMapRange")
        ramp.clamp = True
        ramp.inputs["From Min"].default_value = 0.25
        ramp.inputs["From Max"].default_value = 0.98
        ramp.inputs["To Min"].default_value = 0.0
        ramp.inputs["To Max"].default_value = 1.0

        emit = nt.nodes.new("ShaderNodeEmission")
        emit.inputs["Strength"].default_value = 1.0

        nt.links.new(ao.outputs["AO"], ramp.inputs["Value"])
        nt.links.new(ramp.outputs["Result"], emit.inputs["Color"])
        nt.links.new(emit.outputs["Emission"], out_node.inputs["Surface"])
    else:
        raise ValueError(f"Unknown bake mode: {mode}")

    return mat


def _dilate_invalid_normals(rgb_f32: np.ndarray) -> tuple[np.ndarray, np.ndarray, int]:
    """Repair any missed/gutter/backface texels (B < 0.52 or near-zero) via nearest valid dilation.
    Returns (clean_rgb, invalid_mask, n_invalid).
    """
    vx = rgb_f32[:, :, 0] * 2.0 - 1.0
    vy = rgb_f32[:, :, 1] * 2.0 - 1.0
    vz = rgb_f32[:, :, 2] * 2.0 - 1.0
    mag = np.sqrt(vx * vx + vy * vy + vz * vz)
    invalid = (rgb_f32[:, :, 2] < 0.52) | (mag < 0.55)
    n_invalid = int(invalid.sum())
    out = rgb_f32.copy()
    if n_invalid > 0 and n_invalid < invalid.size:
        _, nearest_idx = distance_transform_edt(invalid, return_indices=True)
        out[invalid] = out[nearest_idx[0][invalid], nearest_idx[1][invalid]]
    elif n_invalid == invalid.size:
        out[:, :] = np.array([0.5, 0.5, 1.0], dtype=np.float32)

    # Renormalize every pixel to strict unit length in OpenGL +Y tangent space
    nx = out[:, :, 0] * 2.0 - 1.0
    ny = out[:, :, 1] * 2.0 - 1.0
    nz = np.maximum(out[:, :, 2] * 2.0 - 1.0, 0.22)
    nlen = np.sqrt(nx * nx + ny * ny + nz * nz) + 1e-8
    out[:, :, 0] = np.clip((nx / nlen) * 0.5 + 0.5, 0.0, 1.0)
    out[:, :, 1] = np.clip((ny / nlen) * 0.5 + 0.5, 0.0, 1.0)
    out[:, :, 2] = np.clip((nz / nlen) * 0.5 + 0.5, 0.0, 1.0)
    return out, invalid, n_invalid


def _bake_normal_and_ao(
    hp_obj: bpy.types.Object,
    low_obj: bpy.types.Object,
    spec: RockSpec,
    normal_out_path: Path,
    ao_out_path: Path,
    res: int = BAKE_RES,
    webp_quality: int = 92,
) -> dict:
    """Bake 1024x1024 tangent-space OpenGL (+Y) normal map and AO/cavity mask in Cycles CPU."""
    _setup_cycles_bake_scene(spec.seed)
    scene = bpy.context.scene

    # Calibrate ray cage extrusion to rock dimensions so every crevice ray hits cleanly
    max_dim = max(spec.size_xyz)
    extrusion = max(0.06, min(0.18, max_dim * 0.065))
    cage_obj = _create_ray_cage(low_obj, extrusion)

    # Create target bake material on low_obj
    low_mat = bpy.data.materials.new(name="_low_bake_target")
    low_mat.use_nodes = True
    nt = low_mat.node_tree
    tex_node = nt.nodes.new("ShaderNodeTexImage")
    low_obj.data.materials.clear()
    low_obj.data.materials.append(low_mat)

    bake = scene.render.bake
    bake.use_selected_to_active = True
    bake.use_cage = True
    bake.cage_object = cage_obj
    bake.cage_extrusion = 0.0
    bake.max_ray_distance = extrusion * 2.4
    bake.margin = 16
    bake.margin_type = "EXTEND"
    bake.use_clear = True

    # ---- 1) NORMAL MAP BAKE (OpenGL +Y tangent space) ----
    hp_nor_mat = _build_highpoly_bake_material(spec, "normal")
    hp_obj.data.materials.clear()
    hp_obj.data.materials.append(hp_nor_mat)

    nor_img = bpy.data.images.new(f"{spec.name}_normal_bake", width=res, height=res, alpha=False, float_buffer=True)
    nor_img.colorspace_settings.name = "Non-Color"
    tex_node.image = nor_img
    nt.nodes.active = tex_node

    scene.cycles.samples = 1
    bake.normal_space = "TANGENT"
    bake.normal_r = "POS_X"
    bake.normal_g = "POS_Y"
    bake.normal_b = "POS_Z"

    bpy.ops.object.select_all(action="DESELECT")
    hp_obj.select_set(True)
    low_obj.select_set(True)
    bpy.context.view_layer.objects.active = low_obj
    bpy.ops.object.bake(type="NORMAL")

    raw_nor = np.array(nor_img.pixels[:], dtype=np.float32).reshape((res, res, 4))[:, :, :3]
    # Blender stores images bottom-to-top; flip vertically for standard top-to-bottom image files
    raw_nor = np.ascontiguousarray(raw_nor[::-1])
    clean_nor, invalid_mask, n_repaired = _dilate_invalid_normals(raw_nor)
    nor_u8 = np.clip(np.round(clean_nor * 255.0), 0, 255).astype(np.uint8)

    normal_out_path.parent.mkdir(parents=True, exist_ok=True)
    Image.fromarray(nor_u8, mode="RGB").save(normal_out_path, format="WEBP", quality=webp_quality, method=6)

    # Measure WebP quantization error vs raw float bake to verify zero banding
    reloaded = np.array(Image.open(normal_out_path).convert("RGB"), dtype=np.float32) / 255.0
    rmse_deg = float(
        np.degrees(
            np.sqrt(
                np.mean(
                    np.sum(((clean_nor * 2.0 - 1.0) - (reloaded * 2.0 - 1.0)) ** 2, axis=-1)
                )
            )
        )
    )

    # ---- 2) AMBIENT OCCLUSION / CAVITY MASK BAKE ----
    hp_ao_mat = _build_highpoly_bake_material(spec, "ao")
    hp_obj.data.materials.clear()
    hp_obj.data.materials.append(hp_ao_mat)

    ao_img = bpy.data.images.new(f"{spec.name}_ao_bake", width=res, height=res, alpha=False, float_buffer=True)
    ao_img.colorspace_settings.name = "Non-Color"
    tex_node.image = ao_img
    nt.nodes.active = tex_node

    # 2 camera samples x 8 shader AO samples = 16 deterministic AO rays/texel (~5s/rock)
    scene.cycles.samples = 2
    bpy.ops.object.select_all(action="DESELECT")
    hp_obj.select_set(True)
    low_obj.select_set(True)
    bpy.context.view_layer.objects.active = low_obj
    bpy.ops.object.bake(type="EMIT")

    raw_ao = np.array(ao_img.pixels[:], dtype=np.float32).reshape((res, res, 4))[:, :, 0]
    raw_ao = np.ascontiguousarray(raw_ao[::-1])
    # Dilate unbaked gutter pixels within 20px of valid UV islands; fill far background flat neutral
    ao_invalid = invalid_mask | (raw_ao <= 1e-4)
    if np.any(ao_invalid) and not np.all(ao_invalid):
        dists, ao_near = distance_transform_edt(ao_invalid, return_distances=True, return_indices=True)
        near_gutter = ao_invalid & (dists <= 20.0)
        far_gutter = ao_invalid & (dists > 20.0)
        raw_ao[near_gutter] = raw_ao[ao_near[0][near_gutter], ao_near[1][near_gutter]]
        raw_ao[far_gutter] = 0.85
    ao_u8 = np.clip(np.round(raw_ao * 255.0), 0, 255).astype(np.uint8)
    ao_out_path.parent.mkdir(parents=True, exist_ok=True)
    Image.fromarray(ao_u8, mode="L").save(ao_out_path, format="WEBP", quality=84, method=6)

    # Clean up temporary bake cage and materials
    bpy.data.objects.remove(cage_obj, do_unlink=True)
    bpy.data.images.remove(nor_img)
    bpy.data.images.remove(ao_img)
    bpy.data.materials.remove(hp_nor_mat)
    bpy.data.materials.remove(hp_ao_mat)
    bpy.data.materials.remove(low_mat)

    # Normal map statistics on reloaded final file
    arr = np.array(Image.open(normal_out_path).convert("RGB"), dtype=np.float32)
    return {
        "normal_path": str(normal_out_path),
        "normal_bytes": normal_out_path.stat().st_size,
        "ao_path": str(ao_out_path),
        "ao_bytes": ao_out_path.stat().st_size,
        "res": [res, res],
        "repaired_gutter_texels": n_repaired,
        "webp_rmse_deg": round(rmse_deg, 3),
        "mean_rgb": [round(float(x), 2) for x in arr.mean(axis=(0, 1))],
        "std_rgb": [round(float(x), 2) for x in arr.std(axis=(0, 1))],
        "min_b": int(arr[:, :, 2].min()),
        "ao_mean": round(float(ao_u8.mean()), 2),
        "ao_std": round(float(ao_u8.std()), 2),
        "extrusion_m": round(extrusion, 4),
    }


def _populate_uvlook(obj: bpy.types.Object, ao_path: Path, spec: RockSpec) -> None:
    """Add TEXCOORD_1 (UVLook) encoding (piece_variation_u, ao_crevice_wear_v) for engine shaders."""
    mesh = obj.data
    ao_img = np.array(Image.open(ao_path).convert("L"), dtype=np.float32) / 255.0
    h_img, w_img = ao_img.shape

    zs = [v.co.z for v in mesh.vertices]
    z_min, z_max = min(zs), max(zs)
    z_span = max(z_max - z_min, 1e-4)

    uv0 = mesh.uv_layers["UVMap"].data
    if "UVLook" in mesh.uv_layers:
        mesh.uv_layers.remove(mesh.uv_layers["UVLook"])
    uv1 = mesh.uv_layers.new(name="UVLook").data

    # Stable deterministic base piece hash in [0.15, 0.85]
    base_piece = 0.15 + 0.70 * ((spec.seed * 2654435761 & 0xFFFFFFFF) / 4294967296.0)

    for poly in mesh.polygons:
        for li in poly.loop_indices:
            v = mesh.vertices[mesh.loops[li].vertex_index]
            u0, v0 = uv0[li].uv
            px = int(np.clip(round(u0 * (w_img - 1)), 0, w_img - 1))
            py = int(np.clip(round((1.0 - v0) * (h_img - 1)), 0, h_img - 1))
            ao_val = float(ao_img[py, px])
            z_norm = (v.co.z - z_min) / z_span
            # U: subtle variation modulated by tidal zone; V: cavity/wear (matching surface.wesl)
            u_look = max(0.02, min(0.98, base_piece * 0.65 + 0.35 * z_norm))
            v_look = max(0.05, min(0.95, 1.0 - (0.30 + 0.55 * ao_val)))
            uv1[li].uv = (u_look, v_look)
    mesh.update()


def _simplify_convex_hull(pts: np.ndarray, max_verts: int = 18) -> list[list[float]] | None:
    """Compute a compact non-flat convex hull in glTF Y-up coordinates (<= max_verts)."""
    if len(pts) < 4:
        return None
    spans = pts.max(axis=0) - pts.min(axis=0)
    if float(spans.min()) < 0.02:
        return None
    try:
        hull = ConvexHull(pts)
    except Exception:
        return None
    hpts = pts[hull.vertices]
    if len(hpts) > max_verts:
        # Deterministically pick the most extreme vertices along spread directions + farthest-point sampling
        center = hpts.mean(axis=0)
        dists = np.linalg.norm(hpts - center, axis=1)
        chosen = [int(np.argmax(dists))]
        while len(chosen) < max_verts:
            d_to_chosen = np.min(
                np.linalg.norm(hpts[:, None, :] - hpts[chosen][None, :, :], axis=2),
                axis=1,
            )
            d_to_chosen[chosen] = -1.0
            nxt = int(np.argmax(d_to_chosen))
            if d_to_chosen[nxt] <= 1e-6:
                break
            chosen.append(nxt)
        hpts = hpts[sorted(chosen)]
    spans2 = hpts.max(axis=0) - hpts.min(axis=0)
    if len(hpts) < 4 or float(spans2.min()) < 0.02:
        return None
    return [blender_to_gltf(p) for p in hpts]


def build_rock_colliders(lod1_obj: bpy.types.Object, spec: RockSpec, max_hulls: int = MAX_COLLISION_HULLS) -> list[dict]:
    """Decompose rock silhouette into 2..6 (<= 8) tight convex hulls in glTF Y-up coordinates."""
    pts = np.array([[v.co.x, v.co.y, v.co.z] for v in lod1_obj.data.vertices], dtype=np.float64)
    xmin, ymin, zmin = pts.min(axis=0)
    xmax, ymax, zmax = pts.max(axis=0)
    wx, wy, wz = xmax - xmin, ymax - ymin, zmax - zmin

    solids: list[dict] = []
    # Partition along major axes into 4 to 6 overlapping convex regions for snug coastal collision
    if max(wx, wy) > 2.4 * wz:
        # Wide outcrop or slab: 2 x 2 XY grid (4 hulls)
        x_mid = 0.5 * (xmin + xmax)
        y_mid = 0.5 * (ymin + ymax)
        pad_x = 0.08 * wx
        pad_y = 0.08 * wy
        regions = [
            (pts[:, 0] <= x_mid + pad_x) & (pts[:, 1] <= y_mid + pad_y),
            (pts[:, 0] >= x_mid - pad_x) & (pts[:, 1] <= y_mid + pad_y),
            (pts[:, 0] <= x_mid + pad_x) & (pts[:, 1] >= y_mid - pad_y),
            (pts[:, 0] >= x_mid - pad_x) & (pts[:, 1] >= y_mid - pad_y),
        ]
    elif wz > 1.5:
        # Tall crag: 2 vertical tiers (lower 3-sector base + upper 2-sector crown = 5 hulls)
        z_mid = zmin + 0.50 * wz
        x_mid = 0.5 * (xmin + xmax)
        y_mid = 0.5 * (ymin + ymax)
        pad_z = 0.08 * wz
        pad_x = 0.08 * wx
        pad_y = 0.08 * wy
        regions = [
            (pts[:, 2] <= z_mid + pad_z) & (pts[:, 0] <= x_mid + pad_x),
            (pts[:, 2] <= z_mid + pad_z) & (pts[:, 0] >= x_mid - pad_x) & (pts[:, 1] <= y_mid + pad_y),
            (pts[:, 2] <= z_mid + pad_z) & (pts[:, 0] >= x_mid - pad_x) & (pts[:, 1] >= y_mid - pad_y),
            (pts[:, 2] >= z_mid - pad_z) & (pts[:, 0] <= x_mid + pad_x),
            (pts[:, 2] >= z_mid - pad_z) & (pts[:, 0] >= x_mid - pad_x),
        ]
    else:
        # Boulder / talus / cobble cluster: 2 vertical tiers x 2 X halves = 4 hulls
        z_mid = zmin + 0.52 * wz
        x_mid = 0.5 * (xmin + xmax)
        pad_z = 0.08 * wz
        pad_x = 0.08 * wx
        regions = [
            (pts[:, 2] <= z_mid + pad_z) & (pts[:, 0] <= x_mid + pad_x),
            (pts[:, 2] <= z_mid + pad_z) & (pts[:, 0] >= x_mid - pad_x),
            (pts[:, 2] >= z_mid - pad_z) & (pts[:, 0] <= x_mid + pad_x),
            (pts[:, 2] >= z_mid - pad_z) & (pts[:, 0] >= x_mid - pad_x),
        ]

    for mask in regions:
        sub = pts[mask]
        h = _simplify_convex_hull(sub, max_verts=16)
        if h is not None:
            solids.append({"hull": h})

    if not solids:
        h = _simplify_convex_hull(pts, max_verts=20)
        if h is None:
            raise RuntimeError(f"{spec.name}: failed to generate convex collision hull")
        solids.append({"hull": h})

    if len(solids) > max_hulls:
        solids = solids[:max_hulls]
    return solids


def _create_rock_export_material(mat_name: str, spec: RockSpec) -> bpy.types.Material:
    """Create clean glTF export material (zero embedded images; cooker attaches textures or surface)."""
    mat = bpy.data.materials.new(name=mat_name)
    mat.use_backface_culling = True
    mat.use_nodes = True
    bsdf = mat.node_tree.nodes.get("Principled BSDF")
    if bsdf is not None:
        bsdf.inputs["Base Color"].default_value = (0.48, 0.49, 0.47, 1.0)
        bsdf.inputs["Roughness"].default_value = 0.82
        bsdf.inputs["Metallic"].default_value = 0.0
    return mat


def build_and_bake_rock(
    spec: RockSpec,
    raw_dir: Path,
    maps_dir: Path,
    recipes_dir: Path | None = None,
    save_highpoly_glb: bool = False,
    cook_mode: str = "surface_rock",
    surfaces_link: str = "../surfaces",
    webp_quality: int = 92,
) -> dict:
    """Full end-to-end deterministic build for one rock:
    1. Sculpt >= 65k high-poly watertight mesh (81,920 tris)
    2. Decimate to LOD0 (<= 6000) + clean 6-patch contiguous UV unwrap (margin=0.015)
    3. Cycles CPU bake 1024x1024 tangent-space OpenGL (+Y) normal map + AO cavity mask
    4. Decimate LOD0 -> LOD1 (<= 1500) & LOD2 (<= 300) preserving UVs
    5. Populate UVLook (TEXCOORD_1) and generate <= 8 convex collision hulls
    6. Export raw GLB + solids JSON + cooker recipe JSON
    """
    t0 = time.perf_counter()
    bpy.ops.wm.read_factory_settings(use_empty=True)

    # 1. Sculpt high-poly (>= 60,000 tris)
    hp_bm, hp_meta = sculpt_highpoly_rock(spec)
    if hp_meta["highpoly_tris"] < MIN_HIGHPOLY_TRIS:
        raise RuntimeError(
            f"{spec.name}: high-poly tris {hp_meta['highpoly_tris']} < {MIN_HIGHPOLY_TRIS}"
        )

    hp_mesh = bpy.data.meshes.new(f"{spec.name}_HP")
    hp_bm.to_mesh(hp_mesh)
    hp_bm.free()
    hp_mesh.update()
    hp_obj = bpy.data.objects.new(f"{spec.name}_HP", hp_mesh)
    bpy.context.collection.objects.link(hp_obj)

    # Optionally save high-poly GLB to scratch/raw for detail comparison renders
    raw_dir.mkdir(parents=True, exist_ok=True)
    hp_glb_path = raw_dir / f"{spec.name}_highpoly.glb"
    if save_highpoly_glb:
        bpy.ops.object.select_all(action="DESELECT")
        hp_obj.select_set(True)
        bpy.context.view_layer.objects.active = hp_obj
        bpy.ops.export_scene.gltf(
            filepath=str(hp_glb_path),
            use_selection=True,
            export_format="GLB",
            export_yup=True,
            export_texcoords=False,
            export_normals=True,
            export_materials="NONE",
            export_cameras=False,
            export_lights=False,
            export_animations=False,
        )

    # 2. Decimate HP -> LOD0 (<= 6,000 tris) and unwrap UVs cleanly
    lod0_obj, lod0_stats = _decimate_copy(
        hp_obj,
        f"{spec.name}_LOD0",
        target_tris=LOD_TARGETS[0],
        max_tris=LOD_TRI_LIMITS[0],
        preserve_uv=False,
    )
    # Keep HP registered with LOD0's tiny Z ground-snap shift during baking
    if abs(lod0_stats["z_shift"]) > 1e-7:
        for v in hp_obj.data.vertices:
            v.co.z += lod0_stats["z_shift"]
        hp_obj.data.update()

    n_uv_islands = _smart_uv_unwrap(lod0_obj, margin=UV_ISLAND_MARGIN)

    # 3. Bake 1024x1024 tangent-space OpenGL (+Y) normal map & AO cavity mask
    normal_path = maps_dir / f"{spec.name}_normal.webp"
    ao_path = maps_dir / f"{spec.name}_ao.webp"
    bake_stats = _bake_normal_and_ao(
        hp_obj=hp_obj,
        low_obj=lod0_obj,
        spec=spec,
        normal_out_path=normal_path,
        ao_out_path=ao_path,
        res=BAKE_RES,
        webp_quality=webp_quality,
    )

    # Remove HP object before exporting LODs
    bpy.data.objects.remove(hp_obj, do_unlink=True)
    bpy.data.meshes.remove(hp_mesh, do_unlink=True)

    # 4. Decimate LOD0 -> LOD1 (<= 1,500) and LOD0 -> LOD2 (<= 300) preserving UVs
    lod1_obj, lod1_stats = _decimate_copy(
        lod0_obj,
        f"{spec.name}_LOD1",
        target_tris=LOD_TARGETS[1],
        max_tris=LOD_TRI_LIMITS[1],
        preserve_uv=True,
    )
    lod2_obj, lod2_stats = _decimate_copy(
        lod0_obj,
        f"{spec.name}_LOD2",
        target_tris=LOD_TARGETS[2],
        max_tris=LOD_TRI_LIMITS[2],
        preserve_uv=True,
    )

    # 5. Populate UVLook (TEXCOORD_1) & assign export material + public extras flag
    mat_name = "surface:rock" if cook_mode == "surface_rock" else f"rock_{spec.name}"
    export_mat = _create_rock_export_material(mat_name, spec)

    for lod_obj in (lod0_obj, lod1_obj, lod2_obj):
        _populate_uvlook(lod_obj, ao_path, spec)
        lod_obj.data.materials.clear()
        lod_obj.data.materials.append(export_mat)
        lod_obj["private"] = False
        lod_obj["baked_normal_map"] = f"maps/{spec.name}_normal.webp"
        lod_obj["baked_ao_map"] = f"maps/{spec.name}_ao.webp"
        lod_obj["highpoly_triangles"] = hp_meta["highpoly_tris"]

    # Build <= 8 convex collision hulls from LOD1
    solids = build_rock_colliders(lod1_obj, spec, max_hulls=MAX_COLLISION_HULLS)

    # 6. Export raw GLB containing LOD0, LOD1, LOD2 with tangents & UVs
    glb_path = raw_dir / f"{spec.name}.glb"
    bpy.ops.object.select_all(action="DESELECT")
    for lod_obj in (lod0_obj, lod1_obj, lod2_obj):
        lod_obj.select_set(True)
    bpy.context.view_layer.objects.active = lod0_obj

    bpy.ops.export_scene.gltf(
        filepath=str(glb_path),
        use_selection=True,
        export_format="GLB",
        export_yup=True,
        export_texcoords=True,
        export_normals=True,
        export_tangents=True,
        export_materials="EXPORT",
        export_apply=True,
        export_extras=True,
        export_cameras=False,
        export_lights=False,
        export_animations=False,
    )

    # Write solids JSON & cooker recipe JSONs
    solids_text = json.dumps(solids, indent=2) + "\n"
    (raw_dir / f"{spec.name}.solids.json").write_text(solids_text, encoding="utf-8")

    def _make_recipe(base_dir: Path, mode: str) -> dict:
        rec: dict = {
            "source": os.path.relpath(glb_path, base_dir),
            "name": spec.name,
            "forward": "-Z",
            "lodScreenHeights": list(spec.lod_screen_heights),
            "solids": f"{spec.name}.solids.json",
        }
        if mode == "surface_rock":
            rec["surfaces"] = {
                "from": os.path.relpath(SURFACES_DIR, base_dir),
                "link": surfaces_link,
            }
        else:
            rec["textures"] = {
                mat_name: {
                    "normal": os.path.relpath(normal_path, base_dir),
                }
            }
        return rec

    (raw_dir / f"{spec.name}.cook.json").write_text(
        json.dumps(_make_recipe(raw_dir, cook_mode), indent=2) + "\n",
        encoding="utf-8",
    )

    if recipes_dir is not None:
        recipes_dir.mkdir(parents=True, exist_ok=True)
        (recipes_dir / f"{spec.name}.solids.json").write_text(solids_text, encoding="utf-8")
        (recipes_dir / f"{spec.name}.cook.json").write_text(
            json.dumps(_make_recipe(recipes_dir, cook_mode), indent=2) + "\n",
            encoding="utf-8",
        )

    # Compute final LOD0 dimensions in glTF Y-up
    vcos = np.array([[v.co.x, v.co.y, v.co.z] for v in lod0_obj.data.vertices], dtype=np.float64)
    dims_gltf = [
        round(float(vcos[:, 0].max() - vcos[:, 0].min()), 4),
        round(float(vcos[:, 2].max() - vcos[:, 2].min()), 4),
        round(float(vcos[:, 1].max() - vcos[:, 1].min()), 4),
    ]

    return {
        "name": spec.name,
        "description": spec.description,
        "seed": spec.seed,
        "glb": str(glb_path),
        "highpoly_glb": str(hp_glb_path) if save_highpoly_glb else None,
        "raw_glb_bytes": glb_path.stat().st_size,
        "highpoly_tris": hp_meta["highpoly_tris"],
        "highpoly_verts": hp_meta["highpoly_verts"],
        "uv_islands": n_uv_islands,
        "tris": {0: lod0_stats["tris"], 1: lod1_stats["tris"], 2: lod2_stats["tris"]},
        "verts": {0: lod0_stats["verts"], 1: lod1_stats["verts"], 2: lod2_stats["verts"]},
        "min_y_gltf": {
            0: round(lod0_stats["min_z"], 6),
            1: round(lod1_stats["min_z"], 6),
            2: round(lod2_stats["min_z"], 6),
        },
        "dims_m_xyz": dims_gltf,
        "hulls": len(solids),
        "material": mat_name,
        "cook_mode": cook_mode,
        "bake": bake_stats,
        "scales_m": hp_meta["scales_m"],
        "seconds": round(time.perf_counter() - t0, 2),
    }
