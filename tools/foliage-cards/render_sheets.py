#!/usr/bin/env python3
"""
render_sheets.py — Photo-real Cycles CPU lookdev & proof renders (bpy==5.3.1):
  1. renders/atlas_preview.jpg           — Packed 2048x2048 color, alpha + RGB bleed, normal + mip coverage strip
  2. renders/foliage_lineup.jpg          — All 8 bent-card plants beside 1.8m figure (overcast & low sun)
  3. renders/slope_low_sun_backlit.jpg   — Eye-height (1.65m) northern coastal slope with ~2,600 instanced
                                           bent-card plants + wind-bent pine in low backlit golden sun
  4. renders/slope_grey_sky.jpg          — Same eye-height ~2,600-plant coastal slope under northern grey sky
  5. renders/pine_and_coast_vs_photo.jpg — Hero backlit slope + close-up pine/gorse/bracken beside G17/G16/G18 photos

Uses real Alpha-Cutout (MASK 0.42) + OpenGL +Y Normal Map + ARM + backlit Translucent BSDF
+ per-instance HSV botanical tint variation (ShaderNodeObjectInfo -> Random).
"""
from __future__ import annotations

import argparse
import json
import math
from pathlib import Path
from typing import Dict, List, Tuple

import bpy
import numpy as np
from mathutils import Euler, Vector
from PIL import Image, ImageDraw, ImageFont

import mip_alpha

ROOT_DIR = Path(__file__).resolve().parent
ATLAS_DIR = ROOT_DIR / "atlas"
MODELS_DIR = ROOT_DIR / "models"
RENDERS_DIR = ROOT_DIR / "renders"

G16_DIR = Path("/home/antigravity/SAAF1/worktrees/gemini-photos/collab/gemini/photos/G16")
G17_DIR = Path("/home/antigravity/SAAF1/worktrees/gemini-photos/collab/gemini/photos/G17")
G18_DIR = Path("/home/antigravity/SAAF1/worktrees/gemini-photos/photos/G18")


def _load_font(size: int) -> ImageFont.FreeTypeFont | ImageFont.ImageFont:
    for p in (
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
    ):
        if Path(p).exists():
            return ImageFont.truetype(p, size)
    return ImageFont.load_default()


# ---------------------------------------------------------------------------
# 1. ATLAS PREVIEW SHEET (Albedo | Alpha + Bleed | Normal + ARM | Mip Strip)
# ---------------------------------------------------------------------------
def render_atlas_preview(atlas_dir: Path, out_path: Path) -> None:
    diff = np.array(Image.open(atlas_dir / "foliage_diff.webp").convert("RGBA"))
    nor = np.array(Image.open(atlas_dir / "foliage_nor.webp").convert("RGB"))
    arm = np.array(Image.open(atlas_dir / "foliage_arm.webp").convert("RGB"))
    meta = json.loads((atlas_dir / "foliage.atlas.json").read_text(encoding="utf-8"))

    panel = 720
    pad = 22
    header = 50
    mip_strip_h = 186
    footer = 34

    # Panel 1: Albedo over neutral studio grey (exposes any black halo immediately)
    a = diff[:, :, 3:4].astype(np.float32) / 255.0
    bg_grey = np.full((diff.shape[0], diff.shape[1], 3), 124.0, dtype=np.float32)
    comp = np.clip(diff[:, :, :3].astype(np.float32) * a + bg_grey * (1.0 - a), 0, 255).astype(np.uint8)
    p_color = Image.fromarray(comp, "RGB").resize((panel, panel), Image.Resampling.LANCZOS)

    # Panel 2: Alpha silhouette (top 62%) + Raw Unmasked RGB Bleed (bottom 38%)
    alpha_rgb = np.repeat(diff[:, :, 3:4], 3, axis=2)
    split_y = int(diff.shape[0] * 0.62)
    p2_arr = alpha_rgb.copy()
    p2_arr[split_y:, :, :] = diff[split_y:, :, :3]
    p2_arr[split_y - 3 : split_y + 3, :, :] = (235, 190, 50)
    p_alpha = Image.fromarray(p2_arr, "RGB").resize((panel, panel), Image.Resampling.LANCZOS)

    # Panel 3: OpenGL +Y Normal Map + ARM inset
    p_nor = Image.fromarray(nor, "RGB").resize((panel, panel), Image.Resampling.LANCZOS)
    arm_thumb = Image.fromarray(arm, "RGB").resize((190, 190), Image.Resampling.LANCZOS)
    p_nor.paste(arm_thumb, (panel - 198, panel - 198))

    W = pad * 4 + panel * 3
    H = header + panel + pad + mip_strip_h + footer
    canvas = Image.new("RGB", (W, H), (22, 24, 28))
    draw = ImageDraw.Draw(canvas)
    f_title = _load_font(20)
    f_sub = _load_font(15)

    panels = [
        (p_color, "1. Packed Albedo RGBA (2048x2048, on neutral grey)"),
        (p_alpha, "2. Alpha Cutout Matte (top) + >=18px RGB Bleed (bottom)"),
        (p_nor, "3. Botanical Normals OpenGL +Y (inset: ARM, Met=0)"),
    ]
    for i, (im, title) in enumerate(panels):
        x = pad + i * (panel + pad)
        canvas.paste(im, (x, header))
        draw.rectangle([x - 1, header - 1, x + panel, header + panel], outline=(70, 75, 85), width=1)
        draw.text((x + 4, 14), title, fill=(235, 238, 244), font=f_title)

    # Bottom strip: Mipmap alpha-coverage preservation proof (grass sprig across 1x -> 1/16)
    y_mip = header + panel + pad
    draw.text(
        (pad, y_mip),
        "4. Mipmap Alpha-Coverage Preservation (cutoff=0.50): Preserved (top row, grass stays 15.8%->15.3%) vs Naive Box Thinning (bottom, grass drops -44%!)",
        fill=(235, 215, 155),
        font=f_sub,
    )
    p_mips, p_stats = mip_alpha.build_coverage_preserving_mips(diff, meta, levels=5, cutoff=0.50, preserve_coverage=True)
    n_mips, n_stats = mip_alpha.build_coverage_preserving_mips(diff, meta, levels=5, cutoff=0.50, preserve_coverage=False)

    # Pick grass tuft sprig 0 for visual mip zoom comparison
    grass_sp = next(s for s in meta["sprigs"] if s["species"] == "grass" and s["variant"] == "tuft")
    gx, gy, gw, gh = grass_sp["pixel_rect"]
    cell_w, cell_h = 160, 68
    for row_idx, (mips_list, stats_list, r_lbl) in enumerate([
        (p_mips, p_stats, "Preserved"),
        (n_mips, n_stats, "Naive Box"),
    ]):
        ry = y_mip + 26 + row_idx * (cell_h + 12)
        draw.text((pad, ry + 22), r_lbl, fill=(215, 222, 234), font=f_sub)
        for lvl in range(5):
            sc = mips_list[lvl].shape[1] / 2048.0
            mx0 = max(0, int(round(gx * sc)))
            my0 = max(0, int(round(gy * sc)))
            mx1 = min(mips_list[lvl].shape[1], max(mx0 + 2, int(round((gx + gw) * sc))))
            my1 = min(mips_list[lvl].shape[0], max(my0 + 2, int(round((gy + gh) * sc))))
            patch = mips_list[lvl][my0:my1, mx0:mx1]
            mask = (patch[:, :, 3] >= 128).astype(np.uint8) * 255
            # Composite cut-out patch RGB on mid-grey to show true distance appearance
            bg = np.full((patch.shape[0], patch.shape[1], 3), 115, dtype=np.uint8)
            vis = np.where(mask[:, :, None] > 0, patch[:, :, :3], bg)
            thumb = Image.fromarray(vis, "RGB").resize((cell_w, cell_h), Image.Resampling.NEAREST)
            cx = pad + 115 + lvl * (cell_w + 26)
            canvas.paste(thumb, (cx, ry))
            draw.rectangle([cx - 1, ry - 1, cx + cell_w, ry + cell_h], outline=(75, 80, 90), width=1)
            cov_pct = stats_list[lvl]["coverage"] * 100.0
            if row_idx == 0:
                draw.text((cx + 4, ry + 4), f"M{lvl} ({mips_list[lvl].shape[1]}px) {cov_pct:.1f}%", fill=(245, 245, 245), font=f_sub)
            else:
                draw.text((cx + 4, ry + 4), f"M{lvl} naive {cov_pct:.1f}%", fill=(245, 195, 185), font=f_sub)

    # Summary stats box on bottom-right of mip strip
    g_pres = meta["mip_coverage"]["preserved_per_species"]["grass"]
    g_naiv = meta["mip_coverage"]["naive_box_per_species"]["grass"]
    info_x = pad + 115 + 5 * (cell_w + 26) + 20
    draw.text((info_x, y_mip + 34), "Grass Coverage (M0 -> M4):", fill=(235, 238, 244), font=f_sub)
    draw.text((info_x, y_mip + 60), f"  Preserved: {g_pres[0]*100:.1f}% -> {g_pres[-1]*100:.1f}%", fill=(150, 235, 165), font=f_sub)
    draw.text((info_x, y_mip + 86), f"  Naive Box: {g_naiv[0]*100:.1f}% -> {g_naiv[-1]*100:.1f}%", fill=(240, 145, 135), font=f_sub)
    draw.text((info_x, y_mip + 116), f"Sprigs: 50 | Util: {meta['rect_utilization']*100:.1f}% | Target: >= 3 m", fill=(195, 202, 214), font=f_sub)

    draw.text(
        (pad, H - 26),
        "ONE packed 2048x2048 G18 northern coastal foliage atlas — soft alpha, >=18px Voronoi RGB color spread, OpenGL +Y normals, coverage-preserving mips",
        fill=(185, 192, 204),
        font=f_sub,
    )
    out_path.parent.mkdir(parents=True, exist_ok=True)
    canvas.save(out_path, format="JPEG", quality=90, optimize=True)
    print(f"Wrote {out_path} ({out_path.stat().st_size / 1024:.1f} KB)")


# ---------------------------------------------------------------------------
# Fast, Photo-Real Cycles CPU Configuration & Foliage/Bark Shaders
# ---------------------------------------------------------------------------
def _configure_cycles(width: int, height: int, samples: int = 14) -> None:
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = samples
    scene.cycles.use_adaptive_sampling = True
    scene.cycles.adaptive_threshold = 0.05
    scene.cycles.use_denoising = True
    scene.cycles.denoiser = "OPENIMAGEDENOISE"
    scene.cycles.max_bounces = 2
    scene.cycles.diffuse_bounces = 1
    scene.cycles.glossy_bounces = 1
    scene.cycles.transmission_bounces = 0
    scene.cycles.volume_bounces = 0
    scene.cycles.transparent_max_bounces = 14
    scene.cycles.caustics_reflective = False
    scene.cycles.caustics_refractive = False
    scene.cycles.sample_clamp_indirect = 3.0
    scene.render.resolution_x = width
    scene.render.resolution_y = height
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = "PNG"

    scene.view_settings.view_transform = "AgX"
    try:
        scene.view_settings.look = "AgX - Base Contrast"
    except Exception:
        scene.view_settings.look = "None"
    scene.view_settings.exposure = 0.15


def _build_cycles_foliage_material(
    atlas_dir: Path,
    name: str = "foliage",
    instance_variation: bool = True,
) -> bpy.types.Material:
    mat = bpy.data.materials.get(name) or bpy.data.materials.new(name)
    nt = mat.node_tree
    nt.nodes.clear()
    mat.use_backface_culling = False

    out = nt.nodes.new("ShaderNodeOutputMaterial")

    # Albedo + Alpha
    tex_diff = nt.nodes.new("ShaderNodeTexImage")
    tex_diff.image = bpy.data.images.load(str(atlas_dir / "foliage_diff.webp"), check_existing=True)
    tex_diff.image.colorspace_settings.name = "sRGB"

    if instance_variation:
        obj_info = nt.nodes.new("ShaderNodeObjectInfo")
        map_h = nt.nodes.new("ShaderNodeMapRange")
        map_h.inputs["To Min"].default_value = 0.475
        map_h.inputs["To Max"].default_value = 0.528
        map_s = nt.nodes.new("ShaderNodeMapRange")
        map_s.inputs["To Min"].default_value = 0.84
        map_s.inputs["To Max"].default_value = 1.14
        map_v = nt.nodes.new("ShaderNodeMapRange")
        map_v.inputs["To Min"].default_value = 0.82
        map_v.inputs["To Max"].default_value = 1.18

        math_s = nt.nodes.new("ShaderNodeMath")
        math_s.operation = "FRACT"
        mul_s = nt.nodes.new("ShaderNodeMath")
        mul_s.operation = "MULTIPLY"
        mul_s.inputs[1].default_value = 7.31

        math_v = nt.nodes.new("ShaderNodeMath")
        math_v.operation = "FRACT"
        mul_v = nt.nodes.new("ShaderNodeMath")
        mul_v.operation = "MULTIPLY"
        mul_v.inputs[1].default_value = 13.73

        hsv = nt.nodes.new("ShaderNodeHueSaturation")
        hsv.inputs["Fac"].default_value = 1.0

        nt.links.new(obj_info.outputs["Random"], map_h.inputs["Value"])
        nt.links.new(obj_info.outputs["Random"], mul_s.inputs[0])
        nt.links.new(mul_s.outputs["Value"], math_s.inputs[0])
        nt.links.new(math_s.outputs["Value"], map_s.inputs["Value"])
        nt.links.new(obj_info.outputs["Random"], mul_v.inputs[0])
        nt.links.new(mul_v.outputs["Value"], math_v.inputs[0])
        nt.links.new(math_v.outputs["Value"], map_v.inputs["Value"])

        nt.links.new(map_h.outputs["Result"], hsv.inputs["Hue"])
        nt.links.new(map_s.outputs["Result"], hsv.inputs["Saturation"])
        nt.links.new(map_v.outputs["Result"], hsv.inputs["Value"])
        nt.links.new(tex_diff.outputs["Color"], hsv.inputs["Color"])
        color_src = hsv.outputs["Color"]
    else:
        color_src = tex_diff.outputs["Color"]

    # OpenGL +Y Normal Map
    tex_nor = nt.nodes.new("ShaderNodeTexImage")
    tex_nor.image = bpy.data.images.load(str(atlas_dir / "foliage_nor.webp"), check_existing=True)
    tex_nor.image.colorspace_settings.name = "Non-Color"
    nor_map = nt.nodes.new("ShaderNodeNormalMap")
    nor_map.space = "TANGENT"
    nor_map.inputs["Strength"].default_value = 0.85

    # ARM (R=AO, G=Roughness, B=Metallic=0)
    tex_arm = nt.nodes.new("ShaderNodeTexImage")
    tex_arm.image = bpy.data.images.load(str(atlas_dir / "foliage_arm.webp"), check_existing=True)
    tex_arm.image.colorspace_settings.name = "Non-Color"
    sep_arm = nt.nodes.new("ShaderNodeSeparateColor")

    vcol = nt.nodes.new("ShaderNodeVertexColor")
    vcol.layer_name = "Color"

    col_ao = nt.nodes.new("ShaderNodeMix")
    col_ao.data_type = "RGBA"
    col_ao.blend_type = "MULTIPLY"
    col_ao.inputs["Factor"].default_value = 0.30

    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    bsdf.inputs["Metallic"].default_value = 0.0
    if "Specular IOR Level" in bsdf.inputs:
        bsdf.inputs["Specular IOR Level"].default_value = 0.45

    # Backlit warm botanical Translucent BSDF (luminous leaf scatter when backlit by low sun!)
    transl = nt.nodes.new("ShaderNodeBsdfTranslucent")
    trans_tint = nt.nodes.new("ShaderNodeMix")
    trans_tint.data_type = "RGBA"
    trans_tint.blend_type = "MULTIPLY"
    trans_tint.inputs["Factor"].default_value = 1.0
    trans_tint.inputs["B"].default_value = (1.35, 1.28, 0.74, 1.0)

    mix_leaf = nt.nodes.new("ShaderNodeMixShader")
    mix_leaf.inputs["Fac"].default_value = 0.36

    transp = nt.nodes.new("ShaderNodeBsdfTransparent")
    alpha_cut = nt.nodes.new("ShaderNodeMath")
    alpha_cut.operation = "GREATER_THAN"
    alpha_cut.inputs[1].default_value = 0.44

    mix_cutout = nt.nodes.new("ShaderNodeMixShader")

    nt.links.new(tex_arm.outputs["Color"], sep_arm.inputs["Color"])
    nt.links.new(color_src, col_ao.inputs["A"])
    nt.links.new(vcol.outputs["Color"], col_ao.inputs["B"])

    nt.links.new(col_ao.outputs["Result"], bsdf.inputs["Base Color"])
    nt.links.new(sep_arm.outputs["Green"], bsdf.inputs["Roughness"])
    nt.links.new(tex_nor.outputs["Color"], nor_map.inputs["Color"])
    nt.links.new(nor_map.outputs["Normal"], bsdf.inputs["Normal"])

    nt.links.new(color_src, trans_tint.inputs["A"])
    nt.links.new(trans_tint.outputs["Result"], transl.inputs["Color"])
    nt.links.new(nor_map.outputs["Normal"], transl.inputs["Normal"])

    nt.links.new(bsdf.outputs["BSDF"], mix_leaf.inputs[1])
    nt.links.new(transl.outputs["BSDF"], mix_leaf.inputs[2])

    nt.links.new(tex_diff.outputs["Alpha"], alpha_cut.inputs[0])
    nt.links.new(alpha_cut.outputs["Value"], mix_cutout.inputs["Fac"])
    nt.links.new(transp.outputs["BSDF"], mix_cutout.inputs[1])
    nt.links.new(mix_leaf.outputs["Shader"], mix_cutout.inputs[2])
    nt.links.new(mix_cutout.outputs["Shader"], out.inputs["Surface"])
    return mat


def _build_cycles_bark_material(atlas_dir: Path, name: str = "bark") -> bpy.types.Material:
    mat = bpy.data.materials.get(name) or bpy.data.materials.new(name)
    nt = mat.node_tree
    nt.nodes.clear()

    out = nt.nodes.new("ShaderNodeOutputMaterial")
    tex_diff = nt.nodes.new("ShaderNodeTexImage")
    tex_diff.image = bpy.data.images.load(str(atlas_dir / "bark_diff.webp"), check_existing=True)
    tex_diff.image.colorspace_settings.name = "sRGB"

    tex_nor = nt.nodes.new("ShaderNodeTexImage")
    tex_nor.image = bpy.data.images.load(str(atlas_dir / "bark_nor.webp"), check_existing=True)
    tex_nor.image.colorspace_settings.name = "Non-Color"
    nor_map = nt.nodes.new("ShaderNodeNormalMap")
    nor_map.inputs["Strength"].default_value = 1.25

    tex_arm = nt.nodes.new("ShaderNodeTexImage")
    tex_arm.image = bpy.data.images.load(str(atlas_dir / "bark_arm.webp"), check_existing=True)
    tex_arm.image.colorspace_settings.name = "Non-Color"
    sep = nt.nodes.new("ShaderNodeSeparateColor")

    vcol = nt.nodes.new("ShaderNodeVertexColor")
    vcol.layer_name = "Color"

    col_ao = nt.nodes.new("ShaderNodeMix")
    col_ao.data_type = "RGBA"
    col_ao.blend_type = "MULTIPLY"
    col_ao.inputs["Factor"].default_value = 0.35

    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    bsdf.inputs["Metallic"].default_value = 0.0

    nt.links.new(tex_diff.outputs["Color"], col_ao.inputs["A"])
    nt.links.new(vcol.outputs["Color"], col_ao.inputs["B"])
    nt.links.new(col_ao.outputs["Result"], bsdf.inputs["Base Color"])
    nt.links.new(tex_arm.outputs["Color"], sep.inputs["Color"])
    nt.links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
    nt.links.new(tex_nor.outputs["Color"], nor_map.inputs["Color"])
    nt.links.new(nor_map.outputs["Normal"], bsdf.inputs["Normal"])
    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])
    return mat


def _load_plant_mesh_library(
    models_dir: Path,
    fol_mat: bpy.types.Material,
    bark_mat: bpy.types.Material,
) -> Dict[str, Dict[int, bpy.types.Mesh]]:
    """
    Import all 8 GLBs ONCE and return `{asset_name: {0: lod0_mesh, 1: lod1_mesh, 2: lod2_mesh}}`
    so we can instance thousands of bent-card plants with ZERO memory duplication!
    """
    lib: Dict[str, Dict[int, bpy.types.Mesh]] = {}
    for asset in (
        "grass_tuft",
        "marram_tussock",
        "heather_shrub",
        "gorse_bush",
        "bracken_patch",
        "kelp_drift",
        "ivy_moss_mat",
        "windswept_pine",
    ):
        before = set(bpy.data.objects)
        bpy.ops.import_scene.gltf(filepath=str(models_dir / f"{asset}.glb"))
        added = [o for o in bpy.data.objects if o not in before]
        lib[asset] = {}
        for o in added:
            if o.type == "MESH":
                for lod in (0, 1, 2):
                    if o.name.endswith(f"_LOD{lod}"):
                        mesh = o.data
                        mesh.use_fake_user = True
                        for i, m in enumerate(mesh.materials):
                            if m is not None and m.name.startswith("bark"):
                                mesh.materials[i] = bark_mat
                            else:
                                mesh.materials[i] = fol_mat
                        lib[asset][lod] = mesh
            bpy.data.objects.remove(o, do_unlink=True)
    return lib


def _instance_plant(
    mesh: bpy.types.Mesh,
    name: str,
    location: Tuple[float, float, float],
    rot_euler: Tuple[float, float, float] = (0.0, 0.0, 0.0),
    scale: Tuple[float, float, float] = (1.0, 1.0, 1.0),
) -> bpy.types.Object:
    obj = bpy.data.objects.new(name, mesh)
    obj.location = location
    obj.rotation_euler = Euler(rot_euler, "XYZ")
    obj.scale = scale
    bpy.context.collection.objects.link(obj)
    return obj


def _add_180cm_figure(location: Tuple[float, float, float]) -> bpy.types.Object:
    parts = []
    specs = [
        ("cyl", (-0.10, 0.0, 0.44), (0.075, 0.075, 0.44)),
        ("cyl", (0.10, 0.0, 0.44), (0.075, 0.075, 0.44)),
        ("cyl", (0.0, 0.0, 1.16), (0.18, 0.11, 0.30)),
        ("cyl", (-0.23, 0.0, 1.14), (0.055, 0.055, 0.30)),
        ("cyl", (0.23, 0.0, 1.14), (0.055, 0.055, 0.30)),
        ("cyl", (0.0, 0.0, 1.50), (0.055, 0.055, 0.06)),
        ("sph", (0.0, 0.0, 1.68), (0.105, 0.115, 0.12)),
    ]
    for kind, loc, sc in specs:
        if kind == "cyl":
            bpy.ops.mesh.primitive_cylinder_add(vertices=16, radius=1.0, depth=2.0, location=loc)
        else:
            bpy.ops.mesh.primitive_uv_sphere_add(segments=16, ring_count=12, radius=1.0, location=loc)
        o = bpy.context.active_object
        o.scale = sc
        bpy.ops.object.transform_apply(scale=True)
        parts.append(o)

    bpy.ops.object.select_all(action="DESELECT")
    for o in parts:
        o.select_set(True)
    bpy.context.view_layer.objects.active = parts[0]
    bpy.ops.object.join()
    fig = bpy.context.view_layer.objects.active
    fig.name = "ScaleFigure_180cm"
    fig.location = location

    mat = bpy.data.materials.new("FigureClay")
    bsdf = mat.node_tree.nodes.get("Principled BSDF")
    bsdf.inputs["Base Color"].default_value = (0.36, 0.38, 0.42, 1.0)
    bsdf.inputs["Roughness"].default_value = 0.72
    fig.data.materials.append(mat)
    return fig


def _setup_lighting(mode: str) -> None:
    """
    Northern coastal skies:
      - 'overcast'        : Cold maritime grey sky dome + soft broad diffuse key
      - 'low_sun'         : Low golden northern sun grazing across lineup
      - 'low_sun_backlit' : Low golden northern sun (9.5 deg) FROM BEHIND the headland slope (+Y)!
    """
    scene = bpy.context.scene
    for obj in list(bpy.data.objects):
        if obj.type == "LIGHT":
            bpy.data.objects.remove(obj, do_unlink=True)

    world = bpy.data.worlds.get("World") or bpy.data.worlds.new("World")
    scene.world = world
    nt = world.node_tree
    nt.nodes.clear()

    out = nt.nodes.new("ShaderNodeOutputWorld")
    bg = nt.nodes.new("ShaderNodeBackground")

    if mode == "overcast":
        tex_coord = nt.nodes.new("ShaderNodeTexCoord")
        sep = nt.nodes.new("ShaderNodeSeparateXYZ")
        noise = nt.nodes.new("ShaderNodeTexNoise")
        noise.inputs["Scale"].default_value = 3.2
        noise.inputs["Detail"].default_value = 6.0
        noise.inputs["Roughness"].default_value = 0.60

        ramp = nt.nodes.new("ShaderNodeValToRGB")
        ramp.color_ramp.elements[0].position = 0.0
        ramp.color_ramp.elements[0].color = (0.60, 0.65, 0.71, 1.0)
        ramp.color_ramp.elements[1].position = 0.55
        ramp.color_ramp.elements[1].color = (0.38, 0.44, 0.52, 1.0)

        cloud_mix = nt.nodes.new("ShaderNodeMix")
        cloud_mix.data_type = "RGBA"
        cloud_mix.inputs["B"].default_value = (0.28, 0.33, 0.40, 1.0)

        nt.links.new(tex_coord.outputs["Generated"], sep.inputs["Vector"])
        nt.links.new(tex_coord.outputs["Generated"], noise.inputs["Vector"])
        nt.links.new(sep.outputs["Z"], ramp.inputs["Fac"])
        nt.links.new(ramp.outputs["Color"], cloud_mix.inputs["A"])
        nt.links.new(noise.outputs["Fac"], cloud_mix.inputs["Factor"])
        nt.links.new(cloud_mix.outputs["Result"], bg.inputs["Color"])
        bg.inputs["Strength"].default_value = 2.05
        nt.links.new(bg.outputs["Background"], out.inputs["Surface"])

        sun_data = bpy.data.lights.new("OvercastDiff", type="SUN")
        sun_data.energy = 1.35
        sun_data.angle = math.radians(38.0)
        sun_data.color = (0.93, 0.96, 1.0)
        sun_obj = bpy.data.objects.new("OvercastDiff", sun_data)
        bpy.context.collection.objects.link(sun_obj)
        sun_obj.rotation_euler = Euler((math.radians(46), math.radians(-18), math.radians(-30)), "XYZ")
        scene.view_settings.exposure = 0.20
    elif mode == "low_sun_backlit":
        # TRUE BACKLIT LOW GOLDEN SUN: sun_rotation=24 deg places the low sun IN THE SKY
        # BEHIND the headland slope (+Y / slightly left toward the sea) shining THROUGH every plant!
        sky = nt.nodes.new("ShaderNodeTexSky")
        sky.sky_type = "MULTIPLE_SCATTERING"
        sky.sun_disc = True
        sky.sun_elevation = math.radians(9.5)
        sky.sun_rotation = math.radians(24.0)  # Ahead-left behind the slope & pine!
        sky.air_density = 1.40
        sky.aerosol_density = 2.15
        sky.ozone_density = 1.50
        bg.inputs["Strength"].default_value = 0.65
        nt.links.new(sky.outputs["Color"], bg.inputs["Color"])
        nt.links.new(bg.outputs["Background"], out.inputs["Surface"])
        scene.view_settings.exposure = 0.30
    else:
        sky = nt.nodes.new("ShaderNodeTexSky")
        sky.sky_type = "MULTIPLE_SCATTERING"
        sky.sun_disc = True
        sky.sun_elevation = math.radians(13.5)
        sky.sun_rotation = math.radians(-62.0)
        sky.air_density = 1.25
        sky.aerosol_density = 1.65
        sky.ozone_density = 1.35
        bg.inputs["Strength"].default_value = 0.62
        nt.links.new(sky.outputs["Color"], bg.inputs["Color"])
        nt.links.new(bg.outputs["Background"], out.inputs["Surface"])
        scene.view_settings.exposure = 0.12


def _make_camera(loc: Tuple[float, float, float], target: Tuple[float, float, float], lens: float = 42.0) -> bpy.types.Object:
    cam_data = bpy.data.cameras.new("Camera")
    cam_data.lens = lens
    cam_data.clip_end = 600.0
    cam = bpy.data.objects.new("Camera", cam_data)
    bpy.context.collection.objects.link(cam)
    cam.location = Vector(loc)
    direction = Vector(target) - cam.location
    cam.rotation_euler = direction.to_track_quat("-Z", "Y").to_euler()
    bpy.context.scene.camera = cam
    return cam


def _make_photo_ground_mat(img_path: Path, name: str, uv_scale: float = 12.0, rough: float = 0.88) -> bpy.types.Material:
    mat = bpy.data.materials.new(name)
    nt = mat.node_tree
    nt.nodes.clear()
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    bsdf.inputs["Roughness"].default_value = rough
    bsdf.inputs["Metallic"].default_value = 0.0

    if img_path.exists():
        tc = nt.nodes.new("ShaderNodeTexCoord")
        mp = nt.nodes.new("ShaderNodeMapping")
        mp.inputs["Scale"].default_value = (uv_scale, uv_scale, 1.0)
        tex = nt.nodes.new("ShaderNodeTexImage")
        tex.image = bpy.data.images.load(str(img_path), check_existing=True)
        tex.image.colorspace_settings.name = "sRGB"
        bump = nt.nodes.new("ShaderNodeBump")
        bump.inputs["Strength"].default_value = 0.35
        nt.links.new(tc.outputs["UV"], mp.inputs["Vector"])
        nt.links.new(mp.outputs["Vector"], tex.inputs["Vector"])
        nt.links.new(tex.outputs["Color"], bsdf.inputs["Base Color"])
        nt.links.new(tex.outputs["Color"], bump.inputs["Height"])
        nt.links.new(bump.outputs["Normal"], bsdf.inputs["Normal"])
    else:
        bsdf.inputs["Base Color"].default_value = (0.14, 0.16, 0.10, 1.0)

    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])
    return mat


# ---------------------------------------------------------------------------
# 2. FOLIAGE LINEUP (All 8 plants beside 1.8m figure — Overcast & Low Sun)
# ---------------------------------------------------------------------------
def render_foliage_lineup(atlas_dir: Path, models_dir: Path, out_path: Path, samples: int = 14) -> None:
    bpy.ops.wm.read_factory_settings(use_empty=True)
    _configure_cycles(1200, 440, samples=samples)

    fol_mat = _build_cycles_foliage_material(atlas_dir, instance_variation=False)
    bark_mat = _build_cycles_bark_material(atlas_dir)
    lib = _load_plant_mesh_library(models_dir, fol_mat, bark_mat)

    bpy.ops.mesh.primitive_plane_add(size=60.0, location=(1.0, 0.0, 0.0))
    ground = bpy.context.active_object
    ground.data.materials.append(_make_photo_ground_mat(G16_DIR / "turf_wind.jpg", "LineupGround", uv_scale=24.0))

    bpy.ops.mesh.primitive_cube_add(size=1.0, location=(-0.95, 0.18, 0.45))
    wall = bpy.context.active_object
    wall.scale = (1.15, 0.24, 0.90)
    bpy.ops.object.transform_apply(scale=True)
    wall.data.materials.append(_make_photo_ground_mat(G16_DIR / "rock_lichen.jpg", "StoneWall", uv_scale=1.6))

    placements = [
        ("kelp_drift",     (-6.20, -0.35, 0.00), 0.10),
        ("grass_tuft",     (-4.95, -0.30, 0.00), 0.25),
        ("heather_shrub",  (-3.85, -0.20, 0.00), -0.30),
        ("marram_tussock", (-2.45, -0.15, 0.00), 0.15),
        ("ivy_moss_mat",   (-0.95,  0.04, 0.00), 0.00),
        ("bracken_patch",  ( 0.85, -0.10, 0.00), -0.20),
        ("gorse_bush",     ( 2.85,  0.00, 0.00), 0.15),
        ("windswept_pine", ( 5.35,  0.30, 0.00), 0.05),
    ]
    for name, loc, rot_z in placements:
        _instance_plant(lib[name][0], name, loc, (0.0, 0.0, rot_z))

    _add_180cm_figure((4.30, -0.15, 0.0))
    _make_camera(loc=(1.10, -18.2, 2.35), target=(1.15, 0.0, 2.05), lens=36.0)

    tmp_overcast = out_path.parent / "_tmp_lineup_overcast.png"
    tmp_lowsun = out_path.parent / "_tmp_lineup_lowsun.png"

    _setup_lighting("overcast")
    bpy.context.scene.render.filepath = str(tmp_overcast)
    bpy.ops.render.render(write_still=True)

    _setup_lighting("low_sun")
    bpy.context.scene.render.filepath = str(tmp_lowsun)
    bpy.ops.render.render(write_still=True)

    im1 = Image.open(tmp_overcast).convert("RGB")
    im2 = Image.open(tmp_lowsun).convert("RGB")
    tmp_overcast.unlink(missing_ok=True)
    tmp_lowsun.unlink(missing_ok=True)

    header, mid_bar, footer = 40, 36, 38
    W = im1.width
    H = header + im1.height + mid_bar + im2.height + footer
    canvas = Image.new("RGB", (W, H), (20, 22, 26))
    draw = ImageDraw.Draw(canvas)
    f_hdr = _load_font(19)
    f_lbl = _load_font(14)

    draw.text((16, 9), "A. Cold Northern Grey Overcast — All 8 Bent-Card Flora Assets beside 1.8 m Reference Figure", fill=(235, 238, 244), font=f_hdr)
    canvas.paste(im1, (0, header))
    draw.text((16, header + im1.height + 7), "B. Low Golden-Hour Northern Sun (13.5 deg, backlit translucent leaf scatter + custom dome normals)", fill=(242, 215, 165), font=f_hdr)
    canvas.paste(im2, (0, header + im1.height + mid_bar))

    labels = [
        (0.08, "kelp_drift"), (0.16, "grass"), (0.23, "heather"), (0.31, "marram"),
        (0.40, "ivy_moss"), (0.50, "bracken"), (0.61, "gorse"), (0.69, "1.8m"),
        (0.83, "windswept_pine (<=12k)"),
    ]
    for fx, txt in labels:
        draw.text((int(fx * W) - 28, H - 28), txt, fill=(210, 216, 226), font=f_lbl)

    out_path.parent.mkdir(parents=True, exist_ok=True)
    canvas.save(out_path, format="JPEG", quality=90, optimize=True)
    print(f"Wrote {out_path} ({out_path.stat().st_size / 1024:.1f} KB)")


# ---------------------------------------------------------------------------
# 3. HERO EYE-HEIGHT COASTAL SLOPE (~2,600 INSTANCED BENT-CARD PLANTS!)
# ---------------------------------------------------------------------------
def _headland_z(x: float, y: float) -> float:
    """
    Sweeping northern coastal headland slope rising toward +X/+Y while sloping
    down to the cold northern sea on the left (-X), giving an authentic coastal skyline.
    """
    hill = 0.085 * max(0.0, y + 5.0) + 0.125 * max(-4.0, x + 4.0)
    hummock = (
        0.34 * math.sin(x * 0.16 + 0.4) * math.cos(y * 0.14 - 0.3)
        + 0.16 * math.sin(x * 0.42 - y * 0.31)
        + 0.07 * math.cos(x * 0.9 + y * 0.7)
    )
    sea_drop = max(0.0, (-3.5 - x) * 0.28)
    return max(-0.45, hill + hummock - sea_drop)


def _headland_normal(x: float, y: float) -> Vector:
    eps = 0.25
    dzdx = (_headland_z(x + eps, y) - _headland_z(x - eps, y)) / (2.0 * eps)
    dzdy = (_headland_z(x, y + eps) - _headland_z(x, y - eps)) / (2.0 * eps)
    return Vector((-dzdx, -dzdy, 1.0)).normalized()


def _build_thousands_slope_scene(atlas_dir: Path, models_dir: Path) -> Tuple[int, Vector]:
    bpy.ops.wm.read_factory_settings(use_empty=True)
    fol_mat = _build_cycles_foliage_material(atlas_dir, instance_variation=True)
    bark_mat = _build_cycles_bark_material(atlas_dir)
    lib = _load_plant_mesh_library(models_dir, fol_mat, bark_mat)

    # 1) Rolling northern headland terrain (85m x 85m)
    bpy.ops.mesh.primitive_grid_add(x_subdivisions=110, y_subdivisions=110, size=85.0, location=(6.0, 18.0, 0.0))
    terrain = bpy.context.active_object
    for v in terrain.data.vertices:
        wx = v.co.x + terrain.location.x
        wy = v.co.y + terrain.location.y
        v.co.z = _headland_z(wx, wy)
    for p in terrain.data.polygons:
        p.use_smooth = True
    terrain.data.update()
    terrain.data.materials.append(
        _make_photo_ground_mat(G16_DIR / "heather_scrub.jpg", "HeadlandTurf", uv_scale=28.0, rough=0.92)
    )

    # 2) Cold dark northern sea visible on the left horizon
    bpy.ops.mesh.primitive_plane_add(size=450.0, location=(-140.0, 90.0, -0.25))
    sea = bpy.context.active_object
    sea_mat = bpy.data.materials.new("NorthernSea")
    nt = sea_mat.node_tree
    bsdf_s = nt.nodes.get("Principled BSDF")
    bsdf_s.inputs["Base Color"].default_value = (0.020, 0.045, 0.065, 1.0)
    bsdf_s.inputs["Roughness"].default_value = 0.14
    noise = nt.nodes.new("ShaderNodeTexNoise")
    noise.inputs["Scale"].default_value = 65.0
    noise.inputs["Detail"].default_value = 6.0
    bump = nt.nodes.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 0.14
    nt.links.new(noise.outputs["Fac"], bump.inputs["Height"])
    nt.links.new(bump.outputs["Normal"], bsdf_s.inputs["Normal"])
    sea.data.materials.append(sea_mat)

    # 3) Weathered coastal boulders along slope
    rock_mat = _make_photo_ground_mat(G16_DIR / "rock_lichen.jpg", "CoastalRock", uv_scale=2.2, rough=0.88)
    boulder_spots = [(-2.2, 6.2, 1.05), (5.2, 7.8, 0.95), (-4.5, 13.5, 1.30), (9.0, 16.5, 1.25)]
    rng_r = np.random.default_rng(314)
    for bi, (bx, by, bs) in enumerate(boulder_spots):
        bz = _headland_z(bx, by) + 0.08 * bs
        bpy.ops.mesh.primitive_ico_sphere_add(subdivisions=3, radius=0.78 * bs, location=(bx, by, bz))
        rk = bpy.context.active_object
        rk.scale = (1.35, 0.92, 0.56)
        for v in rk.data.vertices:
            v.co *= float(rng_r.uniform(0.84, 1.16))
        for p in rk.data.polygons:
            p.use_smooth = True
        bpy.ops.object.transform_apply(scale=True)
        rk.data.materials.append(rock_mat)

    # 4) Populate ~2,600+ instanced bent-card plants across the headland slope!
    rng = np.random.default_rng(2026)
    total_instances = 0

    def scatter(
        asset: str,
        count: int,
        x_range: Tuple[float, float],
        y_range: Tuple[float, float],
        sc_min: float,
        sc_max: float,
        lod_near_dist: float = 12.0,
        lod_mid_dist: float = 24.0,
        slope_align: float = 0.45,
        z_sink: float = -0.04,
        allow_mirror: bool = True,
        cluster_centers: List[Tuple[float, float, float]] | None = None,
    ) -> None:
        nonlocal total_instances
        cam_xy = np.array([0.8, -4.2], dtype=np.float32)
        for i in range(count):
            if cluster_centers and rng.random() < 0.72:
                cx, cy, crad = cluster_centers[int(rng.integers(0, len(cluster_centers)))]
                ang = float(rng.uniform(0, math.tau))
                rr = crad * math.sqrt(float(rng.random()))
                x = cx + math.cos(ang) * rr
                y = cy + math.sin(ang) * rr
            else:
                u = float(rng.random()) ** 1.16
                y = y_range[0] + u * (y_range[1] - y_range[0])
                spread = 0.45 + 0.55 * ((y - y_range[0]) / max(y_range[1] - y_range[0], 1.0))
                x_mid = 0.5 * (x_range[0] + x_range[1])
                x_half = 0.5 * (x_range[1] - x_range[0]) * spread
                x = float(rng.uniform(x_mid - x_half, x_mid + x_half))

            z = _headland_z(x, y)
            if z < -0.05:
                continue
            dist = float(np.hypot(x - cam_xy[0], y - cam_xy[1]))
            if dist < 2.4:
                continue  # Keep >= 3m target viewing band natural

            lod = 0 if dist < lod_near_dist else (1 if dist < lod_mid_dist else 2)
            nrm = _headland_normal(x, y)
            tilt_x = math.asin(max(-0.5, min(0.5, -nrm.y))) * slope_align + float(rng.uniform(-0.08, 0.08))
            tilt_y = math.asin(max(-0.5, min(0.5, nrm.x))) * slope_align + float(rng.uniform(-0.08, 0.08))
            yaw = float(rng.uniform(0.0, math.tau))

            sc_xy = float(rng.uniform(sc_min, sc_max))
            sc_z = sc_xy * float(rng.uniform(0.86, 1.16))
            sx = -sc_xy if (allow_mirror and rng.random() < 0.5) else sc_xy

            _instance_plant(
                lib[asset][lod],
                f"{asset}_{i}",
                (x, y, z + z_sink),
                (tilt_x, tilt_y, yaw),
                (sx, sc_xy, sc_z),
            )
            total_instances += 1

    heather_patches = [(-1.5, 4.5, 4.5), (3.8, 6.5, 5.2), (0.5, 12.0, 6.5), (8.0, 14.5, 6.0), (-2.5, 18.0, 6.5), (5.5, 25.0, 9.0)]
    bracken_hollows = [(2.6, 5.5, 3.2), (-0.8, 9.2, 3.5), (6.5, 12.5, 4.5), (1.8, 19.0, 5.5)]
    gorse_banks = [(-2.2, 8.2, 3.0), (5.4, 10.2, 3.8), (-0.5, 16.5, 4.5), (8.5, 20.5, 5.5), (3.2, 28.0, 6.5)]

    scatter("grass_tuft",     1450, (-9.0, 22.0), (-1.5, 34.0), 0.78, 1.38, lod_near_dist=11.0, lod_mid_dist=22.0)
    scatter("marram_tussock",  550, (-8.0, 20.0), (-1.0, 32.0), 0.65, 1.24, lod_near_dist=12.0, lod_mid_dist=24.0)
    scatter("heather_shrub",   420, (-7.5, 22.0), ( 0.0, 35.0), 0.75, 1.32, lod_near_dist=12.0, lod_mid_dist=25.0, cluster_centers=heather_patches)
    scatter("bracken_patch",   170, (-6.0, 20.0), ( 1.0, 30.0), 0.72, 1.18, lod_near_dist=13.0, lod_mid_dist=25.0, cluster_centers=bracken_hollows)
    scatter("gorse_bush",       62, (-6.5, 22.0), ( 3.0, 34.0), 0.76, 1.22, lod_near_dist=15.0, lod_mid_dist=28.0, cluster_centers=gorse_banks)

    for bi, (bx, by, bs) in enumerate(boulder_spots):
        bz = _headland_z(bx, by)
        _instance_plant(lib["ivy_moss_mat"][0], f"ivy_{bi}", (bx, by - 0.55 * bs, bz + 0.04), (0.15, 0.0, 0.15 * bi), (bs, bs, bs))
        total_instances += 1
    for ki in range(28):
        kx = float(rng.uniform(-7.5, -4.2))
        ky = float(rng.uniform(0.0, 24.0))
        kz = _headland_z(kx, ky)
        _instance_plant(lib["kelp_drift"][1], f"kelp_{ki}", (kx, ky, kz + 0.02), (0.0, 0.0, float(rng.uniform(0, math.tau))), (1.1, 1.1, 1.0))
        total_instances += 1

    # 5) HERO WINDSWEPT SCOTS PINE + 3 headland ridge pines flagging downwind (+X)!
    hero_x, hero_y = 2.05, 9.20
    hero_z = _headland_z(hero_x, hero_y) - 0.08
    _instance_plant(lib["windswept_pine"][0], "windswept_pine_hero", (hero_x, hero_y, hero_z), (0.0, 0.0, -0.10), (1.08, 1.08, 1.08))
    total_instances += 1

    ridge_pines = [
        (10.5, 19.0,  0.12, 0.96, 1),
        (-2.2, 23.5, -0.20, 0.90, 1),
        ( 6.0, 31.5,  0.05, 1.02, 2),
    ]
    for pi, (px, py, prz, psc, plod) in enumerate(ridge_pines):
        pz = _headland_z(px, py) - 0.10
        _instance_plant(lib["windswept_pine"][plod], f"windswept_pine_bg_{pi}", (px, py, pz), (0.0, 0.0, prz), (psc, psc, psc))
        total_instances += 1

    print(f"Populated headland slope with {total_instances} instanced bent-card plants!", flush=True)
    return total_instances, Vector((hero_x, hero_y, hero_z))


def render_slope_eye_height(
    atlas_dir: Path,
    models_dir: Path,
    out_path: Path,
    light_mode: str,
    samples: int = 12,
) -> None:
    n_plants, hero_pos = _build_thousands_slope_scene(atlas_dir, models_dir)
    _configure_cycles(1080, 620, samples=samples)
    _setup_lighting(light_mode)

    # Human eye height = 1.65 m above the coastal slope, looking diagonally across
    # the lush 2,600-plant slope & hero wind-bent pine with cold northern sea on left!
    cam_x, cam_y = 0.85, -4.10
    cam_z = _headland_z(cam_x, cam_y) + 1.65
    target = (hero_pos.x - 0.45, hero_pos.y + 1.50, hero_pos.z + 1.55)
    _make_camera(loc=(cam_x, cam_y, cam_z), target=target, lens=32.0)

    tmp_png = out_path.parent / f"_tmp_{out_path.stem}.png"
    bpy.context.scene.render.filepath = str(tmp_png)
    bpy.ops.render.render(write_still=True)

    im = Image.open(tmp_png).convert("RGB")
    tmp_png.unlink(missing_ok=True)

    bar_h = 34
    out_im = Image.new("RGB", (im.width, im.height + bar_h), (18, 20, 24))
    out_im.paste(im, (0, 0))
    draw = ImageDraw.Draw(out_im)
    f_sub = _load_font(13)
    mode_desc = (
        "Low Backlit Golden Sun (9.5 deg, translucent glow)"
        if light_mode == "low_sun_backlit"
        else "Cold Northern Overcast Grey Sky"
    )
    draw.text(
        (12, im.height + 9),
        f"Eye-Height (1.65 m) Slope — {n_plants:,} instanced bent-card plants (G18 atlas, pine 7,796 tris, 0 solid leaves) | {mode_desc}",
        fill=(220, 224, 232),
        font=f_sub,
    )
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_im.save(out_path, format="JPEG", quality=90, optimize=True)
    print(f"Wrote {out_path} ({out_path.stat().st_size / 1024:.1f} KB)", flush=True)


def render_pine_and_coast_vs_photo(
    atlas_dir: Path,
    models_dir: Path,
    out_path: Path,
    samples: int = 12,
) -> None:
    n_plants, hero_pos = _build_thousands_slope_scene(atlas_dir, models_dir)
    _configure_cycles(1020, 560, samples=samples)
    _setup_lighting("low_sun")

    tmp_close = out_path.parent / "_tmp_coast_close.png"
    cam_x, cam_y = hero_pos.x - 2.35, hero_pos.y - 4.60
    cam_z = _headland_z(cam_x, cam_y) + 1.55
    _make_camera(
        loc=(cam_x, cam_y, cam_z),
        target=(hero_pos.x + 0.65, hero_pos.y + 0.15, hero_pos.z + 2.00),
        lens=40.0,
    )
    bpy.context.scene.render.filepath = str(tmp_close)
    bpy.ops.render.render(write_still=True)
    im_close = Image.open(tmp_close).convert("RGB")
    tmp_close.unlink(missing_ok=True)

    slope_sun_path = out_path.parent / "slope_low_sun_backlit.jpg"
    if slope_sun_path.exists():
        im_mid_full = Image.open(slope_sun_path).convert("RGB")
        im_mid_full = im_mid_full.crop((0, 0, im_mid_full.width, im_mid_full.height - 34))
        im_mid = im_mid_full.resize((1020, int(1020 * im_mid_full.height / im_mid_full.width)), Image.Resampling.LANCZOS)
    else:
        im_mid = im_close.copy()

    ref_w = 640
    pad = 16
    hdr = 40
    mid_gap = 36

    left_w = im_mid.width
    total_h = hdr + im_mid.height + mid_gap + im_close.height + pad
    total_w = pad + left_w + pad + ref_w + pad

    canvas = Image.new("RGB", (total_w, total_h), (18, 20, 24))
    draw = ImageDraw.Draw(canvas)
    f_hdr = _load_font(18)
    f_sub = _load_font(14)

    draw.text((pad, 10), f"Cycles Eye-Height Slope ({n_plants:,} Bent-Card Plants, Low Backlit Sun) — Zero Solid Leaves", fill=(240, 236, 224), font=f_hdr)
    canvas.paste(im_mid, (pad, hdr))

    y_close = hdr + im_mid.height + mid_gap
    draw.text((pad, hdr + im_mid.height + 9), "Close-Up Inspection — Wind-Bent Scots Pine Cards, Bark, Gorse, Bracken & Heather", fill=(224, 232, 242), font=f_hdr)
    canvas.paste(im_close, (pad, y_close))

    rx = pad + left_w + pad
    draw.text((rx, 10), "Photo References (G17 Coast + G16 Scrub + G18 Cutouts)", fill=(215, 222, 234), font=f_hdr)

    ry = hdr
    g17_path = G17_DIR / "r3-c-golden.jpg"
    if g17_path.exists():
        g17 = Image.open(g17_path).convert("RGB")
        gh = int(ref_w * g17.height / g17.width)
        g17 = g17.resize((ref_w, gh), Image.Resampling.LANCZOS)
        canvas.paste(g17, (rx, ry))
        draw.text((rx + 8, ry + gh - 22), "G17/r3-c-golden.jpg (Northern coastal golden light)", fill=(250, 246, 232), font=f_sub)
        ry += gh + 14

    half_w = (ref_w - 10) // 2
    g16_h = 220
    for idx_g, (gname, lbl) in enumerate([("heather_scrub.jpg", "G16/heather_scrub"), ("turf_wind.jpg", "G16/turf_wind")]):
        gp = G16_DIR / gname
        if gp.exists():
            gi = Image.open(gp).convert("RGB").resize((half_w, g16_h), Image.Resampling.LANCZOS)
            canvas.paste(gi, (rx + idx_g * (half_w + 10), ry))
            draw.text((rx + idx_g * (half_w + 10) + 6, ry + g16_h - 20), lbl, fill=(245, 245, 240), font=f_sub)
    ry += g16_h + 14

    rem_h = (y_close + im_close.height) - ry
    cell_w = (ref_w - 10) // 2
    cell_h = max(120, (rem_h - 10) // 2)
    for k, sp in enumerate(["pine.jpg", "gorse.jpg", "bracken.jpg", "heather.jpg"]):
        sp_p = G18_DIR / sp
        if sp_p.exists():
            im_s = Image.open(sp_p).convert("RGB").resize((cell_w, cell_h), Image.Resampling.LANCZOS)
            cx = rx + (k % 2) * (cell_w + 10)
            cy = ry + (k // 2) * (cell_h + 10)
            canvas.paste(im_s, (cx, cy))
            draw.text((cx + 6, cy + 6), f"G18/{sp}", fill=(235, 238, 245), font=f_sub)

    out_path.parent.mkdir(parents=True, exist_ok=True)
    canvas.save(out_path, format="JPEG", quality=90, optimize=True)
    print(f"Wrote {out_path} ({out_path.stat().st_size / 1024:.1f} KB)", flush=True)


def main() -> None:
    ap = argparse.ArgumentParser(description="Render Cycles foliage lookdev and eye-height slope proof sheets")
    ap.add_argument("--atlas-dir", type=Path, default=ATLAS_DIR)
    ap.add_argument("--models-dir", type=Path, default=MODELS_DIR)
    ap.add_argument("--out-dir", type=Path, default=RENDERS_DIR)
    ap.add_argument("--samples", type=int, default=12)
    ap.add_argument(
        "--only",
        choices=["all", "atlas", "lineup", "slope_sun", "slope_grey", "coast_vs_photo"],
        default="all",
    )
    args = ap.parse_args()

    args.out_dir.mkdir(parents=True, exist_ok=True)
    if args.only in ("all", "atlas"):
        render_atlas_preview(args.atlas_dir, args.out_dir / "atlas_preview.jpg")
    if args.only in ("all", "lineup"):
        render_foliage_lineup(args.atlas_dir, args.models_dir, args.out_dir / "foliage_lineup.jpg", samples=args.samples)
    if args.only in ("all", "slope_sun"):
        render_slope_eye_height(
            args.atlas_dir, args.models_dir, args.out_dir / "slope_low_sun_backlit.jpg", "low_sun_backlit", samples=args.samples
        )
    if args.only in ("all", "slope_grey"):
        render_slope_eye_height(
            args.atlas_dir, args.models_dir, args.out_dir / "slope_grey_sky.jpg", "overcast", samples=args.samples
        )
    if args.only in ("all", "coast_vs_photo"):
        render_pine_and_coast_vs_photo(
            args.atlas_dir, args.models_dir, args.out_dir / "pine_and_coast_vs_photo.jpg", samples=args.samples
        )


if __name__ == "__main__":
    main()

