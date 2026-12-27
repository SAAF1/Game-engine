#!/usr/bin/env python3
"""Photo-real Cycles CPU proof renderer for northern coastal dry-stone walls.

Produces three inspection sheets inside `tools/dry-stone-wall/renders/`:
  1. `wall_vs_photo.jpg`   - Low-sun raking light & overcast northern daylight views of all 3
                             modular sections joined on G16 coastal turf, beside G16 reference photos.
  2. `wall_bake_proof.jpg` - [High-Poly >=65k] vs [LOD0 <=6k + Baked 1024 Normal + G16] vs [Closeup 0.5m].
  3. `wall_lineup.jpg`     - All 3 modular wall sections beside a 1.80 m reference figure on coastal turf.

Uses the ACTUAL exported LOD0 meshes and committed 1024x1024 baked maps from `tools/dry-stone-wall/maps/`.
"""

from __future__ import annotations

import argparse
import math
import sys
import tempfile
from pathlib import Path

import bpy
import numpy as np
from mathutils import Euler, Vector
from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).resolve().parent
REPO_ROOT = HERE.parents[1]
if str(HERE) not in sys.path:
    sys.path.insert(0, str(HERE))

from bake_and_export import (  # noqa: E402
    _build_high_poly_object,
    _create_hp_rock_material,
    extract_tileable_moss_patch,
    resolve_photo_paths,
)
from wall_packer import build_straight_section  # noqa: E402


# ---------------------------------------------------------------------------
# Cycles scene & camera helpers
# ---------------------------------------------------------------------------

def _reset_cycles_scene(width: int, height: int, samples: int = 24) -> None:
    bpy.ops.wm.read_factory_settings(use_empty=True)
    sc = bpy.context.scene
    sc.render.engine = "CYCLES"
    sc.cycles.device = "CPU"
    sc.cycles.samples = samples
    sc.cycles.use_adaptive_sampling = True
    sc.cycles.adaptive_threshold = 0.03
    sc.cycles.use_denoising = True
    sc.cycles.max_bounces = 3
    sc.cycles.diffuse_bounces = 2
    sc.cycles.glossy_bounces = 1
    sc.cycles.transmission_bounces = 0
    sc.cycles.volume_bounces = 0
    sc.cycles.transparent_max_bounces = 2
    sc.render.resolution_x = width
    sc.render.resolution_y = height
    sc.render.resolution_percentage = 100
    sc.render.image_settings.file_format = "PNG"
    sc.view_settings.view_transform = "AgX"
    try:
        sc.view_settings.look = "AgX - Medium High Contrast"
    except Exception:
        pass
    sc.view_settings.exposure = 0.55


def _setup_sky(mode: str = "low_sun", sun_elev_deg: float = 17.0, sun_rot_deg: float = -48.0) -> None:
    """Fast, crisp northern coastal sky (low raking golden sun OR cool overcast daylight)."""
    sc = bpy.context.scene
    world = bpy.data.worlds.new(f"Sky_{mode}")
    sc.world = world
    nt = world.node_tree
    nt.nodes.clear()

    out = nt.nodes.new("ShaderNodeOutputWorld")
    bg = nt.nodes.new("ShaderNodeBackground")
    nt.links.new(bg.outputs["Background"], out.inputs["Surface"])

    tc = nt.nodes.new("ShaderNodeTexCoord")
    sep = nt.nodes.new("ShaderNodeSeparateXYZ")
    nt.links.new(tc.outputs["Generated"], sep.inputs["Vector"])
    ramp = nt.nodes.new("ShaderNodeValToRGB")
    nt.links.new(sep.outputs["Z"], ramp.inputs["Fac"])
    nt.links.new(ramp.outputs["Color"], bg.inputs["Color"])

    if mode == "overcast":
        # Cool diffuse northern coastal overcast sky (soft zenith-to-horizon gradient + soft cloud break key)
        ramp.color_ramp.elements[0].position = 0.0
        ramp.color_ramp.elements[0].color = (0.42, 0.46, 0.50, 1.0)
        e1 = ramp.color_ramp.elements.new(0.25)
        e1.color = (0.68, 0.73, 0.78, 1.0)
        ramp.color_ramp.elements[1].position = 1.0
        ramp.color_ramp.elements[1].color = (0.54, 0.60, 0.68, 1.0)
        bg.inputs["Strength"].default_value = 1.65

        sun_data = bpy.data.lights.new("CloudKey", type="SUN")
        sun_data.energy = 1.55
        sun_data.angle = math.radians(22.0)
        sun_data.color = (0.95, 0.97, 1.0)
        sun_ob = bpy.data.objects.new("CloudKey", sun_data)
        sun_ob.rotation_euler = Euler((math.radians(52.0), 0.0, math.radians(-38.0)), "XYZ")
        bpy.context.collection.objects.link(sun_ob)
        return

    # Crisp northern coastal late-afternoon sky gradient + physical raking low SUN lamp!
    ramp.color_ramp.elements[0].position = 0.0
    ramp.color_ramp.elements[0].color = (0.58, 0.52, 0.44, 1.0)  # warm horizon haze
    e1 = ramp.color_ramp.elements.new(0.18)
    e1.color = (0.42, 0.54, 0.70, 1.0)                           # pale coastal blue
    ramp.color_ramp.elements[1].position = 0.85
    ramp.color_ramp.elements[1].color = (0.16, 0.28, 0.48, 1.0)  # deep zenith blue
    bg.inputs["Strength"].default_value = 0.95

    sun_data = bpy.data.lights.new("LowCoastalSun", type="SUN")
    sun_data.energy = 4.6
    sun_data.angle = math.radians(1.0)  # crisp raking shadows across individual stones!
    sun_data.color = (1.0, 0.90, 0.76)  # warm low-angle northern coastal sun
    sun_ob = bpy.data.objects.new("LowCoastalSun", sun_data)
    # In Blender, SUN shines along local -Z.
    # For rotation_euler=(pitch, 0, yaw), ray direction is (sin(pitch)*sin(yaw), -sin(pitch)*cos(yaw), -cos(pitch)).
    # To shine from (-X, -Y) obliquely onto the -Y wall face (ray going toward +X, +Y, -Z):
    # sin(yaw) > 0 and -cos(yaw) > 0 -> yaw ~ 125 deg! (Wait: pitch > 0 gives local -Z -> (sin(p)sin(y), -sin(p)cos(y), -cos(p))).
    # Let's compute exact Euler from explicit sun-from direction vector so zero sign ambiguity!
    az = math.radians(sun_rot_deg)
    el = math.radians(sun_elev_deg)
    # Sun position direction (where sun sits in sky): az=0 is -Y (straight in front of wall),
    # az=-62 is front-left (-X, -Y) raking across the wall toward (+X, +Y)!
    sun_from = Vector((math.cos(el) * math.sin(az), -math.cos(el) * math.cos(az), math.sin(el)))
    sun_dir = -sun_from
    sun_ob.rotation_euler = sun_dir.to_track_quat("-Z", "Y").to_euler()
    bpy.context.collection.objects.link(sun_ob)


def _add_camera(loc: tuple[float, float, float], target: tuple[float, float, float], lens: float = 42.0) -> bpy.types.Object:
    cam_data = bpy.data.cameras.new("Cam")
    cam_data.lens = lens
    cam_data.clip_start = 0.05
    cam_data.clip_end = 250.0
    cam_ob = bpy.data.objects.new("Cam", cam_data)
    bpy.context.collection.objects.link(cam_ob)
    cam_ob.location = Vector(loc)
    direction = Vector(target) - cam_ob.location
    cam_ob.rotation_euler = direction.to_track_quat("-Z", "Y").to_euler()
    bpy.context.scene.camera = cam_ob
    return cam_ob


def _add_coastal_turf_ground(turf_photo: Path, size: float = 28.0) -> bpy.types.Object:
    """Create subtly undulating northern coastal turf ground plane textured with G16 turf_wind.jpg."""
    bpy.ops.mesh.primitive_grid_add(x_subdivisions=48, y_subdivisions=48, size=size, location=(0.0, 0.0, 0.0))
    ground = bpy.context.active_object
    ground.name = "CoastalTurf"

    for v in ground.data.vertices:
        r = math.hypot(v.co.x, v.co.y)
        fade = max(0.0, min(1.0, (r - 2.8) / 4.0))
        v.co.z = fade * (0.08 * math.sin(v.co.x * 0.45) * math.cos(v.co.y * 0.38) + 0.04 * math.sin(v.co.x * 1.1))
    ground.data.polygons.foreach_set("use_smooth", [True] * len(ground.data.polygons))
    ground.data.update()

    mat = bpy.data.materials.new("TurfMat")
    nt = mat.node_tree
    nt.nodes.clear()
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    bsdf.inputs["Roughness"].default_value = 0.92
    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])

    img = bpy.data.images.load(str(turf_photo), check_existing=True)
    img.colorspace_settings.name = "sRGB"

    tc = nt.nodes.new("ShaderNodeTexCoord")
    mp = nt.nodes.new("ShaderNodeMapping")
    mp.inputs["Scale"].default_value = (14.0, 14.0, 14.0)
    nt.links.new(tc.outputs["UV"], mp.inputs["Vector"])

    tex = nt.nodes.new("ShaderNodeTexImage")
    tex.image = img
    nt.links.new(mp.outputs["Vector"], tex.inputs["Vector"])
    nt.links.new(tex.outputs["Color"], bsdf.inputs["Base Color"])

    bw = nt.nodes.new("ShaderNodeRGBToBW")
    nt.links.new(tex.outputs["Color"], bw.inputs["Color"])
    bump = nt.nodes.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 0.55
    bump.inputs["Distance"].default_value = 0.025
    nt.links.new(bw.outputs["Val"], bump.inputs["Height"])
    nt.links.new(bump.outputs["Normal"], bsdf.inputs["Normal"])

    ground.data.materials.append(mat)
    return ground


def _create_baked_lp_material(maps_dir: Path, section_name: str) -> bpy.types.Material:
    """PBR material driven by our ACTUAL baked 1024x1024 Normal + AO + G16/G18 Color + ORM maps."""
    mat = bpy.data.materials.new(f"Baked_{section_name}")
    nt = mat.node_tree
    nt.nodes.clear()

    out = nt.nodes.new("ShaderNodeOutputMaterial")
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    bsdf.inputs["Metallic"].default_value = 0.0
    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])

    uv = nt.nodes.new("ShaderNodeUVMap")
    uv.uv_map = "UVMap"

    def load_tex(suffix: str, non_color: bool):
        p = maps_dir / f"{section_name}_{suffix}.webp"
        if not p.is_file():
            p = maps_dir / f"{section_name}_{suffix}.png"
        img = bpy.data.images.load(str(p), check_existing=True)
        img.colorspace_settings.name = "Non-Color" if non_color else "sRGB"
        node = nt.nodes.new("ShaderNodeTexImage")
        node.image = img
        nt.links.new(uv.outputs["UV"], node.inputs["Vector"])
        return node

    t_col = load_tex("color", non_color=False)
    t_nor = load_tex("normal", non_color=True)
    t_orm = load_tex("orm", non_color=True)

    sep_orm = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(t_orm.outputs["Color"], sep_orm.inputs["Color"])

    # Crevice AO is already baked into color.webp; use color directly so real Cycles GI handles bounce light!
    nt.links.new(t_col.outputs["Color"], bsdf.inputs["Base Color"])
    nt.links.new(sep_orm.outputs["Green"], bsdf.inputs["Roughness"])

    nmap = nt.nodes.new("ShaderNodeNormalMap")
    nmap.space = "TANGENT"
    nmap.uv_map = "UVMap"
    nmap.inputs["Strength"].default_value = 1.0
    nt.links.new(t_nor.outputs["Color"], nmap.inputs["Color"])
    nt.links.new(nmap.outputs["Normal"], bsdf.inputs["Normal"])

    return mat


def _import_lod0_from_glb(glb_path: Path, maps_dir: Path, section_name: str, loc=(0.0, 0.0, 0.0), rot_z_deg: float = 0.0) -> bpy.types.Object:
    """Import GLB, keep ONLY the LOD0 mesh, apply our committed 1024 baked maps, and place cleanly."""
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=str(glb_path))
    imported = [ob for ob in bpy.data.objects if ob not in before]

    lod0 = None
    for ob in imported:
        if ob.type == "MESH" and "_LOD0" in ob.name:
            lod0 = ob
        else:
            bpy.data.objects.remove(ob, do_unlink=True)

    if lod0 is None:
        raise RuntimeError(f"Could not find _LOD0 mesh in {glb_path}")

    if lod0.data.uv_layers:
        lod0.data.uv_layers[0].name = "UVMap"

    mat = _create_baked_lp_material(maps_dir, section_name)
    lod0.data.materials.clear()
    lod0.data.materials.append(mat)
    # CRITICAL: glTF importer sets rotation_mode='QUATERNION'; switch to 'XYZ' before rotating!
    lod0.rotation_mode = "XYZ"
    lod0.location = Vector(loc)
    lod0.rotation_euler = Euler((0.0, 0.0, math.radians(rot_z_deg)), "XYZ")
    return lod0


def _add_human_scale_figure(loc: tuple[float, float, float]) -> None:
    """Clean 1.80 m stylized reference silhouette figure (feet at z = 0.0, head crown at z = 1.80 m)."""
    mat = bpy.data.materials.new("ScaleFigureMat")
    bsdf = next(n for n in mat.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    bsdf.inputs["Base Color"].default_value = (0.14, 0.16, 0.19, 1.0)
    bsdf.inputs["Roughness"].default_value = 0.72

    parts = [
        ("cyl", 0.075, 0.86, -0.10, 0.0, 0.43),
        ("cyl", 0.075, 0.86,  0.10, 0.0, 0.43),
        ("cyl", 0.185, 0.62,  0.00, 0.0, 1.15),
        ("cyl", 0.055, 0.56, -0.24, 0.0, 1.14),
        ("cyl", 0.055, 0.56,  0.24, 0.0, 1.14),
        ("cyl", 0.060, 0.12,  0.00, 0.0, 1.52),
        ("sph", 0.115, 0.00,  0.00, 0.0, 1.685),
    ]
    x0, y0, z0 = loc
    for ptype, rad, h, dx, dy, dz in parts:
        if ptype == "cyl":
            bpy.ops.mesh.primitive_cylinder_add(vertices=24, radius=rad, depth=h, location=(x0 + dx, y0 + dy, z0 + dz))
        else:
            bpy.ops.mesh.primitive_uv_sphere_add(segments=24, ring_count=16, radius=rad, location=(x0 + dx, y0 + dy, z0 + dz))
        ob = bpy.context.active_object
        ob.data.polygons.foreach_set("use_smooth", [True] * len(ob.data.polygons))
        ob.data.materials.append(mat)


def _render_to_pil(tmp_png: Path) -> Image.Image:
    bpy.context.scene.render.filepath = str(tmp_png)
    bpy.ops.render.render(write_still=True)
    return Image.open(tmp_png).convert("RGB")


def _draw_label(img: Image.Image, text: str, xy: tuple[int, int] = (14, 12)) -> Image.Image:
    out = img.copy()
    draw = ImageDraw.Draw(out, "RGBA")
    try:
        font = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", 20)
    except Exception:
        font = ImageFont.load_default()
    bbox = draw.textbbox((0, 0), text, font=font)
    tw, th = bbox[2] - bbox[0], bbox[3] - bbox[1]
    pad = 8
    x, y = xy
    draw.rectangle([x - pad, y - pad // 2, x + tw + pad, y + th + pad], fill=(14, 17, 20, 200))
    draw.text((x, y), text, fill=(242, 244, 240, 255), font=font)
    return out


# ---------------------------------------------------------------------------
# Render 1: wall_vs_photo.jpg (Low-Sun + Overcast joined wall vs G16 photos)
# ---------------------------------------------------------------------------

def render_wall_vs_photo(
    raw_dir: Path,
    maps_dir: Path,
    photos: dict[str, Path],
    out_jpg: Path,
    samples: int = 16,
) -> None:
    pw, ph = 840, 560
    with tempfile.TemporaryDirectory(prefix="wall-render-vs-") as tmp:
        tmp_dir = Path(tmp)

        # Panel A: Low Coastal Sun (16 deg raking oblique light across the front stone faces!)
        # Joined seamlessly: End (rotated 180 at -2.01 -> cheek-end + tumbled stones on left, flat end touches Straight at -1.21!)
        # + Straight ([-1.25, +1.25]) + Corner (at +2.82 -> Leg A touches Straight at +1.22, Leg B turns 90 deg back!)
        _reset_cycles_scene(pw, ph, samples=samples)
        _setup_sky("low_sun", sun_elev_deg=16.0, sun_rot_deg=-62.0)
        _add_coastal_turf_ground(photos["turf_wind"])
        _import_lod0_from_glb(raw_dir / "dry_stone_wall_straight.glb", maps_dir, "dry_stone_wall_straight", loc=(0.0, 0.0, 0.0))
        _import_lod0_from_glb(raw_dir / "dry_stone_wall_corner.glb", maps_dir, "dry_stone_wall_corner", loc=(2.80, 0.0, 0.0))
        _import_lod0_from_glb(raw_dir / "dry_stone_wall_end.glb", maps_dir, "dry_stone_wall_end", loc=(-2.00, 0.0, 0.0), rot_z_deg=180.0)

        _add_camera(loc=(-2.45, -3.55, 1.32), target=(0.25, 0.10, 0.56), lens=38.0)
        p_sun = _render_to_pil(tmp_dir / "sun.png")

        # Panel B: Overcast Northern Daylight tighter oblique view along straight + corner quoins
        _reset_cycles_scene(pw, ph, samples=samples)
        _setup_sky("overcast")
        _add_coastal_turf_ground(photos["turf_wind"])
        _import_lod0_from_glb(raw_dir / "dry_stone_wall_straight.glb", maps_dir, "dry_stone_wall_straight", loc=(0.0, 0.0, 0.0))
        _import_lod0_from_glb(raw_dir / "dry_stone_wall_corner.glb", maps_dir, "dry_stone_wall_corner", loc=(2.80, 0.0, 0.0))
        _import_lod0_from_glb(raw_dir / "dry_stone_wall_end.glb", maps_dir, "dry_stone_wall_end", loc=(-2.00, 0.0, 0.0), rot_z_deg=180.0)

        _add_camera(loc=(1.70, -2.50, 1.08), target=(0.85, 0.05, 0.60), lens=44.0)
        p_ovc = _render_to_pil(tmp_dir / "ovc.png")

        # Panels C & D: G16 Reference Photos (rock_lichen & turf_wind)
        ref_rock = Image.open(photos["rock_lichen"]).convert("RGB").resize((pw, ph), Image.Resampling.LANCZOS)
        ref_turf = Image.open(photos["turf_wind"]).convert("RGB").resize((pw, ph), Image.Resampling.LANCZOS)

        sheet = Image.new("RGB", (pw * 2, ph * 2), (18, 20, 22))
        sheet.paste(_draw_label(p_sun, "Low Coastal Sun (16 deg Raking) - Joined LOD0 + 1024 Normal"), (0, 0))
        sheet.paste(_draw_label(p_ovc, "Overcast Northern Daylight - Random Rubble & Corner Quoins"), (pw, 0))
        sheet.paste(_draw_label(ref_rock, "Reference Photo: G16 rock_lichen.jpg"), (0, ph))
        sheet.paste(_draw_label(ref_turf, "Reference Photo: G16 turf_wind.jpg"), (pw, ph))

        out_jpg.parent.mkdir(parents=True, exist_ok=True)
        sheet.save(out_jpg, format="JPEG", quality=85, optimize=True)


# ---------------------------------------------------------------------------
# Render 2: wall_bake_proof.jpg ([HP >=65k] vs [LOD0 + 1024 Normal] vs [Closeup 0.5m])
# ---------------------------------------------------------------------------

def render_wall_bake_proof(
    raw_dir: Path,
    maps_dir: Path,
    photos: dict[str, Path],
    out_jpg: Path,
    samples: int = 16,
) -> None:
    pw, ph = 600, 560
    with tempfile.TemporaryDirectory(prefix="wall-render-proof-") as tmp:
        tmp_dir = Path(tmp)
        moss_patch = extract_tileable_moss_patch(photos["ivy_moss"], tmp_dir / "_moss.png")

        # Panel 1: High-Poly Sculpt (>= 170k tris) under crisp oblique raking sunlight
        _reset_cycles_scene(pw, ph, samples=samples)
        _setup_sky("low_sun", sun_elev_deg=18.0, sun_rot_deg=-58.0)
        _add_coastal_turf_ground(photos["turf_wind"])
        sec = build_straight_section()
        hp_obj, hp_tris = _build_high_poly_object(sec)
        hp_mat = _create_hp_rock_material(photos["rock_lichen"], moss_patch, mode="PBR_NORMAL")
        hp_obj.data.materials.clear()
        hp_obj.data.materials.append(hp_mat)
        _add_camera(loc=(0.45, -2.05, 0.96), target=(-0.05, 0.0, 0.58), lens=44.0)
        p_hp = _render_to_pil(tmp_dir / "hp.png")

        # Panel 2: LOD0 (<= 6k tris) + Baked 1024 Normal + AO + G16/G18 (EXACT same camera & light!)
        _reset_cycles_scene(pw, ph, samples=samples)
        _setup_sky("low_sun", sun_elev_deg=18.0, sun_rot_deg=-58.0)
        _add_coastal_turf_ground(photos["turf_wind"])
        lp0 = _import_lod0_from_glb(raw_dir / "dry_stone_wall_straight.glb", maps_dir, "dry_stone_wall_straight")
        lp0_tris = len(lp0.data.polygons)
        _add_camera(loc=(0.45, -2.05, 0.96), target=(-0.05, 0.0, 0.58), lens=44.0)
        p_lp = _render_to_pil(tmp_dir / "lp.png")

        # Panel 3: Closeup 0.5 m on LOD0 + Baked 1024 Normal + G16/G18
        _add_camera(loc=(0.24, -0.82, 0.68), target=(0.05, -0.26, 0.56), lens=48.0)
        p_close = _render_to_pil(tmp_dir / "close.png")

        sheet = Image.new("RGB", (pw * 3, ph), (18, 20, 22))
        sheet.paste(_draw_label(p_hp, f"High-Poly Sculpt ({hp_tris:,} tris)"), (0, 0))
        sheet.paste(_draw_label(p_lp, f"LOD0 ({lp0_tris:,} tris) + Baked 1024 Normal"), (pw, 0))
        sheet.paste(_draw_label(p_close, "Closeup 0.5 m (LOD0 + 1024 Normal + G16)"), (pw * 2, 0))

        out_jpg.parent.mkdir(parents=True, exist_ok=True)
        sheet.save(out_jpg, format="JPEG", quality=85, optimize=True)


# ---------------------------------------------------------------------------
# Render 3: wall_lineup.jpg (All 3 sections beside 1.80 m reference figure)
# ---------------------------------------------------------------------------

def render_wall_lineup(
    raw_dir: Path,
    maps_dir: Path,
    photos: dict[str, Path],
    out_jpg: Path,
    samples: int = 16,
) -> None:
    w, h = 1600, 660
    with tempfile.TemporaryDirectory(prefix="wall-render-lineup-") as tmp:
        tmp_dir = Path(tmp)
        _reset_cycles_scene(w, h, samples=samples)
        _setup_sky("low_sun", sun_elev_deg=20.0, sun_rot_deg=-52.0)
        _add_coastal_turf_ground(photos["turf_wind"])

        # Place 1.80 m human figure on far left, then Straight (2.5m), Corner (1.6x1.6m), Weathered End (1.6m)
        _add_human_scale_figure(loc=(-3.75, 0.0, 0.0))
        _import_lod0_from_glb(raw_dir / "dry_stone_wall_straight.glb", maps_dir, "dry_stone_wall_straight", loc=(-1.70, 0.0, 0.0))
        _import_lod0_from_glb(raw_dir / "dry_stone_wall_corner.glb", maps_dir, "dry_stone_wall_corner", loc=(1.35, -0.35, 0.0), rot_z_deg=-25.0)
        _import_lod0_from_glb(raw_dir / "dry_stone_wall_end.glb", maps_dir, "dry_stone_wall_end", loc=(3.20, 0.0, 0.0))

        _add_camera(loc=(0.10, -9.85, 2.00), target=(0.15, 0.15, 0.72), lens=34.0)
        im = _render_to_pil(tmp_dir / "lineup.png")
        im = _draw_label(im, "Dry-Stone Wall Lineup (LOD0 + 1024 Normal) | 1.80 m Figure | Straight (2.5m) | 90 deg Corner (1.6x1.6m) | Weathered End (1.6m)", (16, 14))

        out_jpg.parent.mkdir(parents=True, exist_ok=True)
        im.save(out_jpg, format="JPEG", quality=85, optimize=True)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--raw-dir", type=Path, default=REPO_ROOT / "out" / "dry-stone-wall")
    parser.add_argument("--maps-dir", type=Path, default=HERE / "maps")
    parser.add_argument("--renders-dir", type=Path, default=HERE / "renders")
    parser.add_argument("--photos-root", type=Path, default=None)
    parser.add_argument("--samples", type=int, default=16)
    parser.add_argument("--only", choices=["all", "vs_photo", "bake_proof", "lineup"], default="all")
    args = parser.parse_args()

    photos = resolve_photo_paths(args.photos_root)
    raw_dir = args.raw_dir.resolve()
    maps_dir = args.maps_dir.resolve()
    renders_dir = args.renders_dir.resolve()

    if args.only in ("all", "vs_photo"):
        print("Rendering 1/3: wall_vs_photo.jpg ...")
        render_wall_vs_photo(raw_dir, maps_dir, photos, renders_dir / "wall_vs_photo.jpg", samples=args.samples)
    if args.only in ("all", "bake_proof"):
        print("Rendering 2/3: wall_bake_proof.jpg ...")
        render_wall_bake_proof(raw_dir, maps_dir, photos, renders_dir / "wall_bake_proof.jpg", samples=args.samples)
    if args.only in ("all", "lineup"):
        print("Rendering 3/3: wall_lineup.jpg ...")
        render_wall_lineup(raw_dir, maps_dir, photos, renders_dir / "wall_lineup.jpg", samples=args.samples)
    print("Done rendering requested proof sheet(s).")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
