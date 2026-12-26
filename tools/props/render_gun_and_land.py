#!/usr/bin/env python3
"""Headless Blender Cycles CPU PBR renderer for Gun-Crew (9 props) and Fixed Land (6 props) sheets.

Imports the exported prop GLBs, binds the REAL shared PBR texture scans from
`assets/surfaces/scans/*_{diff,nor,arm}.webp` with linear-light grading matching
`tools/cooker/src/surfaces.mjs`, and renders:
- `tools/props/gun_crew_lineup.jpg` & `tools/props/gun_crew_closeups.jpg`
- `tools/props/land_fixed_lineup.jpg` & `tools/props/land_fixed_closeups.jpg`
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
if str(HERE) not in sys.path:
    sys.path.insert(0, str(HERE))

from gun_crew import GUN_CREW_ORDER  # noqa: E402
from gun_crew.common import MATERIAL_TINTS, read_surface  # noqa: E402
from land import LAND_ORDER  # noqa: E402


def _setup_cycles(width: int, height: int, samples: int) -> bpy.types.Scene:
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = samples
    scene.cycles.use_denoising = True
    scene.cycles.max_bounces = 3
    scene.cycles.diffuse_bounces = 2
    scene.cycles.glossy_bounces = 2
    scene.render.resolution_x = width
    scene.render.resolution_y = height
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = "PNG"
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.exposure = -0.18

    world = bpy.data.worlds.new("MaritimeStudioWorld")
    scene.world = world
    if world.node_tree is None:
        world.use_nodes = True
    nt = world.node_tree
    bg = nt.nodes.get("Background")
    if bg:
        bg.inputs[0].default_value = (0.30, 0.36, 0.44, 1.0)
        bg.inputs[1].default_value = 0.48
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
    cam_data.clip_end = 150.0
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


def _bind_surface_material(mat: bpy.types.Material, uv_name: str = "UVMap") -> None:
    """Bind the real `assets/surfaces/scans/<scan>_{diff,nor,arm}.webp` PBR maps onto `surface:*`.

    Implements the exact linear-light grading formula of `tools/cooker/src/surfaces.mjs::grade()`:
      1. Linearize `diff.webp` (handled automatically by Cycles sRGB image texture).
      2. Desaturate toward luminance by `surface.color.saturation`.
      3. Multiply UNCLAMPED in linear space by `surface.color.tint` (critical for dark scans like
         `seaside_rock` tint [3.9, 3.95, 4.0] and `wood_planks_grey` tint [2.6, 2.35, 1.95]!).
      4. Clamp [0, 1], multiply by variant `MATERIAL_TINTS`, and accent crevices with ARM Red (AO).
      5. Remap ARM Green to `surface.roughness` [lo, hi], set `surface.metal`, attach `nor.webp`.
    """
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
    uv_node.uv_map = uv_name

    diff_p = scans_dir / f"{scan}_diff.webp"
    nor_p = scans_dir / f"{scan}_nor.webp"
    arm_p = scans_dir / f"{scan}_arm.webp"
    if not diff_p.exists():
        raise FileNotFoundError(f"Missing real PBR diffuse scan for {clean}: {diff_p}")

    mat_tint = MATERIAL_TINTS.get(clean, (1.0, 1.0, 1.0))
    surf_tint = surf.get("color", {}).get("tint", [1.0, 1.0, 1.0])
    sat = float(surf.get("color", {}).get("saturation", 1.0))

    # 1. Sample diffuse scan
    tex_c = nt.nodes.new("ShaderNodeTexImage")
    tex_c.image = _load_image_cached(diff_p, non_color=False)
    nt.links.new(uv_node.outputs["UV"], tex_c.inputs["Vector"])

    # 2. Exact linear luminance desaturation: gray + (c - gray) * sat
    bw = nt.nodes.new("ShaderNodeRGBToBW")
    nt.links.new(tex_c.outputs["Color"], bw.inputs["Color"])
    comb_gray = nt.nodes.new("ShaderNodeCombineColor")
    nt.links.new(bw.outputs["Val"], comb_gray.inputs["Red"])
    nt.links.new(bw.outputs["Val"], comb_gray.inputs["Green"])
    nt.links.new(bw.outputs["Val"], comb_gray.inputs["Blue"])

    desat = nt.nodes.new("ShaderNodeMix")
    desat.data_type = "RGBA"
    desat.blend_type = "MIX"
    desat.inputs["Factor"].default_value = max(0.0, min(1.0, sat))
    nt.links.new(comb_gray.outputs["Color"], desat.inputs[6])
    nt.links.new(tex_c.outputs["Color"], desat.inputs[7])

    # 3. Unclamped linear multiply by surface.color.tint (VectorMath avoids [0,1] clamping!)
    vmul_surf = nt.nodes.new("ShaderNodeVectorMath")
    vmul_surf.operation = "MULTIPLY"
    vmul_surf.inputs[1].default_value = (float(surf_tint[0]), float(surf_tint[1]), float(surf_tint[2]))
    nt.links.new(desat.outputs[2], vmul_surf.inputs[0])

    # Clamp to [0, 1] matching surfaces.mjs
    vmin = nt.nodes.new("ShaderNodeVectorMath")
    vmin.operation = "MINIMUM"
    vmin.inputs[1].default_value = (1.0, 1.0, 1.0)
    nt.links.new(vmul_surf.outputs["Vector"], vmin.inputs[0])

    # 4. Multiply by material variant baseColorFactor tint
    vmul_var = nt.nodes.new("ShaderNodeVectorMath")
    vmul_var.operation = "MULTIPLY"
    vmul_var.inputs[1].default_value = (float(mat_tint[0]), float(mat_tint[1]), float(mat_tint[2]))
    nt.links.new(vmin.outputs["Vector"], vmul_var.inputs[0])

    color_out = vmul_var.outputs["Vector"]

    # 5. ARM texture (Red = AO, Green = Roughness, Blue = Metal)
    rough_lo, rough_hi = surf.get("roughness", [0.35, 0.85])
    metal = float(surf.get("metal", 0.0))
    if arm_p.exists():
        tex_a = nt.nodes.new("ShaderNodeTexImage")
        tex_a.image = _load_image_cached(arm_p, non_color=True)
        nt.links.new(uv_node.outputs["UV"], tex_a.inputs["Vector"])

        sep = nt.nodes.new("ShaderNodeSeparateColor")
        nt.links.new(tex_a.outputs["Color"], sep.inputs["Color"])

        # Subtle AO crevice darkening (mix 1.0 -> AO by 0.50) so masonry joints & wood grain pop
        ao_mix = nt.nodes.new("ShaderNodeMath")
        ao_mix.operation = "MULTIPLY_ADD"
        ao_mix.inputs[1].default_value = 0.50
        ao_mix.inputs[2].default_value = 0.50
        nt.links.new(sep.outputs["Red"], ao_mix.inputs[0])

        ao_scale = nt.nodes.new("ShaderNodeVectorMath")
        ao_scale.operation = "SCALE"
        nt.links.new(color_out, ao_scale.inputs[0])
        nt.links.new(ao_mix.outputs["Value"], ao_scale.inputs["Scale"])
        color_out = ao_scale.outputs["Vector"]

        mr = nt.nodes.new("ShaderNodeMapRange")
        mr.inputs["To Min"].default_value = float(rough_lo)
        mr.inputs["To Max"].default_value = float(rough_hi)
        nt.links.new(sep.outputs["Green"], mr.inputs["Value"])
        nt.links.new(mr.outputs["Result"], bsdf.inputs["Roughness"])
    else:
        bsdf.inputs["Roughness"].default_value = 0.5 * (float(rough_lo) + float(rough_hi))

    nt.links.new(color_out, bsdf.inputs["Base Color"])
    bsdf.inputs["Metallic"].default_value = metal

    # 6. Normal map (Non-Color)
    if nor_p.exists():
        tex_n = nt.nodes.new("ShaderNodeTexImage")
        tex_n.image = _load_image_cached(nor_p, non_color=True)
        nt.links.new(uv_node.outputs["UV"], tex_n.inputs["Vector"])
        nmap = nt.nodes.new("ShaderNodeNormalMap")
        nmap.inputs["Strength"].default_value = 0.90
        nt.links.new(tex_n.outputs["Color"], nmap.inputs["Color"])
        nt.links.new(nmap.outputs["Normal"], bsdf.inputs["Normal"])


def _import_lod0_from_glb(
    glb_path: Path,
    loc: tuple[float, float, float] = (0.0, 0.0, 0.0),
    rot_z: float = 0.0,
) -> list[bpy.types.Object]:
    """Import GLB, keep ONLY _LOD0 mesh objects, bind real PBR scans, place at loc/rot_z."""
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
        uv_name = o.data.uv_layers[0].name if o.data.uv_layers else "UVMap"
        for slot in o.material_slots:
            if slot.material is not None:
                _bind_surface_material(slot.material, uv_name=uv_name)
    return kept


def _add_ground_plane(size_x: float = 24.0, size_y: float = 16.0, z: float = 0.0) -> None:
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
    bsdf.inputs["Base Color"].default_value = (0.30, 0.28, 0.25, 1.0)
    bsdf.inputs["Roughness"].default_value = 0.85
    me.materials.append(mat)
    bpy.context.collection.objects.link(bpy.data.objects.new("StudioFloor", me))


def _add_human_scale_silhouette(x_pos: float) -> None:
    """Clean 1.80 m tall human figure silhouette + vertical meter scale rod at x_pos, standing at z = 0."""
    mat = bpy.data.materials.new("ScaleMannequin")
    if mat.node_tree is None:
        mat.use_nodes = True
    bsdf = mat.node_tree.nodes["Principled BSDF"]
    bsdf.inputs["Base Color"].default_value = (0.16, 0.20, 0.25, 1.0)
    bsdf.inputs["Roughness"].default_value = 0.62

    def add_part(name: str, bm: bmesh.types.BMesh):
        me = bpy.data.meshes.new(name)
        bm.to_mesh(me)
        bm.free()
        me.materials.append(mat)
        bpy.context.collection.objects.link(bpy.data.objects.new(name, me))

    def capsule(p0, p1, r0, r1, segs=16):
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

    for sx in (-0.11, 0.11):
        add_part(f"leg_{sx}", capsule((x_pos + sx, 0.0, 0.0), (x_pos + sx * 0.85, 0.0, 0.88), 0.058, 0.088))
    add_part("pelvis", capsule((x_pos, 0.0, 0.84), (x_pos, 0.0, 1.04), 0.165, 0.155))
    add_part("torso", capsule((x_pos, 0.0, 1.02), (x_pos, 0.0, 1.48), 0.150, 0.215))
    for sx in (-1.0, 1.0):
        add_part(f"uarm_{sx}", capsule((x_pos + sx * 0.22, 0.0, 1.43), (x_pos + sx * 0.26, 0.0, 1.12), 0.055, 0.046))
        add_part(f"farm_{sx}", capsule((x_pos + sx * 0.26, 0.0, 1.12), (x_pos + sx * 0.28, -0.02, 0.80), 0.045, 0.036))
    add_part("neck", capsule((x_pos, 0.0, 1.48), (x_pos, 0.0, 1.58), 0.062, 0.056))
    bm_head = bmesh.new()
    bmesh.ops.create_uvsphere(bm_head, u_segments=20, v_segments=12, radius=1.0)
    for v in bm_head.verts:
        v.co.x = x_pos + v.co.x * 0.090
        v.co.y = v.co.y * 0.105
        v.co.z = 1.685 + v.co.z * 0.115  # exact 1.800 m crown
    for f in bm_head.faces:
        f.smooth = True
    add_part("head", bm_head)

    # Vertical scale pole behind figure with 0.5 / 1.0 / 1.5 / 1.8 / 2.5 m ticks
    pole_x = x_pos - 0.36
    add_part("scale_pole", capsule((pole_x, 0.15, 0.0), (pole_x, 0.15, 2.50), 0.011, 0.011, segs=10))
    for z_tick in (0.5, 1.0, 1.5, 1.8, 2.5):
        add_part(f"tick_{z_tick}", capsule((pole_x - 0.04, 0.15, z_tick), (pole_x + 0.09, 0.15, z_tick), 0.007, 0.007, segs=8))


def _render_lineup_sheet(
    raw_dir: Path,
    out_jpg: Path,
    placements: list[tuple[str, tuple[float, float, float], float]],
    human_x: float,
    cam_loc: tuple[float, float, float],
    cam_target: tuple[float, float, float],
    cam_lens: float,
    title: str,
    footer: str,
    samples: int,
) -> None:
    w, h = 1920, 820
    _setup_cycles(w, h, samples)
    _add_ground_plane(size_x=36.0, size_y=22.0, z=0.0)
    _add_human_scale_silhouette(x_pos=human_x)

    for name, loc, rot_deg in placements:
        _import_lod0_from_glb(raw_dir / f"{name}.glb", loc=loc, rot_z=math.radians(rot_deg))

    # Crisp 3-point maritime daylight rig
    span = abs(cam_loc[1])
    _add_area_light("SunKey", (cam_target[0] - span * 0.55, -span * 0.72, span * 0.62), cam_target, size=span * 0.35, energy=36.0 * span * span, color=(1.0, 0.96, 0.89))
    _add_area_light("SkyFill", (cam_target[0] + span * 0.60, -span * 0.45, span * 0.45), cam_target, size=span * 0.55, energy=12.0 * span * span, color=(0.82, 0.90, 1.0))
    _add_area_light("Rim", (cam_target[0], span * 0.58, span * 0.45), cam_target, size=span * 0.50, energy=15.0 * span * span, color=(0.95, 0.98, 1.0))
    _set_camera(loc=cam_loc, target=cam_target, lens=cam_lens)

    with tempfile.NamedTemporaryFile(suffix=".png", delete=False) as tf:
        tmp_png = Path(tf.name)
    bpy.context.scene.render.filepath = str(tmp_png)
    bpy.ops.render.render(write_still=True)

    img = cv2.imread(str(tmp_png))
    tmp_png.unlink(missing_ok=True)

    cv2.rectangle(img, (0, 0), (w, 46), (20, 24, 30), -1)
    cv2.putText(img, title, (24, 30), cv2.FONT_HERSHEY_SIMPLEX, 0.66, (238, 242, 246), 2, cv2.LINE_AA)
    cv2.rectangle(img, (0, h - 40), (w, h), (20, 24, 30), -1)
    cv2.putText(img, footer, (24, h - 14), cv2.FONT_HERSHEY_SIMPLEX, 0.50, (220, 224, 232), 1, cv2.LINE_AA)

    out_jpg.parent.mkdir(parents=True, exist_ok=True)
    cv2.imwrite(str(out_jpg), img, [int(cv2.IMWRITE_JPEG_QUALITY), 86])


def _render_closeups_grid(
    raw_dir: Path,
    out_jpg: Path,
    order: tuple[str, ...],
    view_cfg: dict[str, tuple[tuple[float, float, float] | None, float, float, float, str]],
    summary_map: dict[str, dict],
    cols: int,
    tile_w: int,
    tile_h: int,
    header_title: str,
    samples: int,
) -> None:
    tiles = []
    with tempfile.TemporaryDirectory(prefix="props-cu-") as td:
        tmp_png = Path(td) / "tile.png"
        for name in order:
            _setup_cycles(tile_w, tile_h, samples)
            kept = _import_lod0_from_glb(raw_dir / f"{name}.glb")

            bmin = Vector((1e9, 1e9, 1e9))
            bmax = Vector((-1e9, -1e9, -1e9))
            for o in kept:
                for corner in o.bound_box:
                    wc = o.matrix_world @ Vector(corner)
                    bmin.x, bmin.y, bmin.z = min(bmin.x, wc.x), min(bmin.y, wc.y), min(bmin.z, wc.z)
                    bmax.x, bmax.y, bmax.z = max(bmax.x, wc.x), max(bmax.y, wc.y), max(bmax.z, wc.z)

            if bmin.z >= -0.02:
                _add_ground_plane(size_x=10.0, size_y=10.0, z=0.0)

            target_override, yaw_deg, pitch_deg, dist, detail_note = view_cfg[name]
            target = Vector(target_override) if target_override is not None else (bmin + bmax) * 0.5

            yaw = math.radians(yaw_deg)
            pitch = math.radians(pitch_deg)
            cam_loc = target + Vector((
                math.sin(yaw) * math.cos(pitch) * dist,
                -math.cos(yaw) * math.cos(pitch) * dist,
                math.sin(pitch) * dist,
            ))

            # Raking 3-point key/fill/rim light to reveal wood grain, stone relief, iron patina & bevels
            _add_area_light("Key", (target.x - dist * 1.15, target.y - dist * 1.35, target.z + dist * 1.25), target, size=dist * 0.85, energy=52.0 * dist * dist + 16.0, color=(1.0, 0.96, 0.89))
            _add_area_light("Fill", (target.x + dist * 1.45, target.y - dist * 0.85, target.z + dist * 0.45), target, size=dist * 1.35, energy=18.0 * dist * dist + 8.0, color=(0.82, 0.90, 1.0))
            _add_area_light("Rim", (target.x + dist * 0.45, target.y + dist * 1.45, target.z + dist * 1.05), target, size=dist * 0.95, energy=28.0 * dist * dist + 12.0, color=(0.98, 0.99, 1.0))
            _set_camera(cam_loc, target, lens=54.0)

            bpy.context.scene.render.filepath = str(tmp_png)
            bpy.ops.render.render(write_still=True)
            tile = cv2.imread(str(tmp_png))

            info = summary_map.get(name, {})
            tris = info.get("tris", {})
            dims = info.get("dims_m_xyz", [0, 0, 0])
            hulls = info.get("hulls", 0)
            cv2.rectangle(tile, (0, tile_h - 62), (tile_w, tile_h), (18, 22, 28), -1)
            cv2.putText(
                tile,
                f"{name}  ({dims[0]*100:.0f}x{dims[1]*100:.0f}x{dims[2]*100:.0f} cm) | {detail_note}",
                (10, tile_h - 38),
                cv2.FONT_HERSHEY_SIMPLEX,
                0.44,
                (242, 245, 248),
                1,
                cv2.LINE_AA,
            )
            cv2.putText(
                tile,
                f"LOD0/1/2: {tris.get('0', tris.get(0, 0))}/{tris.get('1', tris.get(1, 0))}/{tris.get('2', tris.get(2, 0))} tris | {hulls} hull(s)",
                (10, tile_h - 14),
                cv2.FONT_HERSHEY_SIMPLEX,
                0.42,
                (176, 198, 218),
                1,
                cv2.LINE_AA,
            )
            cv2.rectangle(tile, (0, 0), (tile_w - 1, tile_h - 1), (46, 52, 62), 1)
            tiles.append(tile)

    rows = []
    for i in range(0, len(tiles), cols):
        rows.append(np.hstack(tiles[i : i + cols]))
    grid = np.vstack(rows)
    banner = np.full((44, grid.shape[1], 3), (20, 24, 30), dtype=np.uint8)
    cv2.putText(banner, header_title, (18, 29), cv2.FONT_HERSHEY_SIMPLEX, 0.64, (238, 242, 246), 2, cv2.LINE_AA)
    sheet = np.vstack([banner, grid])
    out_jpg.parent.mkdir(parents=True, exist_ok=True)
    cv2.imwrite(str(out_jpg), sheet, [int(cv2.IMWRITE_JPEG_QUALITY), 86])


def render_gun_crew(raw_dir: Path, summary_map: dict[str, dict], samples: int, sheet: str = "all") -> None:
    if sheet in ("lineup", "all"):
        placements = [
            ("rammer",      (-2.10, 0.0, 0.0), -18.0),
            ("sponge",      (-1.65, 0.0, 0.0), -20.0),
            ("worm",        (-1.20, 0.0, 0.0), -24.0),
            ("handspike",   (-0.74, 0.0, 0.0), -26.0),
            ("powder_box",  (-0.18, -0.05, 0.0), -28.0),
            ("wad_basket",  (0.46, 0.0, 0.0), -20.0),
            ("match_tub",   (1.12, 0.0, 0.0), -22.0),
            ("shot_rack",   (1.98, -0.08, 0.0), -16.0),
            ("gun_tackles", (3.22, 0.0, 0.0), -18.0),
        ]
        _render_lineup_sheet(
            raw_dir=raw_dir,
            out_jpg=HERE / "gun_crew_lineup.jpg",
            placements=placements,
            human_x=-2.95,
            cam_loc=(0.35, -10.8, 1.65),
            cam_target=(0.35, 0.0, 1.15),
            cam_lens=40.0,
            title="ITEM #8 GUN-CREW TOOLS (9 PROPS, NO SECOND CANNON) — 1:1 SCALE LINEUP vs 1.80 m SAILOR | REAL SHARED PBR",
            footer="Left to right: 1.80m Scale (0.5..2.5m ticks) | rammer | sponge | worm | handspike | powder_box | wad_basket | match_tub | shot_rack | gun_tackles",
            samples=samples,
        )

    if sheet in ("closeups", "all"):
        view_cfg = {
            "rammer":      ((0.0, 0.0, 2.43), -32.0, 18.0, 0.52, "turned head & copper band"),
            "sponge":      ((0.0, 0.0, 2.46), -30.0, 16.0, 0.54, "sheepskin head & iron ferrule"),
            "worm":        ((0.0, 0.0, 2.34), -28.0, 14.0, 0.56, "twin-helix forged corkscrew"),
            "powder_box":  ((0.0, 0.0, 0.20), -34.0, 24.0, 0.78, "dovetails, copper & beckets"),
            "wad_basket":  ((0.0, 0.0, 0.25), -28.0, 32.0, 0.88, "woven basket & 5 oakum wads"),
            "shot_rack":   ((0.0, 0.0, 0.10), -26.0, 28.0, 0.98, "6 iron shot in oak seats"),
            "match_tub":   ((0.0, 0.0, 0.27), -30.0, 30.0, 0.84, "staves, notches & slow-match"),
            "handspike":   ((0.0, 0.0, 0.22), -34.0, 18.0, 0.62, "square shoe & iron-shod toe"),
            "gun_tackles": ((-0.02, 0.0, 0.05), -24.0, 36.0, 1.24, "stropped blocks & Flemish coil"),
        }
        _render_closeups_grid(
            raw_dir=raw_dir,
            out_jpg=HERE / "gun_crew_closeups.jpg",
            order=GUN_CREW_ORDER,
            view_cfg=view_cfg,
            summary_map=summary_map,
            cols=3,
            tile_w=440,
            tile_h=400,
            header_title="ITEM #8 GUN-CREW TOOLS — HEROIC CLOSE-UPS (LOD0 BEVELS, WOOD GRAIN, COPPER, IRON, HEMP & FLEECE)",
            samples=samples,
        )


def render_land(raw_dir: Path, summary_map: dict[str, dict], samples: int, sheet: str = "all") -> None:
    if sheet in ("lineup", "all"):
        placements = [
            ("fence",      (-4.05, 0.20, 0.0), 10.0),
            ("gate",       (-1.88, 0.05, 0.0), 14.0),
            ("trough",     (-0.28, -0.15, 0.0), -18.0),
            ("cart",       (1.38, -0.10, 0.0), -52.0),
            ("well",       (3.18, 0.30, 0.0), -20.0),
            ("beach_boat", (5.58, 0.30, 0.0), -62.0),
        ]
        _render_lineup_sheet(
            raw_dir=raw_dir,
            out_jpg=HERE / "land_fixed_lineup.jpg",
            placements=placements,
            human_x=-5.90,
            cam_loc=(0.40, -15.4, 2.55),
            cam_target=(0.40, 0.15, 0.98),
            cam_lens=35.0,
            title="FIXED LAND PROPS (6 PROPS) — 1:1 REAL-METER LINEUP vs 1.80 m SAILOR | REAL SHARED PBR SURFACES",
            footer="Left to right: 1.80m Scale | fence | gate | trough (real stone!) | cart | well (real coursed stone!) | beach_boat",
            samples=samples,
        )

    if sheet in ("closeups", "all"):
        view_cfg = {
            "fence":      ((-0.95, 0.0, 0.78), -28.0, 18.0, 0.88, "oak post, grain rails & peg"),
            "gate":       ((-0.38, 0.0, 0.80), -26.0, 16.0, 0.88, "iron strap hinge, bolts & rails"),
            "cart":       ((0.36, 0.08, 0.42), 54.0, 18.0, 1.08, "spoked hub, iron tire & planks"),
            "well":       ((0.18, -0.15, 1.04), -32.0, 18.0, 1.24, "coursed stone, rope & crank"),
            "trough":     ((0.42, -0.08, 0.32), 34.0, 24.0, 1.08, "hewn stone basin, band & bung"),
            "beach_boat": ((0.18, -0.55, 0.36), 48.0, 28.0, 1.48, "clinker strakes, ribs & painter"),
        }
        _render_closeups_grid(
            raw_dir=raw_dir,
            out_jpg=HERE / "land_fixed_closeups.jpg",
            order=LAND_ORDER,
            view_cfg=view_cfg,
            summary_map=summary_map,
            cols=3,
            tile_w=480,
            tile_h=400,
            header_title="FIXED LAND PROPS — HEROIC CLOSE-UPS (REAL PBR WOOD GRAIN, HEWN STONE, IRON PATINA & HEMP ROPE)",
            samples=samples,
        )


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--raw-dir", type=Path, default=REPO_ROOT / "out" / "props" / "gun_and_land")
    parser.add_argument("--summary", type=Path, default=REPO_ROOT / "out" / "props" / "gun_and_land" / "summary.json")
    parser.add_argument("--batch", choices=("gun_crew", "land", "all"), default="all")
    parser.add_argument("--sheet", choices=("lineup", "closeups", "all"), default="all")
    parser.add_argument("--samples", type=int, default=16)
    args = parser.parse_args()

    summary_map: dict[str, dict] = {}
    if args.summary and args.summary.exists():
        for entry in json.loads(args.summary.read_text(encoding="utf-8")):
            summary_map[entry["name"]] = entry

    if args.batch in ("gun_crew", "all"):
        render_gun_crew(args.raw_dir, summary_map, samples=args.samples, sheet=args.sheet)
        print(f"Rendered gun_crew ({args.sheet})")
    if args.batch in ("land", "all"):
        render_land(args.raw_dir, summary_map, samples=args.samples, sheet=args.sheet)
        print(f"Rendered land ({args.sheet})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
