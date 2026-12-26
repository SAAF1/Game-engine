#!/usr/bin/env python3
"""Headless Cycles CPU preview renderer for Ship Rigging, Spars & Deck Seamanship Props (uses Pillow).

Produces:
- `tools/props-rigging/rigging_lineup.jpg`: all 8 props side-by-side at 1:1 scale beside a 1.8 m reference figure.
- `tools/props-rigging/rigging_closeups.jpg`: 4x2 close-up contact sheet with LOD/dimension captions.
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
from PIL import Image, ImageDraw

HERE = Path(__file__).resolve().parent
PROPS_DIR = HERE.parent
REPO_ROOT = PROPS_DIR.parents[1]
if str(PROPS_DIR) not in sys.path:
    sys.path.insert(0, str(PROPS_DIR))

from rigging import RIGGING_ORDER  # noqa: E402
from rigging.common import SURFACE_TINTS, read_surface  # noqa: E402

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
    scene.view_settings.exposure = 0.25

    world = bpy.data.worlds.new("StudioWorld")
    scene.world = world
    if world.node_tree is None:
        world.use_nodes = True
    bg = world.node_tree.nodes.get("Background")
    if bg:
        bg.inputs[0].default_value = (0.34, 0.40, 0.48, 1.0)
        bg.inputs[1].default_value = 0.58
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


def _set_camera(loc, target, lens: float = 44.0):
    cam_data = bpy.data.cameras.new("Cam")
    cam_data.lens = lens
    cam_data.clip_start = 0.01
    cam_data.clip_end = 100.0
    cam = bpy.data.objects.new("Cam", cam_data)
    cam.location = Vector(loc)
    cam.rotation_euler = (Vector(target) - Vector(loc)).to_track_quat("-Z", "Y").to_euler()
    bpy.context.collection.objects.link(cam)
    bpy.context.scene.camera = cam


def _add_ground(size_x: float = 24.0, size_y: float = 14.0, z: float = 0.0):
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
    elif clean.startswith("surface:iron"):
        bsdf.inputs["Metallic"].default_value = 0.65
        bsdf.inputs["Roughness"].default_value = 0.45
    elif clean.startswith("surface:rope"):
        bsdf.inputs["Metallic"].default_value = 0.0
        bsdf.inputs["Roughness"].default_value = 0.88


def _import_lod0(glb_path: Path, loc: tuple[float, float, float] = (0.0, 0.0, 0.0), rot_z: float = 0.0):
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=str(glb_path))
    added = [ob for ob in bpy.data.objects if ob not in before]
    keep = []
    for ob in added:
        if ob.type != "MESH" or "_LOD0" not in ob.name:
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
    _add_ground(size_x=30.0, size_y=16.0, z=0.0)
    _add_ref_figure(-5.30, 0.0)

    # double_block hangs from top hook crown at origin -> raised to z=1.55 m beside the 1.8 m reference figure.
    placements = {
        "deadeye_lanyard": (-4.15, 0.0, 0.0, 0.22),
        "double_block": (-3.30, 0.0, 1.55, 0.35),
        "belaying_pin_rack": (-1.95, 0.0, 0.0, 0.14),
        "cleat_staghorn": (-0.62, -0.08, 0.0, 0.28),
        "fire_bucket": (0.25, -0.05, 0.0, 0.18),
        "flemish_hawser": (1.28, -0.08, 0.0, -0.25),
        "boarding_pike_rack": (2.55, 0.25, 0.0, 0.10),
        "spare_spar_rack": (4.85, 0.10, 0.0, -0.28),
    }
    for name in RIGGING_ORDER:
        x, y, z, rz = placements[name]
        _import_lod0(raw_dir / f"{name}.glb", loc=(x, y, z), rot_z=rz)

    target = (0.45, 0.0, 0.98)
    _add_area_light("Key", (-5.5, -10.5, 7.2), target, size=6.0, energy=1850.0, color=(1.0, 0.96, 0.89))
    _add_area_light("Fill", (9.0, -6.5, 4.4), target, size=7.0, energy=780.0, color=(0.82, 0.90, 1.0))
    _add_area_light("Rim", (1.5, 8.0, 5.5), target, size=6.0, energy=880.0, color=(0.98, 0.99, 1.0))
    _set_camera((0.45, -16.8, 2.75), target, lens=36.0)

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
            "Rigging & Deck Seamanship (1:1 beside 1.8m figure): figure | deadeye_lanyard | double_block (hung) | belaying_pin_rack | cleat_staghorn | fire_bucket | flemish_hawser | boarding_pike_rack | spare_spar_rack",
            fill=(235, 238, 244),
        )
        out_jpg.parent.mkdir(parents=True, exist_ok=True)
        img.save(out_jpg, quality=76, optimize=True)
    finally:
        tmp_png.unlink(missing_ok=True)


def render_closeups(raw_dir: Path, out_jpg: Path, summary_map: dict, samples: int) -> None:
    tile_w, tile_h = 400, 320
    # Hero close-ups (~0.5 m for compact gear; pulled back enough for tall pikes & 3.6 m spare spars)
    view_cfg = {
        "deadeye_lanyard": ((0.0, 0.0, 0.54), (0.36, -0.78, 0.62)),
        "double_block": ((0.0, -0.02, -0.22), (0.34, -0.54, -0.10)),
        "belaying_pin_rack": ((0.0, -0.04, 0.72), (0.58, -1.08, 1.06)),
        "cleat_staghorn": ((0.0, 0.0, 0.12), (0.28, -0.52, 0.34)),
        "spare_spar_rack": ((0.0, 0.0, 0.24), (1.85, -2.55, 1.15)),
        "fire_bucket": ((0.05, -0.04, 0.20), (0.28, -0.58, 0.46)),
        "boarding_pike_rack": ((0.0, -0.32, 1.25), (0.85, -2.25, 1.55)),
        "flemish_hawser": ((0.08, -0.04, 0.04), (0.34, -0.56, 0.52)),
    }

    tiles: list[Image.Image] = []
    with tempfile.NamedTemporaryFile(suffix=".png", delete=False) as tf:
        tmp_png = Path(tf.name)
    try:
        for name in RIGGING_ORDER:
            _setup_cycles(tile_w, tile_h, samples)
            if name != "double_block":
                _add_ground(size_x=10.0, size_y=10.0, z=0.0)
            _import_lod0(raw_dir / f"{name}.glb")
            tgt, cam_loc = view_cfg[name]
            dist = (Vector(cam_loc) - Vector(tgt)).length
            _add_area_light("Key", (tgt[0] - dist * 1.1, tgt[1] - dist * 1.3, tgt[2] + dist * 1.2), tgt, size=dist * 1.1, energy=44 * dist * dist + 14, color=(1.0, 0.96, 0.89))
            _add_area_light("Fill", (tgt[0] + dist * 1.4, tgt[1] - dist * 0.7, tgt[2] + dist * 0.5), tgt, size=dist * 1.4, energy=20 * dist * dist + 8, color=(0.82, 0.90, 1.0))
            _add_area_light("Rim", (tgt[0] + dist * 0.3, tgt[1] + dist * 1.4, tgt[2] + dist * 1.1), tgt, size=dist * 1.1, energy=28 * dist * dist + 10, color=(0.98, 0.99, 1.0))
            _set_camera(cam_loc, tgt, lens=40.0)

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
            draw.rectangle([0, tile_h - 42, tile_w, tile_h], fill=(18, 22, 28))
            draw.text((10, tile_h - 36), f"{name} ({dims[0]:.2f} x {dims[1]:.2f} x {dims[2]:.2f} m)", fill=(240, 242, 246))
            draw.text((10, tile_h - 19), f"LOD0/1/2: {t0}/{t1}/{t2} tris | {hulls} convex hulls", fill=(180, 196, 214))
            draw.rectangle([0, 0, tile_w - 1, tile_h - 1], outline=(52, 60, 72))
            tiles.append(tile)
    finally:
        tmp_png.unlink(missing_ok=True)

    sheet = Image.new("RGB", (tile_w * 4, tile_h * 2), (24, 28, 34))
    for i in range(4):
        sheet.paste(tiles[i], (i * tile_w, 0))
        sheet.paste(tiles[4 + i], (i * tile_w, tile_h))
    out_jpg.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(out_jpg, quality=75, optimize=True)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--raw-dir", type=Path, required=True)
    parser.add_argument("--summary", type=Path, default=None)
    parser.add_argument("--lineup", type=Path, default=PROPS_DIR / "rigging_lineup.jpg")
    parser.add_argument("--closeups", type=Path, default=PROPS_DIR / "rigging_closeups.jpg")
    parser.add_argument("--samples", type=int, default=24)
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
