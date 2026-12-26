#!/usr/bin/env python3
"""Headless Cycles CPU preview renderer for Batch 3 Ship Hero Fittings (uses Pillow).

Produces:
- `tools/props/ship_lineup.jpg`: all 7 props side-by-side at 1:1 scale beside a 1.8 m reference figure.
- `tools/props/ship_closeups.jpg`: 0.5 m close-up contact sheet of each prop with LOD/dimension captions.
"""

from __future__ import annotations

import argparse
import json
import math
import sys
import tempfile
from pathlib import Path

import bpy
from mathutils import Vector
from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).resolve().parent
PROPS_DIR = HERE.parent
REPO_ROOT = PROPS_DIR.parents[1]
if str(PROPS_DIR) not in sys.path:
    sys.path.insert(0, str(PROPS_DIR))

from ship import SHIP_ORDER  # noqa: E402
from ship.common import SURFACE_TINTS, read_surface  # noqa: E402

SCANS_DIR = REPO_ROOT / "assets" / "surfaces" / "scans"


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
    scene.view_settings.exposure = 0.2

    world = bpy.data.worlds.new("StudioWorld")
    scene.world = world
    if world.node_tree is None:
        world.use_nodes = True
    bg = world.node_tree.nodes.get("Background")
    if bg:
        bg.inputs[0].default_value = (0.34, 0.40, 0.48, 1.0)
        bg.inputs[1].default_value = 0.55
    return scene


def _add_area_light(name: str, loc, target, size: float, energy: float, color=(1.0, 1.0, 1.0)):
    li = bpy.data.lights.new(name, type="AREA")
    li.size = size
    li.energy = energy
    li.color = color
    ob = bpy.data.objects.new(name, li)
    ob.location = Vector(loc)
    ob.rotation_euler = (Vector(target) - Vector(loc)).to_track_quat("-Z", "Y").to_euler()
    bpy.context.collection.objects.link(ob)


def _set_camera(loc, target, lens: float = 48.0):
    cam_data = bpy.data.cameras.new("Cam")
    cam_data.lens = lens
    cam_data.clip_start = 0.01
    cam_data.clip_end = 100.0
    cam = bpy.data.objects.new("Cam", cam_data)
    cam.location = Vector(loc)
    cam.rotation_euler = (Vector(target) - Vector(loc)).to_track_quat("-Z", "Y").to_euler()
    bpy.context.collection.objects.link(cam)
    bpy.context.scene.camera = cam


def _add_ground(size_x: float = 20.0, size_y: float = 12.0, z: float = 0.0):
    bpy.ops.mesh.primitive_plane_add(size=1.0, location=(0.0, 0.0, z))
    plane = bpy.context.active_object
    plane.scale = (size_x, size_y, 1.0)
    mat = bpy.data.materials.new("StudioFloor")
    mat.use_nodes = True
    bsdf = mat.node_tree.nodes.get("Principled BSDF")
    if bsdf:
        bsdf.inputs["Base Color"].default_value = (0.20, 0.22, 0.26, 1.0)
        bsdf.inputs["Roughness"].default_value = 0.78
    plane.data.materials.append(mat)


def _add_ref_figure(x: float, y: float) -> None:
    """Simple 1.80 m tall neutral mannequin for 1:1 human scale reference."""
    mat = bpy.data.materials.new("RefFigureMat")
    mat.use_nodes = True
    bsdf = mat.node_tree.nodes.get("Principled BSDF")
    if bsdf:
        bsdf.inputs["Base Color"].default_value = (0.48, 0.54, 0.62, 1.0)
        bsdf.inputs["Roughness"].default_value = 0.55

    parts = [
        ("LegL", (-0.09, 0.0, 0.44), (0.075, 0.075, 0.88)),
        ("LegR", (0.09, 0.0, 0.44), (0.075, 0.075, 0.88)),
        ("Torso", (0.0, 0.0, 1.18), (0.20, 0.12, 0.62)),
        ("ArmL", (-0.25, 0.0, 1.18), (0.055, 0.055, 0.58)),
        ("ArmR", (0.25, 0.0, 1.18), (0.055, 0.055, 0.58)),
    ]
    for label, (dx, dy, dz), (rx, ry, h) in parts:
        bpy.ops.mesh.primitive_cylinder_add(vertices=16, radius=1.0, depth=h, location=(x + dx, y + dy, dz))
        ob = bpy.context.active_object
        ob.name = f"Ref_{label}"
        ob.scale = (rx, ry, 1.0)
        ob.data.materials.append(mat)
    # Head top at z = 1.80 m
    bpy.ops.mesh.primitive_uv_sphere_add(segments=20, ring_count=12, radius=0.115, location=(x, y, 1.685))
    head = bpy.context.active_object
    head.name = "Ref_Head"
    head.data.materials.append(mat)


def _bind_surface_material(mat: bpy.types.Material) -> None:
    if not mat.name.startswith("surface:"):
        return
    clean = mat.name.split(".", 1)[0]
    surf = read_surface(clean)
    scan = surf["scan"]
    nt = mat.node_tree
    bsdf = nt.nodes.get("Principled BSDF")
    if bsdf is None:
        return
    tint = SURFACE_TINTS.get(clean, (1.0, 1.0, 1.0))
    surf_tint = surf.get("color", {}).get("tint", [1.0, 1.0, 1.0])
    # Use surface JSON + variant tint directly for reliable offline Cycles look-dev
    diff_path = SCANS_DIR / f"{scan}_diff.webp"
    if diff_path.exists():
        img = bpy.data.images.load(str(diff_path), check_existing=True)
        tex = nt.nodes.new("ShaderNodeTexImage")
        tex.image = img
        mix = nt.nodes.new("ShaderNodeMix")
        mix.data_type = "RGBA"
        mix.blend_type = "MULTIPLY"
        mix.inputs[0].default_value = 1.0
        mix.inputs[7].default_value = (
            min(2.0, tint[0] * surf_tint[0]),
            min(2.0, tint[1] * surf_tint[1]),
            min(2.0, tint[2] * surf_tint[2]),
            1.0,
        )
        nt.links.new(tex.outputs["Color"], mix.inputs[6])
        nt.links.new(mix.outputs[2], bsdf.inputs["Base Color"])
    else:
        bsdf.inputs["Base Color"].default_value = (tint[0], tint[1], tint[2], 1.0)

    if clean.startswith("surface:copper"):
        bsdf.inputs["Metallic"].default_value = 0.85
        bsdf.inputs["Roughness"].default_value = 0.28
    elif clean.startswith("surface:iron/glass"):
        bsdf.inputs["Metallic"].default_value = 0.0
        bsdf.inputs["Roughness"].default_value = 0.08
        bsdf.inputs["Transmission Weight"].default_value = 0.72
    elif clean.startswith("surface:iron"):
        bsdf.inputs["Metallic"].default_value = 0.65
        bsdf.inputs["Roughness"].default_value = 0.45


def _import_lod0(glb_path: Path, loc: tuple[float, float, float] = (0.0, 0.0, 0.0), rot_z: float = 0.0):
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=str(glb_path))
    added = [ob for ob in bpy.data.objects if ob not in before]
    keep = []
    for ob in added:
        if ob.type != "MESH":
            bpy.data.objects.remove(ob, do_unlink=True)
            continue
        if "_LOD0" not in ob.name:
            bpy.data.objects.remove(ob, do_unlink=True)
            continue
        for mat in ob.data.materials:
            if mat is not None:
                _bind_surface_material(mat)
        ob.location = Vector(ob.location) + Vector(loc)
        ob.rotation_euler.z += rot_z
        keep.append(ob)
    return keep


def render_lineup(raw_dir: Path, out_jpg: Path, samples: int) -> None:
    _setup_cycles(1600, 560, samples)
    _add_ground(size_x=28.0, size_y=16.0, z=0.0)
    _add_ref_figure(-5.65, 0.0)

    placements = {
        "ships_bell": (-4.30, 0.0, 0.0),
        "wheel": (-2.75, 0.0, 0.25),
        "binnacle": (-1.20, 0.0, 0.15),
        "capstan": (0.20, 0.0, 0.0),
        "pump": (1.55, 0.0, -0.35),
        "boat_hook": (2.55, 0.0, 0.0),
        "boat_on_chocks": (4.95, 0.10, math.pi * 0.45),
    }
    for name in SHIP_ORDER:
        x, y, rz = placements[name]
        _import_lod0(raw_dir / f"{name}.glb", loc=(x, y, 0.0), rot_z=rz)

    target = (0.35, 0.0, 1.15)
    _add_area_light("Key", (-5.5, -9.5, 7.2), target, size=6.0, energy=1650.0, color=(1.0, 0.96, 0.89))
    _add_area_light("Fill", (8.0, -6.5, 4.2), target, size=7.0, energy=680.0, color=(0.82, 0.90, 1.0))
    _add_area_light("Rim", (1.5, 8.0, 5.5), target, size=6.0, energy=820.0, color=(0.98, 0.99, 1.0))
    _set_camera((0.35, -16.8, 2.75), target, lens=35.0)

    with tempfile.NamedTemporaryFile(suffix=".png", delete=False) as tf:
        tmp_png = Path(tf.name)
    try:
        bpy.context.scene.render.filepath = str(tmp_png)
        bpy.ops.render.render(write_still=True)
        img = Image.open(tmp_png).convert("RGB")
        draw = ImageDraw.Draw(img)
        draw.rectangle([0, img.height - 32, img.width, img.height], fill=(18, 22, 28))
        draw.text(
            (18, img.height - 23),
            "Batch 3 Ship Hero Fittings (1:1 scale beside 1.8 m reference): 1.8m figure | ships_bell | wheel | binnacle | capstan | pump | boat_hook | boat_on_chocks",
            fill=(235, 238, 244),
        )
        out_jpg.parent.mkdir(parents=True, exist_ok=True)
        img.save(out_jpg, quality=78, optimize=True)
    finally:
        tmp_png.unlink(missing_ok=True)


def render_closeups(raw_dir: Path, out_jpg: Path, summary_map: dict, samples: int) -> None:
    tile_w, tile_h = 420, 360
    # 0.5 m hero close-up offsets (boat_on_chocks pulled back enough to show full boat interior + chocks)
    view_cfg = {
        "ships_bell": ((0.0, 0.0, 0.72), (0.38, -0.58, 0.80)),
        "wheel": ((0.0, -0.18, 0.98), (0.44, -0.74, 1.24)),
        "binnacle": ((-0.16, -0.05, 1.07), (-0.34, -0.56, 1.28)),
        "capstan": ((0.0, 0.0, 0.84), (0.56, -0.66, 1.24)),
        "pump": ((0.0, -0.12, 1.04), (0.54, -0.56, 1.32)),
        "boat_on_chocks": ((0.0, 0.25, 0.58), (1.55, -1.95, 1.60)),
        "boat_hook": ((0.02, 0.0, 2.76), (0.08, -0.56, 2.80)),
    }

    tiles: list[Image.Image] = []
    with tempfile.NamedTemporaryFile(suffix=".png", delete=False) as tf:
        tmp_png = Path(tf.name)
    try:
        for name in SHIP_ORDER:
            _setup_cycles(tile_w, tile_h, samples)
            _add_ground(size_x=8.0, size_y=8.0, z=0.0)
            _import_lod0(raw_dir / f"{name}.glb")
            tgt, cam_loc = view_cfg[name]
            dist = (Vector(cam_loc) - Vector(tgt)).length
            _add_area_light("Key", (tgt[0] - dist * 1.1, tgt[1] - dist * 1.3, tgt[2] + dist * 1.2), tgt, size=dist * 1.1, energy=42 * dist * dist + 14, color=(1.0, 0.96, 0.89))
            _add_area_light("Fill", (tgt[0] + dist * 1.4, tgt[1] - dist * 0.7, tgt[2] + dist * 0.5), tgt, size=dist * 1.4, energy=18 * dist * dist + 8, color=(0.82, 0.90, 1.0))
            _add_area_light("Rim", (tgt[0] + dist * 0.3, tgt[1] + dist * 1.4, tgt[2] + dist * 1.1), tgt, size=dist * 1.1, energy=28 * dist * dist + 10, color=(0.98, 0.99, 1.0))
            _set_camera(cam_loc, tgt, lens=42.0)

            bpy.context.scene.render.filepath = str(tmp_png)
            bpy.ops.render.render(write_still=True)
            tile = Image.open(tmp_png).convert("RGB")
            draw = ImageDraw.Draw(tile)
            info = summary_map.get(name, {})
            tris = info.get("tris", {})
            dims = info.get("dims_m_xyz", [0.0, 0.0, 0.0])
            hulls = info.get("hulls", 0)
            t0 = tris.get("0", tris.get(0, 0))
            t1 = tris.get("1", tris.get(1, 0))
            t2 = tris.get("2", tris.get(2, 0))
            draw.rectangle([0, tile_h - 44, tile_w, tile_h], fill=(18, 22, 28))
            draw.text((10, tile_h - 38), f"{name} ({dims[0]:.2f} x {dims[1]:.2f} x {dims[2]:.2f} m)", fill=(240, 242, 246))
            draw.text((10, tile_h - 20), f"LOD0/1/2: {t0}/{t1}/{t2} tris | {hulls} convex hulls", fill=(180, 196, 214))
            draw.rectangle([0, 0, tile_w - 1, tile_h - 1], outline=(52, 60, 72))
            tiles.append(tile)
    finally:
        tmp_png.unlink(missing_ok=True)

    # 4 tiles row 1 + 3 tiles row 2 centered on slate background
    sheet = Image.new("RGB", (tile_w * 4, tile_h * 2), (24, 28, 34))
    for i in range(4):
        sheet.paste(tiles[i], (i * tile_w, 0))
    offset_x = tile_w // 2
    for i in range(3):
        sheet.paste(tiles[4 + i], (offset_x + i * tile_w, tile_h))
    out_jpg.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(out_jpg, quality=76, optimize=True)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--raw-dir", type=Path, required=True)
    parser.add_argument("--summary", type=Path, default=None)
    parser.add_argument("--lineup", type=Path, default=PROPS_DIR / "ship_lineup.jpg")
    parser.add_argument("--closeups", type=Path, default=PROPS_DIR / "ship_closeups.jpg")
    parser.add_argument("--samples", type=int, default=28)
    args = parser.parse_args()

    summary_map = {}
    if args.summary and args.summary.exists():
        for entry in json.loads(args.summary.read_text(encoding="utf-8")):
            summary_map[entry["name"]] = entry

    render_lineup(args.raw_dir, args.lineup, samples=args.samples)
    render_closeups(args.raw_dir, args.closeups, summary_map, samples=args.samples)
    print(
        f"Rendered {args.lineup} ({args.lineup.stat().st_size/1024:.1f} KB) and "
        f"{args.closeups} ({args.closeups.stat().st_size/1024:.1f} KB)"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
