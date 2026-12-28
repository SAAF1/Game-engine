#!/usr/bin/env python3
"""Single-command deterministic builder and Cycles CPU renderer for tools/props-land.

Usage:
    /home/antigravity/.cache/bpy531-venv/bin/python tools/props-land/build.py
    /home/antigravity/.cache/bpy531-venv/bin/python tools/props-land/build.py --out /tmp/run1 --no-renders
"""

from __future__ import annotations

import argparse
import hashlib
import math
import os
import sys
import tempfile
from pathlib import Path

import bpy
from mathutils import Euler, Vector
from PIL import Image, ImageDraw, ImageFont

# Ensure sibling modules import cleanly from any working directory.
HERE = Path(__file__).resolve().parent
if str(HERE) not in sys.path:
    sys.path.insert(0, str(HERE))

from geom import (  # noqa: E402
    SolidCollector,
    export_glb_deterministic,
    reset_scene,
    write_json_deterministic,
)
from props import PROP_BUILDERS, PROP_NAMES  # noqa: E402

LOD_SCREEN_HEIGHTS: dict[str, list[float]] = {
    "fence": [0.30, 0.10, 0.0],
    "gate": [0.30, 0.10, 0.0],
    "cart": [0.35, 0.12, 0.0],
    "well": [0.40, 0.14, 0.0],
    "trough": [0.30, 0.10, 0.0],
    "beach_boat": [0.42, 0.15, 0.0],
}


def build_prop(name: str, out_dir: Path) -> dict[str, object]:
    """Build all 3 LODs + cook recipe + convex colliders for one prop."""
    reset_scene()
    coll = bpy.context.scene.collection
    builder = PROP_BUILDERS[name]

    objs: list[bpy.types.Object] = []
    tri_counts: list[int] = []
    colliders: list[dict[str, object]] = []

    for lod in (0, 1, 2):
        collector, cols = builder(lod)
        if lod == 0:
            colliders = cols
        obj = collector.finalize_object(coll)
        objs.append(obj)
        tri_counts.append(len(obj.data.polygons))

    glb_path = out_dir / f"{name}.glb"
    export_glb_deterministic(objs, glb_path)

    # Cook recipe pointing at shared assets/surfaces/*.surface.json (zero embedded textures).
    recipe = {
        "source": f"{name}.glb",
        "lodScreenHeights": LOD_SCREEN_HEIGHTS[name],
        "surfaces": {
            "from": "../../../assets/surfaces",
            "link": "../surfaces",
        },
    }
    write_json_deterministic(out_dir / f"{name}.cook.json", recipe)
    write_json_deterministic(out_dir / f"{name}.colliders.json", colliders)

    # Bounding box from LOD0 in glTF Y-up space: Blender (x, y, z) -> glTF (x, z, -y).
    v_lod0 = [v.co for v in objs[0].data.vertices]
    xs = [v.x for v in v_lod0]
    ys_gltf = [v.z for v in v_lod0]
    zs_gltf = [-v.y for v in v_lod0]
    sha = hashlib.sha256(glb_path.read_bytes()).hexdigest()[:12]

    return {
        "name": name,
        "tris": tri_counts,
        "colliders": len(colliders),
        "glb_bytes": glb_path.stat().st_size,
        "sha256_12": sha,
        "size_xyz_m": [round(max(xs) - min(xs), 3), round(max(ys_gltf) - min(ys_gltf), 3), round(max(zs_gltf) - min(zs_gltf), 3)],
        "min_y_m": round(min(ys_gltf), 5),
    }


def _setup_cycles(res_x: int, res_y: int, samples: int = 24) -> None:
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = samples
    scene.cycles.use_denoising = False
    scene.cycles.max_bounces = 4
    scene.cycles.diffuse_bounces = 2
    scene.cycles.glossy_bounces = 2
    scene.render.resolution_x = res_x
    scene.render.resolution_y = res_y
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = "PNG"
    scene.view_settings.view_transform = "AgX" if "AgX" in [i.identifier for i in scene.view_settings.bl_rna.properties["view_transform"].enum_items] else "Filmic"
    scene.view_settings.look = "None"
    scene.view_settings.exposure = 0.15

    # Soft coastal sky world.
    world = bpy.data.worlds.new("CoastalSky")
    scene.world = world
    world.use_nodes = True
    nt = world.node_tree
    nt.nodes.clear()
    bg = nt.nodes.new("ShaderNodeBackground")
    bg.inputs["Color"].default_value = (0.58, 0.66, 0.76, 1.0)
    bg.inputs["Strength"].default_value = 0.85
    out = nt.nodes.new("ShaderNodeOutputWorld")
    nt.links.new(bg.outputs["Background"], out.inputs["Surface"])


def _add_studio_lights_and_ground(ground_size: float = 32.0) -> None:
    coll = bpy.context.scene.collection

    # Matte coastal sand/pebble ground plane.
    c = SolidCollector("ground_plane", seed=999)
    c.add_box((0.0, 0.0, -0.05), (ground_size, ground_size, 0.10), "surface:painted/stone", bevel=0.0, bevel_segs=0)
    g_obj = c.finalize_object(coll)
    # Give ground its own slightly warmer neutral studio material so props pop cleanly.
    g_mat = bpy.data.materials.new("StudioGround")
    g_mat.use_nodes = True
    bsdf = g_mat.node_tree.nodes.get("Principled BSDF")
    bsdf.inputs["Base Color"].default_value = (0.42, 0.40, 0.36, 1.0)
    bsdf.inputs["Roughness"].default_value = 0.92
    g_obj.data.materials[0] = g_mat

    # Warm sun key light (42 deg elevation, raking across bevels).
    sun_data = bpy.data.lights.new("KeySun", type="SUN")
    sun_data.energy = 3.8
    sun_data.color = (1.0, 0.95, 0.86)
    sun_data.angle = math.radians(2.5)
    sun = bpy.data.objects.new("KeySun", sun_data)
    sun.rotation_euler = Euler((math.radians(48.0), math.radians(-18.0), math.radians(-38.0)), "XYZ")
    coll.objects.link(sun)

    # Cool rim / fill area light from opposite back side to catch chamfered edges.
    rim_data = bpy.data.lights.new("RimLight", type="AREA")
    rim_data.energy = 120.0
    rim_data.size = 6.0
    rim_data.color = (0.76, 0.86, 1.0)
    rim = bpy.data.objects.new("RimLight", rim_data)
    rim.location = (-5.5, 6.0, 4.2)
    rim.rotation_euler = (Vector((0.0, 0.0, 0.8)) - rim.location).to_track_quat("-Z", "Y").to_euler()
    coll.objects.link(rim)


def _add_camera(eye: tuple[float, float, float], target: tuple[float, float, float], lens_mm: float = 42.0) -> bpy.types.Object:
    cam_data = bpy.data.cameras.new("Camera")
    cam_data.lens = lens_mm
    cam_data.clip_start = 0.02
    cam_data.clip_end = 100.0
    cam = bpy.data.objects.new("Camera", cam_data)
    cam.location = Vector(eye)
    direction = Vector(target) - cam.location
    cam.rotation_euler = direction.to_track_quat("-Z", "Y").to_euler()
    bpy.context.scene.collection.objects.link(cam)
    bpy.context.scene.camera = cam
    return cam


def _add_reference_figure_180(x_pos: float) -> bpy.types.Object:
    """Build an exact 1.80 m tall articulated silhouette reference figure standing at z = 0.0."""
    c = SolidCollector("reference_figure_180", seed=777)
    mat = "surface:canvas"
    # Feet & boots (0.00 -> 0.10)
    for sx in (-0.11, 0.11):
        c.add_box((x_pos + sx, -0.04, 0.05), (0.10, 0.24, 0.10), mat, bevel=0.012, bevel_segs=1)
        # Legs (0.10 -> 0.88)
        c.add_cylinder((x_pos + sx, 0.0, 0.09), (x_pos + sx * 0.9, 0.0, 0.88), 0.068, 0.082, sides=12, mat=mat, cap_bevel=0.008)
    # Pelvis & torso (0.84 -> 1.48)
    c.add_box((x_pos, 0.0, 1.16), (0.40, 0.22, 0.64), mat, bevel=0.045, bevel_segs=2)
    # Arms hanging naturally (0.76 -> 1.44)
    for sx in (-0.25, 0.25):
        c.add_cylinder((x_pos + sx, 0.0, 1.44), (x_pos + sx * 1.08, -0.02, 0.78), 0.052, 0.042, sides=10, mat=mat, cap_bevel=0.008)
    # Neck (1.46 -> 1.56)
    c.add_cylinder((x_pos, 0.0, 1.46), (x_pos, 0.0, 1.57), 0.058, 0.055, sides=10, mat=mat, cap_bevel=0.005)
    # Head (1.56 -> 1.80 exact)
    c.add_lathe(
        (x_pos, 0.0, 1.56),
        (0.0, 0.0, 1.0),
        [(0.0, 0.065), (0.04, 0.095), (0.12, 0.105), (0.20, 0.092), (0.24, 0.02)],
        sides=14,
        mat=mat,
    )
    obj = c.finalize_object(bpy.context.scene.collection)
    # Distinct terracotta-grey mannequin shade so the 1.8 m scale figure reads instantly.
    m = bpy.data.materials.new("ScaleFigureMat")
    m.use_nodes = True
    bsdf = m.node_tree.nodes.get("Principled BSDF")
    bsdf.inputs["Base Color"].default_value = (0.72, 0.34, 0.22, 1.0)
    bsdf.inputs["Roughness"].default_value = 0.62
    obj.data.materials[0] = m
    return obj


def _load_font(size: int) -> ImageFont.FreeTypeFont | ImageFont.ImageFont:
    for candidate in (
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ):
        if os.path.exists(candidate):
            return ImageFont.truetype(candidate, size)
    return ImageFont.load_default()


def render_lineup(renders_dir: Path) -> Path:
    """Render all 6 props beside a 1.80 m reference figure into renders/land_lineup.jpg."""
    reset_scene()
    _setup_cycles(1600, 740, samples=24)
    _add_studio_lights_and_ground(40.0)
    coll = bpy.context.scene.collection

    # Layout left-to-right along X with full 1.80 m reference figure and all 6 props cleanly inside frame.
    placements: list[tuple[str, float, float, float]] = [
        # (name, x, y, yaw_deg)
        ("fence", -4.15, 0.25, 10.0),
        ("gate", -1.95, 0.10, 14.0),
        ("trough", -0.35, -0.15, -18.0),
        ("cart", 1.35, -0.15, -52.0),
        ("well", 3.15, 0.35, -20.0),
        ("beach_boat", 5.55, 0.35, -62.0),
    ]
    _add_reference_figure_180(-5.95)

    for name, px, py, yaw_deg in placements:
        collector, _ = PROP_BUILDERS[name](0)
        obj = collector.finalize_object(coll)
        obj.location = Vector((px, py, 0.0))
        obj.rotation_euler = Euler((0.0, 0.0, math.radians(yaw_deg)), "XYZ")

    _add_camera(eye=(0.40, -15.6, 2.75), target=(0.40, 0.20, 0.95), lens_mm=34.0)

    renders_dir.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile(suffix=".png", delete=False) as tmp:
        tmp_png = Path(tmp.name)
    try:
        bpy.context.scene.render.filepath = str(tmp_png)
        bpy.ops.render.render(write_still=True)
        img = Image.open(tmp_png).convert("RGB")
        draw = ImageDraw.Draw(img)
        font_title = _load_font(22)
        font_sub = _load_font(16)
        draw.rectangle([0, 0, img.width, 46], fill=(18, 22, 28))
        draw.text(
            (18, 11),
            "tools/props-land  |  Lineup beside 1.80 m figure:  1.8 m Ref  |  fence  |  gate  |  trough  |  cart  |  well  |  beach_boat",
            fill=(240, 242, 245),
            font=font_title,
        )
        draw.rectangle([0, img.height - 32, img.width, img.height], fill=(18, 22, 28))
        draw.text(
            (18, img.height - 26),
            "Headless Blender 5.3.1 (Cycles CPU)  |  LOD0 geometry  |  Real-world SI metres, Y-up glTF export, shared assets/surfaces materials",
            fill=(195, 205, 215),
            font=font_sub,
        )
        out_jpg = renders_dir / "land_lineup.jpg"
        img.save(out_jpg, format="JPEG", quality=88, optimize=True)
        return out_jpg
    finally:
        tmp_png.unlink(missing_ok=True)


def render_closeups(renders_dir: Path) -> Path:
    """Render 0.5 m close-ups of all 6 props and assemble into renders/land_closeups.jpg (3x2 grid)."""
    # Exact 0.50 m camera-to-surface focus points highlighting beveled craft details on each prop.
    closeup_shots: list[tuple[str, str, tuple[float, float, float], tuple[float, float, float]]] = [
        (
            "fence",
            "fence (0.5 m) — chamfered post cap, mortise & peg",
            (-1.20, 0.0, 0.96),
            (-0.84, -0.35, 1.04),
        ),
        (
            "gate",
            "gate (0.5 m) — iron strap hinge, bolts & stile",
            (-0.44, -0.02, 0.94),
            (-0.18, -0.44, 1.00),
        ),
        (
            "cart",
            "cart (0.5 m) — spoked nave, iron tire & hub bands",
            (-0.44, 0.08, 0.38),
            (-0.84, -0.22, 0.44),
        ),
        (
            "well",
            "well (0.5 m) — windlass rope, iron crank & coping",
            (0.46, -0.12, 1.22),
            (0.74, -0.54, 1.26),
        ),
        (
            "trough",
            "trough (0.5 m) — carved rim, iron band & bung",
            (0.68, -0.10, 0.32),
            (1.06, -0.42, 0.44),
        ),
        (
            "beach_boat",
            "beach_boat (0.5 m) — clinker strakes, ribs & gunwale",
            (-0.48, 0.24, 0.46),
            (-0.84, -0.02, 0.72),
        ),
    ]

    tile_w, tile_h = 500, 440
    sheet = Image.new("RGB", (tile_w * 3, tile_h * 2 + 44), (18, 22, 28))
    font_hdr = _load_font(20)
    font_lbl = _load_font(14)
    sdraw = ImageDraw.Draw(sheet)
    sdraw.text(
        (16, 10),
        "tools/props-land  |  0.5 m Close-Up Inspection Sheet (LOD0 Bevels, Joinery, Hardware & Clinker Planking)",
        fill=(240, 242, 245),
        font=font_hdr,
    )

    for idx, (name, caption, target, eye) in enumerate(closeup_shots):
        # Verify camera distance is ~0.50 m as required by TASK-props.md.
        dist = (Vector(eye) - Vector(target)).length
        assert 0.46 <= dist <= 0.56, f"{name} closeup dist {dist:.3f} m not ~0.5 m"

        reset_scene()
        _setup_cycles(tile_w, tile_h - 32, samples=24)
        _add_studio_lights_and_ground(18.0)
        collector, _ = PROP_BUILDERS[name](0)
        collector.finalize_object(bpy.context.scene.collection)
        _add_camera(eye=eye, target=target, lens_mm=34.0)

        with tempfile.NamedTemporaryFile(suffix=".png", delete=False) as tmp:
            tmp_png = Path(tmp.name)
        try:
            bpy.context.scene.render.filepath = str(tmp_png)
            bpy.ops.render.render(write_still=True)
            tile = Image.open(tmp_png).convert("RGB")
        finally:
            tmp_png.unlink(missing_ok=True)

        col = idx % 3
        row = idx // 3
        ox = col * tile_w
        oy = 44 + row * tile_h
        sheet.paste(tile, (ox, oy))
        sdraw.rectangle([ox, oy + tile_h - 32, ox + tile_w, oy + tile_h], fill=(24, 29, 36))
        sdraw.text((ox + 10, oy + tile_h - 24), caption, fill=(235, 238, 242), font=font_lbl)

    renders_dir.mkdir(parents=True, exist_ok=True)
    out_jpg = renders_dir / "land_closeups.jpg"
    sheet.save(out_jpg, format="JPEG", quality=88, optimize=True)
    return out_jpg


def main() -> None:
    parser = argparse.ArgumentParser(description="Build deterministic Land & Coast props.")
    parser.add_argument("--out", type=Path, default=HERE / "out", help="Output directory for .glb/.cook.json/.colliders.json")
    parser.add_argument("--renders", type=Path, default=HERE / "renders", help="Output directory for lineup & closeup renders")
    parser.add_argument("--props", nargs="*", choices=PROP_NAMES, default=list(PROP_NAMES), help="Subset of props to build")
    parser.add_argument("--no-renders", action="store_true", help="Skip Cycles renders (fast geometry-only build)")
    args = parser.parse_args()

    args.out.mkdir(parents=True, exist_ok=True)
    print(f"Building {len(args.props)} props into {args.out} (bpy {bpy.app.version_string})...")
    total_bytes = 0
    for name in args.props:
        info = build_prop(name, args.out)
        total_bytes += int(info["glb_bytes"])
        t0, t1, t2 = info["tris"]
        sx, sy, sz = info["size_xyz_m"]
        print(
            f"  {name:11s}  tris=[{t0:4d}, {t1:4d}, {t2:3d}]  colliders={info['colliders']:2d}  "
            f"size=({sx:.2f}x{sy:.2f}x{sz:.2f} m)  min_y={info['min_y_m']:+.4f}  "
            f"glb={info['glb_bytes']/1024:6.1f} KB  sha={info['sha256_12']}"
        )
    print(f"Total GLB bytes: {total_bytes / 1024:.1f} KB ({total_bytes / (1024 * 1024):.3f} MB)")

    if not args.no_renders:
        p_line = render_lineup(args.renders)
        print(f"Rendered {p_line} ({p_line.stat().st_size / 1024:.1f} KB)")
        p_close = render_closeups(args.renders)
        print(f"Rendered {p_close} ({p_close.stat().st_size / 1024:.1f} KB)")


if __name__ == "__main__":
    main()
