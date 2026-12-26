#!/usr/bin/env python3
"""Unified headless Blender Cycles CPU PBR renderer for all prop batches.

Loads exported prop GLBs, binds REAL shared scans from `assets/surfaces/scans/*_{diff,nor,arm}.webp`
matching `tools/cooker/src/surfaces.mjs` linear grading (zero bare clay!), and renders:
  - `tools/props/renders/<batch>_lineup.jpg`   (1:1 scale lineup beside a 1.80 m reference figure)
  - `tools/props/renders/<batch>_closeups.jpg` (heroic ~0.5 m detail & silhouette contact sheet)

Usage:
    /home/antigravity/.cache/bpy531-venv/bin/python tools/props/render.py --batch all --raw-root out/props --summary /tmp/props_summary.json
    /home/antigravity/.cache/bpy531-venv/bin/python tools/props/render.py --batch harbor --raw-root out/props
"""

from __future__ import annotations

import argparse
import json
import math
import sys
import tempfile
from pathlib import Path

import bpy
import bmesh
import cv2
import numpy as np
from mathutils import Euler, Vector

HERE = Path(__file__).resolve().parent
REPO_ROOT = HERE.parents[1]
SURFACES_DIR = REPO_ROOT / "assets" / "surfaces"
RENDERS_DIR = HERE / "renders"
if str(HERE) not in sys.path:
    sys.path.insert(0, str(HERE))

from common import MATERIAL_TINTS, read_surface  # noqa: E402
from registry import discover_batches  # noqa: E402


def _setup_cycles(width: int, height: int, samples: int) -> bpy.types.Scene:
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = samples
    scene.cycles.use_adaptive_sampling = True
    scene.cycles.adaptive_threshold = 0.05
    scene.cycles.use_denoising = True
    scene.cycles.max_bounces = 4
    scene.cycles.diffuse_bounces = 2
    scene.cycles.glossy_bounces = 2
    scene.render.resolution_x = width
    scene.render.resolution_y = height
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = "PNG"
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.exposure = 0.05

    world = bpy.data.worlds.new("StudioWorld")
    scene.world = world
    if world.node_tree is None:
        world.use_nodes = True
    nt = world.node_tree
    bg = nt.nodes.get("Background")
    if bg:
        bg.inputs[0].default_value = (0.34, 0.39, 0.46, 1.0)
        bg.inputs[1].default_value = 0.55
    return scene


def _add_area_light(
    name: str,
    loc: tuple[float, float, float],
    target: tuple[float, float, float],
    size: float,
    energy: float,
    color: tuple[float, float, float] = (1.0, 1.0, 1.0),
) -> bpy.types.Object:
    li = bpy.data.lights.new(name, type="AREA")
    li.size = size
    li.energy = energy
    li.color = color
    ob = bpy.data.objects.new(name, li)
    ob.location = Vector(loc)
    direction = Vector(target) - Vector(loc)
    ob.rotation_euler = direction.to_track_quat("-Z", "Y").to_euler()
    bpy.context.collection.objects.link(ob)
    return ob


def _set_camera(
    loc: tuple[float, float, float],
    target: tuple[float, float, float],
    lens: float = 52.0,
) -> bpy.types.Object:
    cam_data = bpy.data.cameras.new("Cam")
    cam_data.lens = lens
    cam_data.clip_start = 0.01
    cam_data.clip_end = 120.0
    cam = bpy.data.objects.new("Cam", cam_data)
    cam.location = Vector(loc)
    direction = Vector(target) - Vector(loc)
    cam.rotation_euler = direction.to_track_quat("-Z", "Y").to_euler()
    bpy.context.collection.objects.link(cam)
    bpy.context.scene.camera = cam
    return cam


def _load_image_cached(path: Path, non_color: bool = False) -> bpy.types.Image:
    key = f"{path.name}:{'nc' if non_color else 'srgb'}"
    if key in bpy.data.images:
        return bpy.data.images[key]
    img = bpy.data.images.load(str(path), check_existing=False)
    img.name = key
    if non_color:
        img.colorspace_settings.name = "Non-Color"
    return img


def _bind_surface_material(mat: bpy.types.Material) -> None:
    """Attach real `assets/surfaces/scans/*_{diff,nor,arm}.webp` PBR maps matching `surfaces.mjs` grading."""
    name = mat.name
    if not name.startswith("surface:"):
        return
    clean = name.split(".", 1)[0]
    surf = read_surface(clean)
    scan = surf["scan"]
    scans_dir = SURFACES_DIR / "scans"

    if mat.node_tree is None:
        mat.use_nodes = True
    nt = mat.node_tree
    nt.nodes.clear()

    out = nt.nodes.new("ShaderNodeOutputMaterial")
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])

    uv_node = nt.nodes.new("ShaderNodeUVMap")
    uv_node.uv_map = "UVMap"

    diff_p = scans_dir / f"{scan}_diff.webp"
    nor_p = scans_dir / f"{scan}_nor.webp"
    arm_p = scans_dir / f"{scan}_arm.webp"

    mat_tint = MATERIAL_TINTS.get(clean, (1.0, 1.0, 1.0))
    surf_tint = surf.get("color", {}).get("tint", [1.0, 1.0, 1.0])
    sat = float(surf.get("color", {}).get("saturation", 1.0))

    if clean == "surface:iron/glass":
        bsdf.inputs["Base Color"].default_value = (0.74, 0.82, 0.83, 1.0)
        bsdf.inputs["Roughness"].default_value = 0.14
        bsdf.inputs["Metallic"].default_value = 0.0
        if "Transmission Weight" in bsdf.inputs:
            bsdf.inputs["Transmission Weight"].default_value = 0.82
        if "IOR" in bsdf.inputs:
            bsdf.inputs["IOR"].default_value = 1.48
        if "Alpha" in bsdf.inputs:
            bsdf.inputs["Alpha"].default_value = 0.44
        return

    assert diff_p.exists(), f"Missing real PBR diffuse scan for '{clean}': {diff_p}"
    tex_c = nt.nodes.new("ShaderNodeTexImage")
    tex_c.image = _load_image_cached(diff_p, non_color=False)
    nt.links.new(uv_node.outputs["UV"], tex_c.inputs["Vector"])

    # Exact `tools/cooker/src/surfaces.mjs` linear grading:
    #   graded = clamp((gray + (rgb - gray) * saturation) * surf_tint, 0, 1) * mat_tint
    hsv = nt.nodes.new("ShaderNodeHueSaturation")
    hsv.inputs["Saturation"].default_value = sat
    nt.links.new(tex_c.outputs["Color"], hsv.inputs["Color"])

    mul_surf = nt.nodes.new("ShaderNodeVectorMath")
    mul_surf.operation = "MULTIPLY"
    mul_surf.inputs[1].default_value = (float(surf_tint[0]), float(surf_tint[1]), float(surf_tint[2]))
    nt.links.new(hsv.outputs["Color"], mul_surf.inputs[0])

    clamp_hi = nt.nodes.new("ShaderNodeVectorMath")
    clamp_hi.operation = "MINIMUM"
    clamp_hi.inputs[1].default_value = (1.0, 1.0, 1.0)
    nt.links.new(mul_surf.outputs["Vector"], clamp_hi.inputs[0])

    clamp_lo = nt.nodes.new("ShaderNodeVectorMath")
    clamp_lo.operation = "MAXIMUM"
    clamp_lo.inputs[1].default_value = (0.0, 0.0, 0.0)
    nt.links.new(clamp_hi.outputs["Vector"], clamp_lo.inputs[0])

    mul_mat = nt.nodes.new("ShaderNodeVectorMath")
    mul_mat.operation = "MULTIPLY"
    mul_mat.inputs[1].default_value = (float(mat_tint[0]), float(mat_tint[1]), float(mat_tint[2]))
    nt.links.new(clamp_lo.outputs["Vector"], mul_mat.inputs[0])
    nt.links.new(mul_mat.outputs["Vector"], bsdf.inputs["Base Color"])

    rough_lo, rough_hi = surf.get("roughness", [0.35, 0.85])
    metal = float(surf.get("metal", 0.0))
    if clean in ("surface:copper/bronze", "surface:copper/brass"):
        metal = max(metal, 0.78)

    if arm_p.exists():
        tex_a = nt.nodes.new("ShaderNodeTexImage")
        tex_a.image = _load_image_cached(arm_p, non_color=True)
        nt.links.new(uv_node.outputs["UV"], tex_a.inputs["Vector"])

        sep = nt.nodes.new("ShaderNodeSeparateColor")
        nt.links.new(tex_a.outputs["Color"], sep.inputs["Color"])

        mr = nt.nodes.new("ShaderNodeMapRange")
        mr.inputs["To Min"].default_value = float(rough_lo)
        mr.inputs["To Max"].default_value = float(rough_hi)
        nt.links.new(sep.outputs["Green"], mr.inputs["Value"])
        nt.links.new(mr.outputs["Result"], bsdf.inputs["Roughness"])
    else:
        bsdf.inputs["Roughness"].default_value = 0.5 * (float(rough_lo) + float(rough_hi))
    bsdf.inputs["Metallic"].default_value = metal

    if nor_p.exists():
        tex_n = nt.nodes.new("ShaderNodeTexImage")
        tex_n.image = _load_image_cached(nor_p, non_color=True)
        nt.links.new(uv_node.outputs["UV"], tex_n.inputs["Vector"])
        nmap = nt.nodes.new("ShaderNodeNormalMap")
        nmap.inputs["Strength"].default_value = 0.78
        nt.links.new(tex_n.outputs["Color"], nmap.inputs["Color"])
        nt.links.new(nmap.outputs["Normal"], bsdf.inputs["Normal"])


def _import_lod0_from_glb(glb_path: Path, loc=(0.0, 0.0, 0.0), rot_z: float = 0.0) -> list[bpy.types.Object]:
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=str(glb_path))
    added = [o for o in bpy.data.objects if o not in before]

    kept: list[bpy.types.Object] = []
    for o in added:
        if o.type == "MESH" and "_LOD0" in o.name:
            mw = o.matrix_world.copy()
            o.parent = None
            o.matrix_world = mw
            kept.append(o)
    for o in added:
        if o not in kept:
            bpy.data.objects.remove(o, do_unlink=True)

    pivot = bpy.data.objects.new(f"pivot_{glb_path.stem}", None)
    pivot.location = Vector(loc)
    pivot.rotation_euler = Euler((0.0, 0.0, rot_z), "XYZ")
    bpy.context.collection.objects.link(pivot)

    for o in kept:
        o.parent = pivot
        for slot in o.material_slots:
            if slot.material is not None:
                _bind_surface_material(slot.material)
    bpy.context.view_layer.update()
    return kept


def _add_ground_plane(size_x: float = 20.0, size_y: float = 12.0, z: float = 0.0) -> None:
    bm = bmesh.new()
    v0 = bm.verts.new((-size_x * 0.5, -size_y * 0.5, z))
    v1 = bm.verts.new((size_x * 0.5, -size_y * 0.5, z))
    v2 = bm.verts.new((size_x * 0.5, size_y * 0.5, z))
    v3 = bm.verts.new((-size_x * 0.5, size_y * 0.5, z))
    bm.faces.new([v0, v1, v2, v3])
    me = bpy.data.meshes.new("StudioFloor")
    bm.to_mesh(me)
    bm.free()
    mat = bpy.data.materials.new("StudioFloorMat")
    if mat.node_tree is None:
        mat.use_nodes = True
    bsdf = mat.node_tree.nodes["Principled BSDF"]
    bsdf.inputs["Base Color"].default_value = (0.28, 0.25, 0.22, 1.0)
    bsdf.inputs["Roughness"].default_value = 0.80
    me.materials.append(mat)
    bpy.context.collection.objects.link(bpy.data.objects.new("StudioFloor", me))


def _add_human_scale_silhouette(x_pos: float, max_tick: float = 1.8) -> None:
    """Clean 1.80 m tall human figure silhouette + vertical meter scale rod at x_pos, standing at z = 0."""
    mat = bpy.data.materials.new("ScaleMannequin")
    if mat.node_tree is None:
        mat.use_nodes = True
    bsdf = mat.node_tree.nodes["Principled BSDF"]
    bsdf.inputs["Base Color"].default_value = (0.16, 0.19, 0.23, 1.0)
    bsdf.inputs["Roughness"].default_value = 0.65

    def add_part(name: str, bm: bmesh.types.BMesh):
        me = bpy.data.meshes.new(name)
        bm.to_mesh(me)
        bm.free()
        me.materials.append(mat)
        bpy.context.collection.objects.link(bpy.data.objects.new(name, me))

    def capsule(p0, p1, r0, r1, segs=14):
        bm = bmesh.new()
        v0, v1 = Vector(p0), Vector(p1)
        axis = v1 - v0
        up = axis.normalized()
        ref = Vector((0, 1, 0)) if abs(up.y) < 0.9 else Vector((1, 0, 0))
        u = ref.cross(up).normalized()
        w = up.cross(u).normalized()
        rings = []
        for t, r in ((0.0, r0 * 0.7), (0.04, r0), (0.96, r1), (1.0, r1 * 0.7)):
            c = v0 + axis * t
            rings.append([
                bm.verts.new(c + (u * math.cos(2 * math.pi * k / segs) + w * math.sin(2 * math.pi * k / segs)) * r)
                for k in range(segs)
            ])
        for i in range(len(rings) - 1):
            for k in range(segs):
                kn = (k + 1) % segs
                f = bm.faces.new([rings[i][k], rings[i][kn], rings[i + 1][kn], rings[i + 1][k]])
                f.smooth = True
        bm.faces.new(list(reversed(rings[0])))
        bm.faces.new(rings[-1])
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        return bm

    for sx in (-0.11, 0.11):
        add_part(f"leg_{sx}", capsule((x_pos + sx, 0.0, 0.0), (x_pos + sx * 0.85, 0.0, 0.88), 0.058, 0.088))
    add_part("pelvis", capsule((x_pos, 0.0, 0.84), (x_pos, 0.0, 1.04), 0.165, 0.155))
    add_part("torso", capsule((x_pos, 0.0, 1.02), (x_pos, 0.0, 1.48), 0.150, 0.215))
    for sx in (-1.0, 1.0):
        add_part(f"uarm_{sx}", capsule((x_pos + sx * 0.22, 0.0, 1.43), (x_pos + sx * 0.26, 0.0, 1.12), 0.055, 0.046))
        add_part(f"farm_{sx}", capsule((x_pos + sx * 0.26, 0.0, 1.12), (x_pos + sx * 0.28, -0.02, 0.80), 0.045, 0.036))
    add_part("neck", capsule((x_pos, 0.0, 1.48), (x_pos, 0.0, 1.58), 0.062, 0.056))
    bm_head = bmesh.new()
    bmesh.ops.create_uvsphere(bm_head, u_segments=18, v_segments=12, radius=1.0)
    for v in bm_head.verts:
        v.co.x = x_pos + v.co.x * 0.090
        v.co.y = v.co.y * 0.105
        v.co.z = 1.685 + v.co.z * 0.115  # exact 1.800 m crown
    for f in bm_head.faces:
        f.smooth = True
    add_part("head", bm_head)

    pole_x = x_pos - 0.36
    add_part("scale_pole", capsule((pole_x, 0.15, 0.0), (pole_x, 0.15, max_tick), 0.010, 0.010, segs=10))
    ticks = [0.5, 1.0, 1.5, 1.8] + ([2.4] if max_tick >= 2.4 else [])
    for z_tick in ticks:
        add_part(f"tick_{z_tick}", capsule((pole_x - 0.04, 0.15, z_tick), (pole_x + 0.08, 0.15, z_tick), 0.006, 0.006, segs=8))


def _add_display_stand(p0, p1, r=0.012) -> None:
    mat = bpy.data.materials.new("DisplayStand")
    if mat.node_tree is None:
        mat.use_nodes = True
    bsdf = mat.node_tree.nodes["Principled BSDF"]
    bsdf.inputs["Base Color"].default_value = (0.10, 0.10, 0.11, 1.0)
    bsdf.inputs["Roughness"].default_value = 0.55
    bsdf.inputs["Metallic"].default_value = 0.5

    bm = bmesh.new()
    v0, v1 = Vector(p0), Vector(p1)
    up = (v1 - v0).normalized()
    ref = Vector((0, 1, 0)) if abs(up.y) < 0.9 else Vector((1, 0, 0))
    u = ref.cross(up).normalized()
    w = up.cross(u).normalized()
    segs = 10
    r0 = [bm.verts.new(v0 + (u * math.cos(2 * math.pi * k / segs) + w * math.sin(2 * math.pi * k / segs)) * r) for k in range(segs)]
    r1 = [bm.verts.new(v1 + (u * math.cos(2 * math.pi * k / segs) + w * math.sin(2 * math.pi * k / segs)) * r) for k in range(segs)]
    for k in range(segs):
        kn = (k + 1) % segs
        bm.faces.new([r0[k], r0[kn], r1[kn], r1[k]])
    bm.faces.new(list(reversed(r0)))
    bm.faces.new(r1)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    me = bpy.data.meshes.new("StandBar")
    bm.to_mesh(me)
    bm.free()
    me.materials.append(mat)
    bpy.context.collection.objects.link(bpy.data.objects.new("StandBar", me))


# Curated per-batch studio setups (pluggable batches without explicit entries fall back to auto-layout).
LINEUP_CONFIGS: dict[str, dict] = {
    "deck": {
        "title": "BATCH 1 DECK PROPS -- 1:1 SCALE LINEUP (vs 1.80 m FIGURE) | REAL SHARED PBR SURFACES",
        "size": (1800, 760),
        "human_x": -2.65,
        "max_tick": 1.8,
        "cam": ((0.12, -9.2, 1.38), (0.12, 0.0, 0.86), 44.0),
        "lights": (
            ((-4.0, -6.5, 5.2), (0.1, 0.0, 0.6), 2.8, 1800, (1.0, 0.96, 0.89)),
            ((4.5, -4.0, 3.6), (0.0, 0.0, 0.6), 4.5, 550, (0.82, 0.90, 1.0)),
            ((0.2, 5.0, 3.2), (0.0, 0.0, 0.6), 4.0, 620, (0.95, 0.97, 1.0)),
        ),
        "stands": [
            ((-2.02, 0.0, 0.0), (-2.02, 0.0, 0.83), 0.012),
            ((-1.22, 0.0, 0.0), (-1.22, 0.0, 0.83), 0.012),
            ((-2.06, 0.0, 0.80), (-1.18, 0.0, 0.80), 0.012),
            ((-0.24, 0.0, 0.0), (-0.24, 0.0, 0.28), 0.010),
            ((-0.24, 0.0, 0.28), (-0.08, 0.0, 0.28), 0.016),
        ],
        "placements": [
            ("single_block", (-1.84, 0.0, 0.80), -22.0),
            ("double_block", (-1.42, 0.0, 0.80), -28.0),
            ("deadeye_pair", (-0.94, 0.0, 0.0), -18.0),
            ("cleat",        (-0.50, -0.05, 0.0), -25.0),
            ("belaying_pin", (-0.12, 0.0, 0.30), 0.0),
            ("rope_coil",    (0.32, -0.05, 0.0), 15.0),
            ("bucket",       (0.84, 0.0, 0.0), -20.0),
            ("lantern",      (1.22, -0.04, 0.0), 15.0),
            ("barrel",       (1.74, 0.0, 0.0), -35.0),
            ("grating",      (2.72, 0.0, 0.0), -18.0),
        ],
    },
    "quay": {
        "title": "BATCH 2 QUAY PROPS -- 1:1 SCALE LINEUP (vs 1.80 m FIGURE) | REAL SHARED PBR SURFACES",
        "size": (1800, 760),
        "human_x": -5.20,
        "max_tick": 2.4,
        "cam": ((0.05, -13.8, 2.20), (0.05, 0.0, 1.02), 40.0),
        "lights": (
            ((-6.5, -10.0, 8.0), (0.0, 0.0, 0.8), 4.0, 4200, (1.0, 0.96, 0.89)),
            ((7.5, -6.5, 5.5), (0.0, 0.0, 0.8), 6.0, 1400, (0.82, 0.90, 1.0)),
            ((0.0, 8.0, 4.8), (0.0, 0.0, 0.8), 6.0, 1500, (0.95, 0.97, 1.0)),
        ),
        "placements": [
            ("mooring_post",    (-4.25,  0.00, 0.0), -20.0),
            ("iron_ring",       (-3.45, -0.35, 0.0), -25.0),
            ("chest",           (-2.45,  0.05, 0.0), -22.0),
            ("sack",            (-1.35, -0.15, 0.0), -15.0),
            ("net_with_floats", (-0.15,  0.05, 0.0), -18.0),
            ("oars",            ( 0.80, -0.95, 0.0),  12.0),
            ("handcart",        ( 1.95,  0.25, 0.0), -35.0),
            ("ladder",          ( 3.50,  0.20, 0.0), -18.0),
            ("anchor",          ( 4.95,  0.05, 0.0), -30.0),
        ],
    },
    "ship": {
        "title": "BATCH 3 SHIP HERO FITTINGS -- 1:1 SCALE LINEUP (vs 1.80 m FIGURE) | REAL SHARED PBR SURFACES",
        "size": (1800, 720),
        "human_x": -5.65,
        "max_tick": 2.4,
        "cam": ((0.35, -16.8, 2.75), (0.35, 0.0, 1.15), 36.0),
        "lights": (
            ((-5.5, -9.5, 7.2), (0.35, 0.0, 1.15), 6.0, 4200, (1.0, 0.96, 0.89)),
            ((8.0, -6.5, 4.2), (0.35, 0.0, 1.15), 7.0, 1400, (0.82, 0.90, 1.0)),
            ((1.5, 8.0, 5.5), (0.35, 0.0, 1.15), 6.0, 1500, (0.98, 0.99, 1.0)),
        ),
        "placements": [
            ("ships_bell",     (-4.30, 0.0, 0.0), 0.0),
            ("wheel",          (-2.75, 0.0, 0.0), 14.0),
            ("binnacle",       (-1.20, 0.0, 0.0), 9.0),
            ("capstan",        ( 0.20, 0.0, 0.0), 0.0),
            ("pump",           ( 1.55, 0.0, 0.0), -20.0),
            ("boat_hook",      ( 2.55, 0.0, 0.0), 0.0),
            ("boat_on_chocks", ( 4.95, 0.10, 0.0), 81.0),
        ],
    },
    "interior": {
        "title": "BATCH 4 INTERIOR & ARCHITECTURE -- 1:1 SCALE LINEUP (vs 1.80 m FIGURE) | REAL SHARED PBR SURFACES",
        "size": (1800, 720),
        "human_x": -6.20,
        "max_tick": 2.4,
        "cam": ((-0.05, -18.2, 1.85), (-0.05, 0.0, 0.98), 44.0),
        "lights": (
            ((-8.0, -11.0, 8.5), (0.0, 0.0, 0.9), 5.0, 5600, (1.0, 0.96, 0.89)),
            ((9.0, -7.5, 6.0), (0.0, 0.0, 0.9), 7.0, 1800, (0.82, 0.90, 1.0)),
            ((0.0, 9.0, 5.5), (0.0, 0.0, 0.9), 7.0, 1900, (0.95, 0.97, 1.0)),
        ),
        "placements": [
            ("workbench",       (-4.75, 0.0, 0.0), 164.0),
            ("plank_table",     (-2.80, 0.0, 0.0), 166.0),
            ("timber_bench",    (-1.05, 0.10, 0.0), 164.0),
            ("stool",           ( 0.02, 0.15, 0.0), 180.0),
            ("shelving_rack",   ( 1.05, 0.0, 0.0), 165.0),
            ("door_plank",      ( 2.38, 0.0, 0.0), 170.0),
            ("window_shutter",  ( 4.02, 0.0, 0.52), 172.0),
            ("hearth_surround", ( 6.02, 0.0, 0.0), 168.0),
        ],
    },
    "harbor": {
        "title": "BATCH 5 HARBOR & VILLAGE KEEPS -- 1:1 SCALE LINEUP (vs 1.80 m FIGURE) | REAL SHARED PBR SURFACES",
        "size": (1600, 740),
        "human_x": -2.45,
        "max_tick": 2.4,
        "cam": ((0.10, -8.8, 1.65), (0.10, 0.0, 1.15), 42.0),
        "lights": (
            ((-4.5, -7.0, 6.0), (0.1, 0.0, 1.0), 3.5, 2400, (1.0, 0.96, 0.89)),
            ((5.5, -4.5, 4.2), (0.1, 0.0, 1.0), 5.0, 820, (0.82, 0.90, 1.0)),
            ((0.2, 6.0, 4.0), (0.1, 0.0, 1.0), 4.5, 900, (0.96, 0.98, 1.0)),
        ),
        "placements": [
            ("lobster_creel",    (-1.45, -0.15, 0.0), -26.0),
            ("pier_piling_bent", ( 0.45,  0.05, 0.0), -16.0),
            ("village_signpost", ( 2.55,  0.00, 0.0), -20.0),
        ],
    },
    "gun_crew": {
        "title": "BATCH 6 GUN-CREW TOOLS (9 PROPS) -- 1:1 SCALE LINEUP (vs 1.80 m FIGURE) | REAL SHARED PBR SURFACES",
        "size": (1800, 760),
        "human_x": -2.95,
        "max_tick": 2.4,
        "cam": ((0.35, -10.8, 1.65), (0.35, 0.0, 1.15), 40.0),
        "lights": (
            ((-5.0, -8.0, 6.5), (0.35, 0.0, 1.0), 3.8, 3200, (1.0, 0.96, 0.89)),
            ((6.0, -5.0, 4.5), (0.35, 0.0, 1.0), 5.5, 1100, (0.82, 0.90, 1.0)),
            ((0.35, 6.5, 4.2), (0.35, 0.0, 1.0), 5.0, 1200, (0.95, 0.97, 1.0)),
        ),
        "placements": [
            ("rammer",      (-2.10, 0.0, 0.0), -18.0),
            ("sponge",      (-1.65, 0.0, 0.0), -20.0),
            ("worm",        (-1.20, 0.0, 0.0), -24.0),
            ("handspike",   (-0.74, 0.0, 0.0), -26.0),
            ("powder_box",  (-0.18, -0.05, 0.0), -28.0),
            ("wad_basket",  ( 0.46, 0.0, 0.0), -20.0),
            ("match_tub",   ( 1.12, 0.0, 0.0), -22.0),
            ("shot_rack",   ( 1.98, -0.08, 0.0), -16.0),
            ("gun_tackles", ( 3.22, 0.0, 0.0), -18.0),
        ],
    },
    "land": {
        "title": "BATCH 7 FIXED LAND & COAST PROPS (6 PROPS) -- 1:1 SCALE LINEUP (vs 1.80 m FIGURE) | REAL SHARED PBR SURFACES",
        "size": (1800, 760),
        "human_x": -5.90,
        "max_tick": 2.4,
        "cam": ((0.40, -15.4, 2.55), (0.40, 0.15, 0.98), 35.0),
        "lights": (
            ((-7.0, -10.5, 8.2), (0.40, 0.15, 0.95), 4.5, 4800, (1.0, 0.96, 0.89)),
            ((8.0, -7.0, 5.8), (0.40, 0.15, 0.95), 6.5, 1600, (0.82, 0.90, 1.0)),
            ((0.40, 8.5, 5.2), (0.40, 0.15, 0.95), 6.0, 1700, (0.95, 0.97, 1.0)),
        ),
        "placements": [
            ("fence",      (-4.05, 0.20, 0.0), 10.0),
            ("gate",       (-1.88, 0.05, 0.0), 14.0),
            ("trough",     (-0.28, -0.15, 0.0), -18.0),
            ("cart",       ( 1.38, -0.10, 0.0), -52.0),
            ("well",       ( 3.18, 0.30, 0.0), -20.0),
            ("beach_boat", ( 5.58, 0.30, 0.0), -62.0),
        ],
    },
}

# Close-up camera parameters: (yaw_deg, pitch_deg, dist_m, focus_offset_xyz, lens_mm)
CLOSEUP_VIEWS: dict[str, tuple[float, float, float, tuple[float, float, float], float]] = {
    # Deck
    "single_block": (-32, 14, 0.66, (0.0, 0.0, 0.0), 55.0),
    "double_block": (-34, 14, 0.78, (0.0, 0.0, 0.0), 55.0),
    "deadeye_pair": (-26, 10, 1.78, (0.0, 0.0, 0.0), 55.0),
    "cleat":        (-34, 24, 0.64, (0.0, 0.0, 0.0), 55.0),
    "belaying_pin": (-30, 14, 0.68, (0.0, 0.0, 0.0), 55.0),
    "rope_coil":    (-25, 36, 0.92, (0.0, 0.0, 0.0), 55.0),
    "bucket":       (-32, 22, 0.76, (0.0, 0.0, 0.0), 55.0),
    "lantern":      (-26, 14, 0.76, (0.0, 0.0, 0.0), 55.0),
    "barrel":       (-34, 16, 1.42, (0.0, 0.0, 0.0), 55.0),
    "grating":      (-32, 34, 1.80, (0.0, 0.0, 0.0), 55.0),
    # Quay
    "mooring_post":    (-28, 18, 1.52, (0.0, 0.0, 0.02), 52.0),
    "iron_ring":       (-34, 38, 0.72, (0.0, 0.02, 0.0), 52.0),
    "chest":           (-30, 22, 1.48, (0.0, 0.0, 0.02), 52.0),
    "sack":            (-24, 16, 1.15, (0.0, 0.0, 0.02), 52.0),
    "net_with_floats": (-26, 38, 1.50, (0.0, 0.0, 0.02), 52.0),
    "oars":            (-44, 34, 2.75, (0.0, 0.0, 0.0), 52.0),
    "handcart":        (-38, 22, 2.30, (0.0, -0.05, 0.04), 52.0),
    "ladder":          (-28, 12, 3.30, (0.0, 0.0, 0.0), 52.0),
    "anchor":          (-68, 20, 2.95, (0.0, 0.0, 0.02), 52.0),
    # Ship (hero detail close-ups)
    "ships_bell":     (33, 8,  0.70, (0.0, 0.0, -0.02), 46.0),
    "wheel":          (31, 18, 0.90, (0.0, -0.18, 0.16), 44.0),
    "binnacle":       (-20, 22, 0.62, (-0.16, -0.05, 0.40), 44.0),
    "capstan":        (40, 25, 0.95, (0.0, 0.0, 0.24), 44.0),
    "pump":           (44, 20, 0.82, (0.0, -0.12, 0.32), 44.0),
    "boat_on_chocks": (38, 24, 2.68, (0.0, 0.25, 0.0), 44.0),
    "boat_hook":      (10, 6,  0.58, (0.02, 0.0, 1.28), 44.0),
    # Interior (front faces +Y in Blender, so yaw +155..+160 views front!)
    "workbench":       (152, 18, 1.95, (-0.18, 0.05, 0.02), 48.0),
    "plank_table":     (150, 20, 2.15, (0.0, 0.0, 0.0), 48.0),
    "timber_bench":    (148, 20, 1.60, (0.0, 0.0, 0.0), 48.0),
    "stool":           (152, 22, 0.85, (0.0, 0.0, 0.02), 48.0),
    "shelving_rack":   (154, 12, 2.30, (0.0, 0.0, 0.0), 48.0),
    "door_plank":      (158,  8, 2.35, (0.0, 0.0, 0.0), 48.0),
    "window_shutter":  (160, 10, 2.15, (0.0, 0.08, 0.0), 48.0),
    "hearth_surround": (158, 12, 2.25, (0.0, 0.05, 0.0), 48.0),
    # Harbor
    "lobster_creel":    (-32, 22, 1.15, (0.0, 0.0, 0.02), 52.0),
    "pier_piling_bent": (-26, 12, 3.65, (0.0, 0.0, 0.08), 48.0),
    "village_signpost": (-26, 10, 2.95, (0.12, -0.08, 0.15), 48.0),
}


def _find_glb(raw_root: Path, batch: str, prop_name: str) -> Path:
    for cand in (raw_root / batch / f"{prop_name}.glb", raw_root / f"{prop_name}.glb"):
        if cand.exists():
            return cand
    raise FileNotFoundError(f"Could not find {prop_name}.glb under {raw_root}")


def render_lineup(batch: str, prop_order: list[str], raw_root: Path, out_jpg: Path, samples: int) -> None:
    cfg = LINEUP_CONFIGS.get(batch)
    if cfg is not None:
        w, h = cfg["size"]
        _setup_cycles(w, h, samples)
        _add_ground_plane(size_x=32.0, size_y=18.0, z=0.0)
        _add_human_scale_silhouette(x_pos=cfg["human_x"], max_tick=cfg["max_tick"])
        for p0, p1, r in cfg.get("stands", []):
            _add_display_stand(p0, p1, r=r)
        for name, loc, rot_deg in cfg["placements"]:
            _import_lod0_from_glb(_find_glb(raw_root, batch, name), loc=loc, rot_z=math.radians(rot_deg))
        for li_idx, (loc, tgt, sz, en, col) in enumerate(cfg["lights"]):
            _add_area_light(f"Light_{li_idx}", loc, tgt, size=sz, energy=en, color=col)
        cam_loc, cam_tgt, lens = cfg["cam"]
        _set_camera(cam_loc, cam_tgt, lens=lens)
        title = cfg["title"]
        footer_names = [p[0] for p in cfg["placements"]]
    else:
        # Automatic scale-aware lineup layout for pluggable future batches (e.g. gun_crew, land).
        w, h = 1800, 740
        _setup_cycles(w, h, samples)
        _add_ground_plane(size_x=32.0, size_y=18.0, z=0.0)
        spacing = 1.45
        start_x = -0.5 * spacing * len(prop_order)
        _add_human_scale_silhouette(x_pos=start_x - 1.0, max_tick=2.4)
        for idx, name in enumerate(prop_order):
            _import_lod0_from_glb(_find_glb(raw_root, batch, name), loc=(start_x + idx * spacing, 0.0, 0.0), rot_z=math.radians(-20.0))
        span = max(6.0, spacing * (len(prop_order) + 2))
        _add_area_light("Key", (-span * 0.5, -span * 0.8, span * 0.6), (0.0, 0.0, 0.9), size=4.0, energy=2600, color=(1.0, 0.96, 0.89))
        _add_area_light("Fill", (span * 0.6, -span * 0.5, span * 0.4), (0.0, 0.0, 0.9), size=6.0, energy=950, color=(0.82, 0.90, 1.0))
        _add_area_light("Rim", (0.0, span * 0.6, span * 0.4), (0.0, 0.0, 0.9), size=5.0, energy=1100, color=(0.95, 0.97, 1.0))
        _set_camera((0.0, -span * 1.15, 1.85), (0.0, 0.0, 0.95), lens=42.0)
        title = f"BATCH {batch.upper()} PROPS -- 1:1 SCALE LINEUP (vs 1.80 m FIGURE) | REAL SHARED PBR SURFACES"
        footer_names = prop_order

    with tempfile.NamedTemporaryFile(suffix=".png", delete=False) as tf:
        tmp_png = Path(tf.name)
    bpy.context.scene.render.filepath = str(tmp_png)
    bpy.ops.render.render(write_still=True)
    img = cv2.imread(str(tmp_png))
    tmp_png.unlink(missing_ok=True)

    cv2.rectangle(img, (0, 0), (w, 44), (20, 24, 30), -1)
    cv2.putText(img, title, (22, 29), cv2.FONT_HERSHEY_SIMPLEX, 0.62, (236, 240, 244), 2, cv2.LINE_AA)
    cv2.rectangle(img, (0, h - 38), (w, h), (20, 24, 30), -1)
    footer = "Left to right:  1.80m Scale | " + " | ".join(footer_names)
    cv2.putText(img, footer, (22, h - 13), cv2.FONT_HERSHEY_SIMPLEX, 0.47, (218, 224, 230), 1, cv2.LINE_AA)

    out_jpg.parent.mkdir(parents=True, exist_ok=True)
    cv2.imwrite(str(out_jpg), img, [int(cv2.IMWRITE_JPEG_QUALITY), 80])


def render_closeups(
    batch: str,
    prop_order: list[str],
    raw_root: Path,
    out_jpg: Path,
    summary_map: dict[str, dict],
    samples: int,
) -> None:
    n = len(prop_order)
    cols = 5 if n >= 10 else (4 if n in (7, 8) else (3 if n in (3, 5, 6, 9) else min(4, n)))
    rows = math.ceil(n / cols)
    tile_w, tile_h = (400, 380) if cols >= 4 else (460, 420)
    tiles: list[np.ndarray] = []

    with tempfile.TemporaryDirectory(prefix=f"props-cu-{batch}-") as td:
        tmp_png = Path(td) / "tile.png"
        for name in prop_order:
            _setup_cycles(tile_w, tile_h, samples)
            kept = _import_lod0_from_glb(_find_glb(raw_root, batch, name))

            bmin = Vector((1e9, 1e9, 1e9))
            bmax = Vector((-1e9, -1e9, -1e9))
            for o in kept:
                for corner in o.bound_box:
                    wc = o.matrix_world @ Vector(corner)
                    bmin.x, bmin.y, bmin.z = min(bmin.x, wc.x), min(bmin.y, wc.y), min(bmin.z, wc.z)
                    bmax.x, bmax.y, bmax.z = max(bmax.x, wc.x), max(bmax.y, wc.y), max(bmax.z, wc.z)

            center = (bmin + bmax) * 0.5
            extent = (bmax - bmin).length
            if bmin.z >= -0.015:
                _add_ground_plane(size_x=max(5.0, extent * 3.0), size_y=max(5.0, extent * 3.0), z=0.0)

            if name in CLOSEUP_VIEWS:
                yaw_deg, pitch_deg, dist, focus_off, lens = CLOSEUP_VIEWS[name]
                target = center + Vector(focus_off)
            else:
                yaw_deg, pitch_deg = -30.0, 18.0
                dist = max(0.65, extent * 1.45)
                target = center
                lens = 50.0

            yaw = math.radians(yaw_deg)
            pitch = math.radians(pitch_deg)
            cam_loc = target + Vector((
                math.sin(yaw) * math.cos(pitch) * dist,
                -math.cos(yaw) * math.cos(pitch) * dist,
                math.sin(pitch) * dist,
            ))

            # Light relative to camera direction so front-facing props (e.g. interior) are crisply lit
            cam_dir = (cam_loc - target).normalized()
            side = cam_dir.cross(Vector((0.0, 0.0, 1.0)))
            if side.length < 1e-4:
                side = Vector((1.0, 0.0, 0.0))
            side.normalize()
            key_loc = target + cam_dir * (dist * 1.35) - side * (dist * 1.05) + Vector((0.0, 0.0, dist * 1.25))
            fill_loc = target + cam_dir * (dist * 0.85) + side * (dist * 1.35) + Vector((0.0, 0.0, dist * 0.45))
            rim_loc = target - cam_dir * (dist * 1.30) + side * (dist * 0.40) + Vector((0.0, 0.0, dist * 1.10))

            _add_area_light("Key", key_loc, target, size=dist * 0.95, energy=48 * dist * dist + 18, color=(1.0, 0.96, 0.89))
            _add_area_light("Fill", fill_loc, target, size=dist * 1.40, energy=18 * dist * dist + 9, color=(0.82, 0.90, 1.0))
            _add_area_light("Rim", rim_loc, target, size=dist * 1.05, energy=28 * dist * dist + 12, color=(0.98, 0.99, 1.0))
            _set_camera(cam_loc, target, lens=lens)

            bpy.context.scene.render.filepath = str(tmp_png)
            bpy.ops.render.render(write_still=True)
            tile = cv2.imread(str(tmp_png))

            info = summary_map.get(name, {})
            tris = info.get("tris", {})
            dims = info.get("dims_m_xyz", [0.0, 0.0, 0.0])
            hulls = info.get("hulls", 0)
            t0 = tris.get("0", tris.get(0, 0))
            t1 = tris.get("1", tris.get(1, 0))
            t2 = tris.get("2", tris.get(2, 0))

            cv2.rectangle(tile, (0, tile_h - 52), (tile_w, tile_h), (20, 24, 30), -1)
            cv2.putText(
                tile,
                f"{name}  ({dims[0]*100:.0f}x{dims[1]*100:.0f}x{dims[2]*100:.0f} cm)",
                (10, tile_h - 29),
                cv2.FONT_HERSHEY_SIMPLEX,
                0.50,
                (240, 242, 246),
                1,
                cv2.LINE_AA,
            )
            cv2.putText(
                tile,
                f"LOD0/1/2: {t0}/{t1}/{t2} tris | {hulls} hull(s)",
                (10, tile_h - 9),
                cv2.FONT_HERSHEY_SIMPLEX,
                0.42,
                (180, 195, 210),
                1,
                cv2.LINE_AA,
            )
            cv2.rectangle(tile, (0, 0), (tile_w - 1, tile_h - 1), (48, 54, 64), 1)
            tiles.append(tile)

    sheet = np.full((rows * tile_h, cols * tile_w, 3), (24, 28, 34), dtype=np.uint8)
    for r in range(rows):
        row_tiles = tiles[r * cols : (r + 1) * cols]
        x_off = ((cols - len(row_tiles)) * tile_w) // 2
        for c_idx, tile in enumerate(row_tiles):
            y0 = r * tile_h
            x0 = x_off + c_idx * tile_w
            sheet[y0 : y0 + tile_h, x0 : x0 + tile_w] = tile

    out_jpg.parent.mkdir(parents=True, exist_ok=True)
    cv2.imwrite(str(out_jpg), sheet, [int(cv2.IMWRITE_JPEG_QUALITY), 80])


def main() -> int:
    registry = discover_batches()
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--batch", choices=[*registry.keys(), "all"], default="all")
    parser.add_argument("--raw-root", type=Path, default=REPO_ROOT / "out" / "props")
    parser.add_argument("--renders-dir", type=Path, default=RENDERS_DIR)
    parser.add_argument("--summary", type=Path, default=None)
    parser.add_argument("--samples", type=int, default=16)
    parser.add_argument("--skip-existing", action="store_true", help="Skip rendering sheets that already exist.")
    args = parser.parse_args()

    summary_map: dict[str, dict] = {}
    if args.summary and args.summary.exists():
        for entry in json.loads(args.summary.read_text(encoding="utf-8")):
            summary_map[entry["name"]] = entry

    batches = list(registry.keys()) if args.batch == "all" else [args.batch]
    for batch in batches:
        order, _ = registry[batch]
        lineup_jpg = args.renders_dir / f"{batch}_lineup.jpg"
        closeups_jpg = args.renders_dir / f"{batch}_closeups.jpg"
        if not (args.skip_existing and lineup_jpg.exists()):
            render_lineup(batch, order, args.raw_root, lineup_jpg, samples=args.samples)
        if not (args.skip_existing and closeups_jpg.exists()):
            render_closeups(batch, order, args.raw_root, closeups_jpg, summary_map, samples=args.samples)
        print(
            f"Rendered {batch:<9}: {lineup_jpg.name} ({lineup_jpg.stat().st_size/1024:.1f} KB), "
            f"{closeups_jpg.name} ({closeups_jpg.stat().st_size/1024:.1f} KB)"
        )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
