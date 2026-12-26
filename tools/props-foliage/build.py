#!/usr/bin/env python3
"""Single-command deterministic builder and Cycles CPU renderer for tools/props-foliage.

Usage:
    /home/antigravity/.cache/bpy531-venv/bin/python tools/props-foliage/build.py
    /home/antigravity/.cache/bpy531-venv/bin/python tools/props-foliage/build.py --out /tmp/run1 --no-renders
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
    "dry_stone_wall_straight": [0.35, 0.12, 0.0],
    "dry_stone_wall_corner": [0.35, 0.12, 0.0],
    "windswept_pine": [0.45, 0.16, 0.0],
    "coastal_gorse_clump": [0.30, 0.10, 0.0],
    "woodpile_shelter": [0.35, 0.12, 0.0],
    "village_signpost": [0.32, 0.11, 0.0],
    "timber_footbridge": [0.40, 0.14, 0.0],
}


def build_prop(name: str, out_dir: Path) -> dict[str, object]:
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
        "size_xyz_m": [
            round(max(xs) - min(xs), 3),
            round(max(ys_gltf) - min(ys_gltf), 3),
            round(max(zs_gltf) - min(zs_gltf), 3),
        ],
        "min_y_m": round(min(ys_gltf), 5),
    }


def _setup_cycles(res_x: int, res_y: int, samples: int = 20) -> None:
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
    scene.view_settings.view_transform = (
        "AgX" if "AgX" in [i.identifier for i in scene.view_settings.bl_rna.properties["view_transform"].enum_items] else "Filmic"
    )
    scene.view_settings.look = "None"
    scene.view_settings.exposure = 0.15

    world = bpy.data.worlds.new("NorthernHeadlandSky")
    scene.world = world
    nt = world.node_tree
    nt.nodes.clear()
    bg = nt.nodes.new("ShaderNodeBackground")
    bg.inputs["Color"].default_value = (0.56, 0.65, 0.75, 1.0)
    bg.inputs["Strength"].default_value = 0.85
    out = nt.nodes.new("ShaderNodeOutputWorld")
    nt.links.new(bg.outputs["Background"], out.inputs["Surface"])


def _add_studio_lights_and_ground(ground_size: float = 64.0) -> None:
    coll = bpy.context.scene.collection

    c = SolidCollector("ground_plane", seed=999)
    c.add_box((0.0, 0.0, -0.05), (ground_size, ground_size, 0.10), "surface:painted/granite", bevel=0.0, bevel_segs=0)
    g_obj = c.finalize_object(coll)
    g_mat = bpy.data.materials.new("HeadlandTurfGround")
    bsdf = g_mat.node_tree.nodes.get("Principled BSDF")
    bsdf.inputs["Base Color"].default_value = (0.39, 0.39, 0.35, 1.0)
    bsdf.inputs["Roughness"].default_value = 0.92
    g_obj.data.materials[0] = g_mat

    sun_data = bpy.data.lights.new("KeySun", type="SUN")
    sun_data.energy = 4.0
    sun_data.color = (1.0, 0.95, 0.86)
    sun_data.angle = math.radians(2.2)
    sun = bpy.data.objects.new("KeySun", sun_data)
    sun.rotation_euler = Euler((math.radians(50.0), math.radians(-18.0), math.radians(-40.0)), "XYZ")
    coll.objects.link(sun)

    rim_data = bpy.data.lights.new("RimLight", type="AREA")
    rim_data.energy = 150.0
    rim_data.size = 8.0
    rim_data.color = (0.74, 0.85, 1.0)
    rim = bpy.data.objects.new("RimLight", rim_data)
    rim.location = (-7.0, 8.5, 5.2)
    rim.rotation_euler = (Vector((0.0, 0.0, 1.2)) - rim.location).to_track_quat("-Z", "Y").to_euler()
    coll.objects.link(rim)


def _add_camera(eye: tuple[float, float, float], target: tuple[float, float, float], lens_mm: float = 34.0) -> bpy.types.Object:
    cam_data = bpy.data.cameras.new("Camera")
    cam_data.lens = lens_mm
    cam_data.clip_start = 0.02
    cam_data.clip_end = 140.0
    cam = bpy.data.objects.new("Camera", cam_data)
    cam.location = Vector(eye)
    cam.rotation_euler = (Vector(target) - cam.location).to_track_quat("-Z", "Y").to_euler()
    bpy.context.scene.collection.objects.link(cam)
    bpy.context.scene.camera = cam
    return cam


def _add_reference_figure_180(x_pos: float) -> bpy.types.Object:
    """Exact 1.80 m tall silhouette reference figure standing at z = 0.0."""
    c = SolidCollector("reference_figure_180", seed=777)
    mat = "surface:canvas"
    for sx in (-0.11, 0.11):
        c.add_box((x_pos + sx, -0.04, 0.05), (0.10, 0.24, 0.10), mat, bevel=0.012, bevel_segs=1)
        c.add_cylinder((x_pos + sx, 0.0, 0.09), (x_pos + sx * 0.9, 0.0, 0.88), 0.068, 0.082, sides=12, mat=mat, cap_bevel=0.008)
    c.add_box((x_pos, 0.0, 1.16), (0.40, 0.22, 0.64), mat, bevel=0.045, bevel_segs=2)
    for sx in (-0.25, 0.25):
        c.add_cylinder((x_pos + sx, 0.0, 1.44), (x_pos + sx * 1.08, -0.02, 0.78), 0.052, 0.042, sides=10, mat=mat, cap_bevel=0.008)
    c.add_cylinder((x_pos, 0.0, 1.46), (x_pos, 0.0, 1.57), 0.058, 0.055, sides=10, mat=mat, cap_bevel=0.005)
    c.add_lathe((x_pos, 0.0, 1.56), (0.0, 0.0, 1.0), [(0.0, 0.065), (0.04, 0.095), (0.12, 0.105), (0.20, 0.092), (0.24, 0.02)], sides=14, mat=mat)
    obj = c.finalize_object(bpy.context.scene.collection)
    m = bpy.data.materials.new("ScaleFigureMat")
    bsdf = m.node_tree.nodes.get("Principled BSDF")
    bsdf.inputs["Base Color"].default_value = (0.72, 0.34, 0.22, 1.0)
    bsdf.inputs["Roughness"].default_value = 0.62
    obj.data.materials[0] = m
    return obj


def _load_font(size: int) -> ImageFont.FreeTypeFont | ImageFont.ImageFont:
    for candidate in ("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"):
        if os.path.exists(candidate):
            return ImageFont.truetype(candidate, size)
    return ImageFont.load_default()


def render_lineup(renders_dir: Path) -> Path:
    """Render all 7 foliage & stone-wall village props beside a 1.80 m figure into renders/foliage_lineup.jpg."""
    reset_scene()
    _setup_cycles(1680, 740, samples=20)
    _add_studio_lights_and_ground(64.0)
    coll = bpy.context.scene.collection

    placements: list[tuple[str, float, float, float]] = [
        ("dry_stone_wall_straight", -5.85, 0.45, 10.0),
        ("dry_stone_wall_corner", -3.15, 0.45, -24.0),
        ("coastal_gorse_clump", -1.10, -0.55, 14.0),
        ("windswept_pine", 0.55, 1.15, -10.0),
        ("village_signpost", 2.85, -0.45, -18.0),
        ("woodpile_shelter", 4.75, 0.35, -16.0),
        ("timber_footbridge", 7.80, 0.15, -22.0),
    ]
    _add_reference_figure_180(-7.85)

    for name, px, py, yaw_deg in placements:
        collector, _ = PROP_BUILDERS[name](0)
        obj = collector.finalize_object(coll)
        obj.location = Vector((px, py, 0.0))
        obj.rotation_euler = Euler((0.0, 0.0, math.radians(yaw_deg)), "XYZ")

    _add_camera(eye=(0.45, -22.5, 3.60), target=(0.45, 0.30, 1.45), lens_mm=34.0)

    renders_dir.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile(suffix=".png", delete=False) as tmp:
        tmp_png = Path(tmp.name)
    try:
        bpy.context.scene.render.filepath = str(tmp_png)
        bpy.ops.render.render(write_still=True)
        img = Image.open(tmp_png).convert("RGB")
        draw = ImageDraw.Draw(img)
        font_title = _load_font(15)
        font_sub = _load_font(14)
        draw.rectangle([0, 0, img.width, 40], fill=(18, 22, 28))
        draw.text(
            (16, 11),
            "tools/props-foliage  |  1.8 m Ref  |  dry_stone_wall_straight  |  dry_stone_wall_corner  |  coastal_gorse_clump  |  windswept_pine  |  village_signpost  |  woodpile_shelter  |  timber_footbridge",
            fill=(240, 242, 245),
            font=font_title,
        )
        draw.rectangle([0, img.height - 30, img.width, img.height], fill=(18, 22, 28))
        draw.text(
            (16, img.height - 24),
            "Headless Blender 5.3.1 (Cycles CPU)  |  LOD0 geometry  |  Wind-sheared foliage pads (no lollipop spheres), battered dry-stone masonry, SI metres, shared assets/surfaces materials",
            fill=(195, 205, 215),
            font=font_sub,
        )
        out_jpg = renders_dir / "foliage_lineup.jpg"
        img.save(out_jpg, format="JPEG", quality=85, optimize=True)
        return out_jpg
    finally:
        tmp_png.unlink(missing_ok=True)


def render_closeups(renders_dir: Path) -> Path:
    """Render 0.5 m close-ups of all 7 props into renders/foliage_closeups.jpg (4x2 contact sheet)."""
    closeup_shots: list[tuple[str, str, tuple[float, float, float], tuple[float, float, float]]] = [
        (
            "dry_stone_wall_straight",
            "dry_stone_wall_straight (0.5 m) — canted coping",
            (0.0, -0.18, 0.96),
            (0.24, -0.60, 1.12),
        ),
        (
            "dry_stone_wall_corner",
            "dry_stone_wall_corner (0.5 m) — interlocking quoins",
            (-0.62, -0.62, 0.72),
            (-0.98, -0.96, 0.84),
        ),
        (
            "windswept_pine",
            "windswept_pine (0.5 m) — bough & cleaved pads",
            (0.82, 0.14, 2.26),
            (0.64, -0.32, 2.38),
        ),
        (
            "coastal_gorse_clump",
            "coastal_gorse_clump (0.5 m) — stems & blossoms",
            (0.14, -0.14, 0.42),
            (0.40, -0.56, 0.56),
        ),
        (
            "woodpile_shelter",
            "woodpile_shelter (0.5 m) — split logs & lean-to",
            (-0.42, -0.26, 0.78),
            (-0.18, -0.68, 0.94),
        ),
        (
            "village_signpost",
            "village_signpost (0.5 m) — fingerboards & straps",
            (0.18, -0.06, 1.92),
            (0.46, -0.46, 2.02),
        ),
        (
            "timber_footbridge",
            "timber_footbridge (0.5 m) — arch planks & rail",
            (-0.55, -0.46, 0.52),
            (-0.28, -0.88, 0.66),
        ),
    ]

    tile_w, tile_h = 420, 380
    sheet = Image.new("RGB", (tile_w * 4, tile_h * 2 + 44), (18, 22, 28))
    font_hdr = _load_font(20)
    font_lbl = _load_font(13)
    sdraw = ImageDraw.Draw(sheet)
    sdraw.text(
        (16, 10),
        "tools/props-foliage  |  0.5 m Close-Up Inspection Sheet (Dry-Stone Coping, Wind-Flagged Foliage & Village Timber)",
        fill=(240, 242, 245),
        font=font_hdr,
    )

    for idx, (name, caption, target, eye) in enumerate(closeup_shots):
        dist = (Vector(eye) - Vector(target)).length
        assert 0.46 <= dist <= 0.56, f"{name} closeup dist {dist:.3f} m not ~0.5 m"

        reset_scene()
        _setup_cycles(tile_w, tile_h - 30, samples=20)
        _add_studio_lights_and_ground(24.0)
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

        col, row = idx % 4, idx // 4
        ox, oy = col * tile_w, 44 + row * tile_h
        sheet.paste(tile, (ox, oy))
        sdraw.rectangle([ox, oy + tile_h - 30, ox + tile_w, oy + tile_h], fill=(24, 29, 36))
        sdraw.text((ox + 8, oy + tile_h - 22), caption, fill=(235, 238, 242), font=font_lbl)

    # 8th summary legend tile.
    ox, oy = 3 * tile_w, 44 + tile_h
    sdraw.rectangle([ox + 8, oy + 8, ox + tile_w - 8, oy + tile_h - 8], fill=(26, 32, 40), outline=(65, 78, 92), width=2)
    sdraw.text((ox + 20, oy + 26), "Foliage & Stone-Wall Kit", fill=(240, 242, 245), font=_load_font(18))
    notes = [
        "7 procedural props (bpy 5.3.1 CPU)",
        "Wind-flagged foliage pads (no blobs)",
        "Battered DSWA dry-stone masonry",
        "All edges beveled/chamfered",
        "Watertight closed solids (>= 12 mm)",
        "3 LODs: <= 6000 / 1500 / 300 tris",
        "<= 12 convex colliders per prop",
        "Shared assets/surfaces/* only",
        "Zero embedded textures",
        "100% SHA-256 deterministic",
    ]
    for i, line in enumerate(notes):
        sdraw.text((ox + 22, oy + 66 + i * 28), f"- {line}", fill=(205, 214, 224), font=_load_font(14))

    renders_dir.mkdir(parents=True, exist_ok=True)
    out_jpg = renders_dir / "foliage_closeups.jpg"
    sheet.save(out_jpg, format="JPEG", quality=85, optimize=True)
    return out_jpg


def main() -> None:
    parser = argparse.ArgumentParser(description="Build deterministic Northern Coastal Foliage & Village props.")
    parser.add_argument("--out", type=Path, default=HERE / "out")
    parser.add_argument("--renders", type=Path, default=HERE / "renders")
    parser.add_argument("--props", nargs="*", choices=PROP_NAMES, default=list(PROP_NAMES))
    parser.add_argument("--no-renders", action="store_true")
    args = parser.parse_args()

    args.out.mkdir(parents=True, exist_ok=True)
    print(f"Building {len(args.props)} foliage/village props into {args.out} (bpy {bpy.app.version_string})...")
    total_bytes = 0
    for name in args.props:
        info = build_prop(name, args.out)
        total_bytes += int(info["glb_bytes"])
        t0, t1, t2 = info["tris"]
        sx, sy, sz = info["size_xyz_m"]
        print(
            f"  {name:24s}  tris=[{t0:4d}, {t1:4d}, {t2:3d}]  colliders={info['colliders']:2d}  "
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
