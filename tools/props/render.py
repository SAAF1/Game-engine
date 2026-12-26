#!/usr/bin/env python3
"""Headless Blender Cycles CPU renderer for deck_lineup.jpg and deck_closeups.jpg.

Loads the exported prop GLBs, binds the real shared scans from assets/surfaces/scans/
(matching surface.json grading) for realistic visual inspection, renders both sheets,
and saves compressed JPGs.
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
from mathutils import Euler, Matrix, Vector

HERE = Path(__file__).resolve().parent
REPO_ROOT = HERE.parents[1]
SURFACES_DIR = REPO_ROOT / "assets" / "surfaces"
if str(HERE) not in sys.path:
    sys.path.insert(0, str(HERE))

from deck import DECK_ORDER  # noqa: E402
from deck.common import MATERIAL_TINTS, read_surface  # noqa: E402


def _setup_cycles(width: int, height: int, samples: int) -> bpy.types.Scene:
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = samples
    scene.cycles.use_denoising = True
    scene.cycles.max_bounces = 6
    scene.cycles.diffuse_bounces = 3
    scene.cycles.glossy_bounces = 3
    scene.render.resolution_x = width
    scene.render.resolution_y = height
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = "PNG"
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.exposure = 0.15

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
    lens: float = 55.0,
) -> bpy.types.Object:
    cam_data = bpy.data.cameras.new("Cam")
    cam_data.lens = lens
    cam_data.clip_start = 0.01
    cam_data.clip_end = 100.0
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
    """Attach the real assets/surfaces/scans/*.webp PBR maps + tint onto a surface:<name> material."""
    name = mat.name
    if not name.startswith("surface:"):
        return
    # Strip Blender's optional .001 deduplication suffix if present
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

    if diff_p.exists():
        tex_c = nt.nodes.new("ShaderNodeTexImage")
        tex_c.image = _load_image_cached(diff_p, non_color=False)
        nt.links.new(uv_node.outputs["UV"], tex_c.inputs["Vector"])

        hsv = nt.nodes.new("ShaderNodeHueSaturation")
        hsv.inputs["Saturation"].default_value = sat
        nt.links.new(tex_c.outputs["Color"], hsv.inputs["Color"])

        # Multiply by combined surface tint & variant baseColorFactor (clamped sensibly for Cycles)
        mult = nt.nodes.new("ShaderNodeMix")
        mult.data_type = "RGBA"
        mult.blend_type = "MULTIPLY"
        mult.inputs["Factor"].default_value = 1.0
        combined = [min(1.0, surf_tint[i] * mat_tint[i] * 0.55) for i in range(3)]
        mult.inputs[7].default_value = (*combined, 1.0)
        nt.links.new(hsv.outputs["Color"], mult.inputs[6])
        nt.links.new(mult.outputs[2], bsdf.inputs["Base Color"])
    else:
        bsdf.inputs["Base Color"].default_value = (*mat_tint, 1.0)

    # Metallic & Roughness from ARM scan remapped by surface.json [low, high]
    rough_lo, rough_hi = surf.get("roughness", [0.35, 0.85])
    metal = float(surf.get("metal", 0.0))
    if clean == "surface:iron/glass":
        # Translucent-looking oiled horn / thick maritime glass in Cycles preview so interior candle shows clearly
        bsdf.inputs["Base Color"].default_value = (0.76, 0.84, 0.85, 1.0)
        bsdf.inputs["Roughness"].default_value = 0.14
        bsdf.inputs["Metallic"].default_value = 0.0
        if "Transmission Weight" in bsdf.inputs:
            bsdf.inputs["Transmission Weight"].default_value = 0.84
        if "IOR" in bsdf.inputs:
            bsdf.inputs["IOR"].default_value = 1.48
        if "Alpha" in bsdf.inputs:
            bsdf.inputs["Alpha"].default_value = 0.42
    elif arm_p.exists():
        tex_a = nt.nodes.new("ShaderNodeTexImage")
        tex_a.image = _load_image_cached(arm_p, non_color=True)
        nt.links.new(uv_node.outputs["UV"], tex_a.inputs["Vector"])

        sep = nt.nodes.new("ShaderNodeSeparateColor")
        nt.links.new(tex_a.outputs["Color"], sep.inputs["Color"])

        mr = nt.nodes.new("ShaderNodeMapRange")
        mr.inputs["To Min"].default_value = rough_lo
        mr.inputs["To Max"].default_value = rough_hi
        nt.links.new(sep.outputs["Green"], mr.inputs["Value"])
        nt.links.new(mr.outputs["Result"], bsdf.inputs["Roughness"])
        bsdf.inputs["Metallic"].default_value = metal
    else:
        bsdf.inputs["Roughness"].default_value = 0.5 * (rough_lo + rough_hi)
        bsdf.inputs["Metallic"].default_value = metal

    if nor_p.exists() and clean != "surface:iron/glass":
        tex_n = nt.nodes.new("ShaderNodeTexImage")
        tex_n.image = _load_image_cached(nor_p, non_color=True)
        nt.links.new(uv_node.outputs["UV"], tex_n.inputs["Vector"])
        nmap = nt.nodes.new("ShaderNodeNormalMap")
        nmap.inputs["Strength"].default_value = 0.75
        nt.links.new(tex_n.outputs["Color"], nmap.inputs["Color"])
        nt.links.new(nmap.outputs["Normal"], bsdf.inputs["Normal"])


def _import_lod0_from_glb(glb_path: Path, loc=(0.0, 0.0, 0.0), rot_z: float = 0.0) -> list[bpy.types.Object]:
    """Import GLB, keep ONLY _LOD0 mesh objects, bind surface textures, place at loc/rot_z."""
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=str(glb_path))
    added = [o for o in bpy.data.objects if o not in before]

    kept: list[bpy.types.Object] = []
    # Detach world transforms & delete LOD1/LOD2/empties
    for o in added:
        if o.type == "MESH" and "_LOD0" in o.name:
            mw = o.matrix_world.copy()
            o.parent = None
            o.matrix_world = mw
            kept.append(o)
    for o in added:
        if o not in kept:
            bpy.data.objects.remove(o, do_unlink=True)

    # Apply placement transform via parent empty
    pivot = bpy.data.objects.new(f"pivot_{glb_path.stem}", None)
    pivot.location = Vector(loc)
    pivot.rotation_euler = Euler((0.0, 0.0, rot_z), "XYZ")
    bpy.context.collection.objects.link(pivot)

    for o in kept:
        o.parent = pivot
        for slot in o.material_slots:
            if slot.material is not None:
                _bind_surface_material(slot.material)
    return kept


def _add_ground_plane(size_x: float = 12.0, size_y: float = 8.0, z: float = 0.0) -> None:
    bm = bmesh.new()
    v0 = bm.verts.new((-size_x * 0.5, -size_y * 0.5, z))
    v1 = bm.verts.new((size_x * 0.5, -size_y * 0.5, z))
    v2 = bm.verts.new((size_x * 0.5, size_y * 0.5, z))
    v3 = bm.verts.new((-size_x * 0.5, size_y * 0.5, z))
    f = bm.faces.new([v0, v1, v2, v3])
    uv = bm.loops.layers.uv.new("UVMap")
    s = 1.5  # deck.surface.json size
    for l in f.loops:
        l[uv].uv = (l.vert.co.x / s, l.vert.co.y / s)
    me = bpy.data.meshes.new("DeckFloor")
    bm.to_mesh(me)
    bm.free()
    mat = bpy.data.materials.new("StudioFloor")
    if mat.node_tree is None:
        mat.use_nodes = True
    bsdf = mat.node_tree.nodes["Principled BSDF"]
    bsdf.inputs["Base Color"].default_value = (0.28, 0.25, 0.22, 1.0)
    bsdf.inputs["Roughness"].default_value = 0.78
    me.materials.append(mat)
    ob = bpy.data.objects.new("DeckFloor", me)
    bpy.context.collection.objects.link(ob)


def _add_human_scale_silhouette(x_pos: float) -> None:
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
        ob = bpy.data.objects.new(name, me)
        bpy.context.collection.objects.link(ob)

    def capsule(p0, p1, r0, r1, segs=16):
        bm = bmesh.new()
        v0, v1 = Vector(p0), Vector(p1)
        axis = v1 - v0
        length = axis.length
        up = axis.normalized()
        ref = Vector((0, 1, 0)) if abs(up.y) < 0.9 else Vector((1, 0, 0))
        u = ref.cross(up).normalized()
        w = up.cross(u).normalized()
        rings = []
        for t, r in ((0.0, r0 * 0.7), (0.04, r0), (0.96, r1), (1.0, r1 * 0.7)):
            c = v0 + axis * t
            rings.append([bm.verts.new(c + (u * math.cos(2 * math.pi * k / segs) + w * math.sin(2 * math.pi * k / segs)) * r) for k in range(segs)])
        for i in range(len(rings) - 1):
            for k in range(segs):
                kn = (k + 1) % segs
                f = bm.faces.new([rings[i][k], rings[i][kn], rings[i + 1][kn], rings[i + 1][k]])
                f.smooth = True
        bm.faces.new(list(reversed(rings[0])))
        bm.faces.new(rings[-1])
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        return bm

    # Accurate 1.80 m adult male sailor proportions (feet at z=0.0, crown at z=1.80)
    # Boots / feet
    for sx in (-0.11, 0.11):
        add_part(f"leg_{sx}", capsule((x_pos + sx, 0.0, 0.0), (x_pos + sx * 0.85, 0.0, 0.88), 0.058, 0.088))
    # Pelvis & Torso
    add_part("pelvis", capsule((x_pos, 0.0, 0.84), (x_pos, 0.0, 1.04), 0.165, 0.155))
    add_part("torso", capsule((x_pos, 0.0, 1.02), (x_pos, 0.0, 1.48), 0.150, 0.215))
    # Arms slightly relaxed at sides
    for sx in (-1.0, 1.0):
        add_part(f"uarm_{sx}", capsule((x_pos + sx * 0.22, 0.0, 1.43), (x_pos + sx * 0.26, 0.0, 1.12), 0.055, 0.046))
        add_part(f"farm_{sx}", capsule((x_pos + sx * 0.26, 0.0, 1.12), (x_pos + sx * 0.28, -0.02, 0.80), 0.045, 0.036))
    # Neck & Head (crown at exactly z = 1.80 m)
    add_part("neck", capsule((x_pos, 0.0, 1.48), (x_pos, 0.0, 1.58), 0.062, 0.056))
    bm_head = bmesh.new()
    bmesh.ops.create_uvsphere(bm_head, u_segments=20, v_segments=12, radius=1.0)
    for v in bm_head.verts:
        v.co.x = x_pos + v.co.x * 0.090
        v.co.y = v.co.y * 0.105
        v.co.z = 1.685 + v.co.z * 0.115  # top at 1.685 + 0.115 = 1.800 m!
    for f in bm_head.faces:
        f.smooth = True
    add_part("head", bm_head)

    # Vertical scale pole behind figure with 0.5 m / 1.0 m / 1.5 m / 1.8 m tick marks
    pole_x = x_pos - 0.36
    add_part("scale_pole", capsule((pole_x, 0.15, 0.0), (pole_x, 0.15, 1.80), 0.010, 0.010, segs=10))
    for z_tick in (0.5, 1.0, 1.5, 1.8):
        add_part(f"tick_{z_tick}", capsule((pole_x - 0.04, 0.15, z_tick), (pole_x + 0.08, 0.15, z_tick), 0.006, 0.006, segs=8))


def _add_display_stand(p0, p1, r=0.012) -> None:
    """Thin dark iron display bar so hanging props (blocks) and belaying pin are visibly supported."""
    mat = bpy.data.materials.new("DisplayStand")
    if mat.node_tree is None:
        mat.use_nodes = True
    bsdf = mat.node_tree.nodes["Principled BSDF"]
    bsdf.inputs["Base Color"].default_value = (0.10, 0.10, 0.11, 1.0)
    bsdf.inputs["Roughness"].default_value = 0.55
    bsdf.inputs["Metallic"].default_value = 0.5

    bm = bmesh.new()
    v0, v1 = Vector(p0), Vector(p1)
    axis = v1 - v0
    up = axis.normalized()
    ref = Vector((0, 1, 0)) if abs(up.y) < 0.9 else Vector((1, 0, 0))
    u = ref.cross(up).normalized()
    w = up.cross(u).normalized()
    segs = 12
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


def render_lineup(raw_dir: Path, out_jpg: Path, samples: int = 20) -> None:
    """Render all 10 deck props lined up at 1:1 scale beside a 1.8 m human silhouette."""
    w, h = 1920, 820
    _setup_cycles(w, h, samples)
    _add_ground_plane(size_x=18.0, size_y=10.0, z=0.0)

    # Human 1.8 m silhouette + meter scale pole on the left
    _add_human_scale_silhouette(x_pos=-2.65)

    # Place all 10 props left-to-right in clear 1:1 scale lineup
    rail_z = 0.80
    _add_display_stand((-2.02, 0.0, 0.0), (-2.02, 0.0, rail_z + 0.03), r=0.012)
    _add_display_stand((-1.22, 0.0, 0.0), (-1.22, 0.0, rail_z + 0.03), r=0.012)
    _add_display_stand((-2.06, 0.0, rail_z), (-1.18, 0.0, rail_z), r=0.012)

    # Small pinrail bracket holding the belaying pin at its collar (z = 0.30 m)
    _add_display_stand((-0.24, 0.0, 0.0), (-0.24, 0.0, 0.28), r=0.010)
    _add_display_stand((-0.24, 0.0, 0.28), (-0.08, 0.0, 0.28), r=0.016)

    placements = [
        ("single_block", (-1.84, 0.0, rail_z), -22.0, "single_block"),
        ("double_block", (-1.42, 0.0, rail_z), -28.0, "double_block"),
        ("deadeye_pair", (-0.94, 0.0, 0.0), -18.0, "deadeye_pair"),
        ("cleat",        (-0.50, -0.05, 0.0), -25.0, "cleat"),
        ("belaying_pin", (-0.12, 0.0, 0.30), 0.0, "belaying_pin"),
        ("rope_coil",    (0.32, -0.05, 0.0), 15.0, "rope_coil"),
        ("bucket",       (0.84, 0.0, 0.0), -20.0, "bucket"),
        ("lantern",      (1.22, -0.04, 0.0), 15.0, "lantern"),
        ("barrel",       (1.74, 0.0, 0.0), -35.0, "barrel"),
        ("grating",      (2.72, 0.0, 0.0), -18.0, "grating"),
    ]

    for name, loc, rot_deg, _ in placements:
        _import_lod0_from_glb(raw_dir / f"{name}.glb", loc=loc, rot_z=math.radians(rot_deg))

    # Crisp 3-point maritime daylight lighting
    _add_area_light("SunKey", (-4.0, -6.5, 5.2), (0.1, 0.0, 0.6), size=2.8, energy=1800, color=(1.0, 0.96, 0.89))
    _add_area_light("SkyFill", (4.5, -4.0, 3.6), (0.0, 0.0, 0.6), size=4.5, energy=550, color=(0.82, 0.90, 1.0))
    _add_area_light("Rim", (0.2, 5.0, 3.2), (0.0, 0.0, 0.6), size=4.0, energy=620, color=(0.95, 0.97, 1.0))

    # Framed to capture x in [-3.3, +3.5] and z in [-0.05, +2.0] with generous margin
    _set_camera(loc=(0.12, -9.2, 1.38), target=(0.12, 0.0, 0.86), lens=44.0)

    with tempfile.NamedTemporaryFile(suffix=".png", delete=False) as tf:
        tmp_png = Path(tf.name)
    bpy.context.scene.render.filepath = str(tmp_png)
    bpy.ops.render.render(write_still=True)

    img = cv2.imread(str(tmp_png))
    tmp_png.unlink(missing_ok=True)

    # Add clean header banner & human height label
    cv2.rectangle(img, (0, 0), (w, 46), (22, 26, 32), -1)
    cv2.putText(
        img,
        "BATCH 1 DECK PROPS — 1:1 REAL-METER SCALE LINEUP (vs 1.80 m SAILOR SILHOUETTE) | HEADLESS CYCLES CPU",
        (24, 30),
        cv2.FONT_HERSHEY_SIMPLEX,
        0.68,
        (235, 238, 242),
        2,
        cv2.LINE_AA,
    )
    cv2.rectangle(img, (0, h - 40), (w, h), (22, 26, 32), -1)
    footer = "Left to right:  1.80m Scale (0.5/1.0/1.5/1.8m ticks) | single_block | double_block | deadeye_pair | cleat | belaying_pin | rope_coil | bucket | lantern | barrel | grating"
    cv2.putText(img, footer, (24, h - 14), cv2.FONT_HERSHEY_SIMPLEX, 0.50, (220, 224, 230), 1, cv2.LINE_AA)

    out_jpg.parent.mkdir(parents=True, exist_ok=True)
    cv2.imwrite(str(out_jpg), img, [int(cv2.IMWRITE_JPEG_QUALITY), 84])


def render_closeups(raw_dir: Path, out_jpg: Path, summary_map: dict[str, dict], samples: int = 20) -> None:
    """Render 5x2 contact sheet of ~0.5 m heroic close-ups for every Batch-1 prop."""
    tile_w, tile_h = 420, 400
    tiles = []

    # Per-prop camera framing: (yaw_deg, pitch_deg, dist_override_or_None)
    # Small/medium props use ~0.5 m inspection distance; larger props pull back just enough to show full silhouette.
    view_cfg = {
        "single_block": (-32, 14, 0.66),
        "double_block": (-34, 14, 0.78),
        "deadeye_pair": (-26, 10, 1.78),
        "cleat":        (-34, 24, 0.64),
        "belaying_pin": (-30, 14, 0.68),
        "rope_coil":    (-25, 36, 0.92),
        "bucket":       (-32, 22, 0.76),
        "lantern":      (-26, 14, 0.76),
        "barrel":       (-34, 16, 1.42),
        "grating":      (-32, 34, 1.80),
    }

    with tempfile.TemporaryDirectory(prefix="props-cu-") as td:
        tmp_png = Path(td) / "tile.png"
        for name in DECK_ORDER:
            _setup_cycles(tile_w, tile_h, samples)
            kept = _import_lod0_from_glb(raw_dir / f"{name}.glb")

            # Compute exact world bounding box of LOD0
            bmin = Vector((1e9, 1e9, 1e9))
            bmax = Vector((-1e9, -1e9, -1e9))
            for o in kept:
                for corner in o.bound_box:
                    wc = o.matrix_world @ Vector(corner)
                    bmin.x, bmin.y, bmin.z = min(bmin.x, wc.x), min(bmin.y, wc.y), min(bmin.z, wc.z)
                    bmax.x, bmax.y, bmax.z = max(bmax.x, wc.x), max(bmax.y, wc.y), max(bmax.z, wc.z)

            center = (bmin + bmax) * 0.5
            # Place subtle ground plane at bottom of standing props
            if bmin.z >= -0.01:
                _add_ground_plane(size_x=4.0, size_y=4.0, z=0.0)

            yaw_deg, pitch_deg, dist = view_cfg[name]
            yaw = math.radians(yaw_deg)
            pitch = math.radians(pitch_deg)
            cam_loc = center + Vector((
                math.sin(yaw) * math.cos(pitch) * dist,
                -math.cos(yaw) * math.cos(pitch) * dist,
                math.sin(pitch) * dist,
            ))

            _add_area_light("Key", (center.x - dist * 1.1, center.y - dist * 1.4, center.z + dist * 1.3), center, size=dist * 0.9, energy=45 * dist * dist + 18, color=(1.0, 0.96, 0.89))
            _add_area_light("Fill", (center.x + dist * 1.5, center.y - dist * 0.8, center.z + dist * 0.4), center, size=dist * 1.4, energy=16 * dist * dist + 8, color=(0.82, 0.90, 1.0))
            _add_area_light("Rim", (center.x + dist * 0.4, center.y + dist * 1.5, center.z + dist * 1.1), center, size=dist * 1.0, energy=26 * dist * dist + 12, color=(0.98, 0.99, 1.0))
            _set_camera(cam_loc, center, lens=55.0)

            bpy.context.scene.render.filepath = str(tmp_png)
            bpy.ops.render.render(write_still=True)
            tile = cv2.imread(str(tmp_png))

            # Draw crisp caption bar
            info = summary_map.get(name, {})
            tris = info.get("tris", {})
            dims = info.get("dims_m_xyz", [0, 0, 0])
            hulls = info.get("hulls", 0)
            cv2.rectangle(tile, (0, tile_h - 54), (tile_w, tile_h), (20, 24, 30), -1)
            cv2.putText(
                tile,
                f"{name}   ({dims[0]*100:.0f}x{dims[1]*100:.0f}x{dims[2]*100:.0f} cm)",
                (12, tile_h - 30),
                cv2.FONT_HERSHEY_SIMPLEX,
                0.56,
                (240, 242, 246),
                1,
                cv2.LINE_AA,
            )
            cv2.putText(
                tile,
                f"LOD0/1/2: {tris.get('0', tris.get(0, 0))}/{tris.get('1', tris.get(1, 0))}/{tris.get('2', tris.get(2, 0))} tris | {hulls} hull(s)",
                (12, tile_h - 10),
                cv2.FONT_HERSHEY_SIMPLEX,
                0.44,
                (180, 195, 210),
                1,
                cv2.LINE_AA,
            )
            # Subtle 1px border between tiles
            cv2.rectangle(tile, (0, 0), (tile_w - 1, tile_h - 1), (48, 54, 64), 1)
            tiles.append(tile)

    row1 = np.hstack(tiles[:5])
    row2 = np.hstack(tiles[5:])
    sheet = np.vstack([row1, row2])
    out_jpg.parent.mkdir(parents=True, exist_ok=True)
    cv2.imwrite(str(out_jpg), sheet, [int(cv2.IMWRITE_JPEG_QUALITY), 84])


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--raw-dir", type=Path, required=True, help="Directory with generated deck prop GLBs.")
    parser.add_argument("--summary", type=Path, default=None, help="JSON build summary from make.py --json.")
    parser.add_argument("--lineup", type=Path, default=HERE / "deck_lineup.jpg")
    parser.add_argument("--closeups", type=Path, default=HERE / "deck_closeups.jpg")
    parser.add_argument("--samples", type=int, default=36)
    args = parser.parse_args()

    summary_map = {}
    if args.summary and args.summary.exists():
        for entry in json.loads(args.summary.read_text(encoding="utf-8")):
            summary_map[entry["name"]] = entry

    render_lineup(args.raw_dir, args.lineup, samples=args.samples)
    render_closeups(args.raw_dir, args.closeups, summary_map, samples=args.samples)
    print(f"Rendered {args.lineup} ({args.lineup.stat().st_size/1024:.1f} KB) and {args.closeups} ({args.closeups.stat().st_size/1024:.1f} KB)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
