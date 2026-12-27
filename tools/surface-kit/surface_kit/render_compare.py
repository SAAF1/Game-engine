"""Blender (bpy==5.3.1) low-sun before/after comparison: sphere + flat slab for canvas, rope, deck, tarred."""

from __future__ import annotations

import argparse
import json
import math
from pathlib import Path
import tempfile

import bpy
import numpy as np
from PIL import Image, ImageDraw, ImageFont


PAIRS = [
    ("canvas", "sail_weave", "Sailcloth: canvas (old) vs sail_weave (new)", 0.35),
    ("rope", "rope_tarred", "Rigging: rope (old) vs rope_tarred (new)", 0.35),
    ("deck", "deck", "Decking: deck (old) vs deck (new)", 1.25),
    ("tarred", "hull_black", "Hull planking: tarred (old) vs hull_black (new)", 1.25),
]


def _load_font(size: int = 18) -> ImageFont.FreeTypeFont | ImageFont.ImageFont:
    for candidate in (
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSansMono-Bold.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
    ):
        if Path(candidate).exists():
            return ImageFont.truetype(candidate, size=size)
    return ImageFont.load_default()


def _srgb_to_linear(c: np.ndarray) -> np.ndarray:
    return np.where(c <= 0.04045, c / 12.92, np.power((c + 0.055) / 1.055, 2.4)).astype(np.float32)


def _linear_to_srgb(c: np.ndarray) -> np.ndarray:
    c = np.clip(c, 0.0, 1.0)
    return np.where(c <= 0.0031308, c * 12.92, 1.055 * np.power(np.maximum(c, 1e-12), 1.0 / 2.4) - 0.055).astype(
        np.float32
    )


def _prepare_graded_maps(lib_dir: Path, name: str, tmp_dir: Path) -> tuple[dict, Path, Path, Path]:
    """Apply exact cook-surfaces.mjs grading (color tint/saturation, roughness remap, metal) to temp PNGs for Cycles."""
    surf = json.loads((lib_dir / f"{name}.surface.json").read_text(encoding="utf-8"))
    scan = surf["scan"]
    scans_dir = lib_dir / "scans"

    diff = np.asarray(Image.open(scans_dir / f"{scan}_diff.webp").convert("RGB"), dtype=np.float32) / 255.0
    nor = np.asarray(Image.open(scans_dir / f"{scan}_nor.webp").convert("RGB"), dtype=np.uint8)
    arm = np.asarray(Image.open(scans_dir / f"{scan}_arm.webp").convert("RGB"), dtype=np.float32) / 255.0

    # Grade color in linear light exactly as tools/cooker/src/surfaces.mjs does
    col_cfg = surf.get("color", {})
    tint = col_cfg.get("tint", [1.0, 1.0, 1.0])
    sat = float(col_cfg.get("saturation", 1.0))
    lin = _srgb_to_linear(diff)
    gray = (0.2126 * lin[..., 0] + 0.7152 * lin[..., 1] + 0.0722 * lin[..., 2])[..., None]
    graded = np.clip((gray + (lin - gray) * sat) * np.asarray(tint, dtype=np.float32)[None, None, :], 0.0, 1.0)
    diff_out = np.clip(np.rint(_linear_to_srgb(graded) * 255.0), 0, 255).astype(np.uint8)

    # Remap ARM roughness & metal exactly as tools/cooker/src/surfaces.mjs does
    r_lo, r_hi = surf.get("roughness", [0.0, 1.0])
    arm[..., 1] = np.clip(r_lo + (r_hi - r_lo) * arm[..., 1], 0.0, 1.0)
    if "metal" in surf:
        arm[..., 2] = float(surf["metal"])
    arm_out = np.clip(np.rint(arm * 255.0), 0, 255).astype(np.uint8)

    tag = f"{lib_dir.parent.name}_{name}"
    p_diff = tmp_dir / f"{tag}_diff.png"
    p_nor = tmp_dir / f"{tag}_nor.png"
    p_arm = tmp_dir / f"{tag}_arm.png"
    Image.fromarray(diff_out).save(p_diff)
    Image.fromarray(nor).save(p_nor)
    Image.fromarray(arm_out).save(p_arm)
    return surf, p_diff, p_nor, p_arm


def _build_material(mat_name: str, p_diff: Path, p_nor: Path, p_arm: Path, uv_scale: float) -> bpy.types.Material:
    mat = bpy.data.materials.new(name=mat_name)
    mat.use_nodes = True
    nt = mat.node_tree
    nt.nodes.clear()

    out = nt.nodes.new("ShaderNodeOutputMaterial")
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])

    tex_coord = nt.nodes.new("ShaderNodeTexCoord")
    mapping = nt.nodes.new("ShaderNodeMapping")
    mapping.inputs["Scale"].default_value = (uv_scale, uv_scale, 1.0)
    nt.links.new(tex_coord.outputs["UV"], mapping.inputs["Vector"])

    # Color (sRGB) * AO (multiply)
    tex_diff = nt.nodes.new("ShaderNodeTexImage")
    tex_diff.image = bpy.data.images.load(str(p_diff), check_existing=False)
    tex_diff.image.colorspace_settings.name = "sRGB"
    nt.links.new(mapping.outputs["Vector"], tex_diff.inputs["Vector"])

    tex_arm = nt.nodes.new("ShaderNodeTexImage")
    tex_arm.image = bpy.data.images.load(str(p_arm), check_existing=False)
    tex_arm.image.colorspace_settings.name = "Non-Color"
    nt.links.new(mapping.outputs["Vector"], tex_arm.inputs["Vector"])

    sep_arm = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(tex_arm.outputs["Color"], sep_arm.inputs["Color"])

    mix_ao = nt.nodes.new("ShaderNodeMix")
    mix_ao.data_type = "RGBA"
    mix_ao.blend_type = "MULTIPLY"
    mix_ao.inputs["Factor"].default_value = 0.85
    nt.links.new(tex_diff.outputs["Color"], mix_ao.inputs["A"])
    nt.links.new(sep_arm.outputs["Red"], mix_ao.inputs["B"])

    nt.links.new(mix_ao.outputs["Result"], bsdf.inputs["Base Color"])
    nt.links.new(sep_arm.outputs["Green"], bsdf.inputs["Roughness"])
    nt.links.new(sep_arm.outputs["Blue"], bsdf.inputs["Metallic"])

    # OpenGL tangent-space normal map (matches Blender default!)
    tex_nor = nt.nodes.new("ShaderNodeTexImage")
    tex_nor.image = bpy.data.images.load(str(p_nor), check_existing=False)
    tex_nor.image.colorspace_settings.name = "Non-Color"
    nt.links.new(mapping.outputs["Vector"], tex_nor.inputs["Vector"])

    nor_map = nt.nodes.new("ShaderNodeNormalMap")
    nor_map.space = "TANGENT"
    nor_map.inputs["Strength"].default_value = 1.0
    nt.links.new(tex_nor.outputs["Color"], nor_map.inputs["Color"])
    nt.links.new(nor_map.outputs["Normal"], bsdf.inputs["Normal"])
    return mat


def _render_pair_cell(
    lib_dir: Path,
    name: str,
    span_m: float,
    tmp_dir: Path,
    res_w: int = 560,
    res_h: int = 340,
    samples: int = 36,
) -> Image.Image:
    """Render one sphere + flat slab in low raking golden sun using Blender Cycles CPU."""
    surf, p_diff, p_nor, p_arm = _prepare_graded_maps(lib_dir, name, tmp_dir)
    # Physical UV repeat: `span_m` metres across the flat slab divided by surface's `size` (metres/tile)
    uv_scale_flat = span_m / max(float(surf["size"]), 0.05)
    # Keep sphere UV readable even for very fine weaves (cap excessive aliasing at distance)
    uv_scale_sphere = min(uv_scale_flat * 1.1, 4.5)

    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = samples
    scene.cycles.use_denoising = True
    scene.cycles.seed = 0
    scene.cycles.use_animated_seed = False
    scene.render.resolution_x = res_w
    scene.render.resolution_y = res_h
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = "PNG"
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.look = "None"
    scene.view_settings.exposure = 0.0

    # Cool overcast-sky ambient fill world so raking sun shadows aren't pitch black
    world = bpy.data.worlds.new("World")
    scene.world = world
    world.use_nodes = True
    w_nt = world.node_tree
    bg = w_nt.nodes.get("Background")
    if bg:
        bg.inputs["Color"].default_value = (0.16, 0.21, 0.28, 1.0)
        bg.inputs["Strength"].default_value = 0.55

    # Low grazing sun (~17 deg elevation, warm golden afternoon azimuth from front-left-side)
    sun_data = bpy.data.lights.new("LowSun", type="SUN")
    sun_data.energy = 4.8
    sun_data.color = (1.0, 0.87, 0.68)
    sun_data.angle = math.radians(1.5)
    sun_obj = bpy.data.objects.new("LowSun", sun_data)
    scene.collection.objects.link(sun_obj)
    # Elevation 17 deg -> tilt 73 deg from +Z; azimuth raking from left-front
    sun_obj.rotation_euler = (math.radians(73.0), math.radians(10.0), math.radians(-58.0))

    # Neutral dark slate studio floor backdrop
    bpy.ops.mesh.primitive_plane_add(size=14.0, location=(0.0, 0.0, 0.0))
    floor = bpy.context.active_object
    f_mat = bpy.data.materials.new("StudioFloor")
    f_mat.use_nodes = True
    f_bsdf = f_mat.node_tree.nodes.get("Principled BSDF")
    if f_bsdf:
        f_bsdf.inputs["Base Color"].default_value = (0.045, 0.05, 0.058, 1.0)
        f_bsdf.inputs["Roughness"].default_value = 0.88
    floor.data.materials.append(f_mat)

    # 1. UV Sphere on left
    mat_sphere = _build_material(f"{name}_sphere", p_diff, p_nor, p_arm, uv_scale=uv_scale_sphere)
    bpy.ops.mesh.primitive_uv_sphere_add(segments=64, ring_count=32, radius=0.58, location=(-0.74, 0.0, 0.58))
    sphere = bpy.context.active_object
    bpy.ops.object.shade_smooth()
    sphere.data.materials.append(mat_sphere)

    # 2. Flat piece (beveled square slab tilted gently toward camera so low sun rakes across its bumps!)
    mat_flat = _build_material(f"{name}_flat", p_diff, p_nor, p_arm, uv_scale=min(uv_scale_flat, 4.5))
    bpy.ops.mesh.primitive_plane_add(size=1.18, location=(0.64, 0.02, 0.44))
    flat = bpy.context.active_object
    flat.rotation_euler = (math.radians(26.0), 0.0, math.radians(-8.0))
    flat.data.materials.append(mat_flat)

    # Camera framed cleanly on both sphere and flat piece
    cam_data = bpy.data.cameras.new("Cam")
    cam_data.lens = 52.0
    cam_obj = bpy.data.objects.new("Cam", cam_data)
    scene.collection.objects.link(cam_obj)
    cam_obj.location = (-0.04, -3.15, 1.65)
    # Point camera at center of sphere + flat slab
    direction = (0.0 - cam_obj.location.x, 0.0 - cam_obj.location.y, 0.48 - cam_obj.location.z)
    rot_quat = bpy.data.objects["Cam"].location.copy()  # placeholder
    from mathutils import Vector

    aim = Vector(direction).to_track_quat("-Z", "Y")
    cam_obj.rotation_euler = aim.to_euler()
    scene.camera = cam_obj

    out_png = tmp_dir / f"render_{lib_dir.parent.name}_{name}.png"
    scene.render.filepath = str(out_png)
    bpy.ops.render.render(write_still=True)
    return Image.open(out_png).convert("RGB")


def render_comparison(
    old_dir: Path,
    new_dir: Path,
    out_path: Path,
    res_w: int = 560,
    res_h: int = 340,
    samples: int = 36,
) -> None:
    """Render 4x2 before/after comparison sheet in Blender Cycles CPU."""
    pad = 14
    header_h = 30
    top_banner = 48
    sheet_w = pad + 2 * (res_w + pad)
    sheet_h = top_banner + pad + len(PAIRS) * (res_h + header_h + pad)

    canvas = Image.new("RGB", (sheet_w, sheet_h), (20, 22, 26))
    draw = ImageDraw.Draw(canvas)
    font_title = _load_font(22)
    font_label = _load_font(15)

    draw.text(
        (pad, 12),
        "Blender 5.3.1 Low-Sun Comparison (17 deg sun, sphere + flat piece): BEFORE vs AFTER",
        fill=(240, 242, 246),
        font=font_title,
    )

    with tempfile.TemporaryDirectory(prefix="surface-kit-bpy-") as tmp:
        tmp_dir = Path(tmp)
        for row_idx, (old_name, new_name, title, span_m) in enumerate(PAIRS):
            y = top_banner + pad + row_idx * (res_h + header_h + pad)
            old_img = _render_pair_cell(old_dir, old_name, span_m, tmp_dir, res_w=res_w, res_h=res_h, samples=samples)
            new_img = _render_pair_cell(new_dir, new_name, span_m, tmp_dir, res_w=res_w, res_h=res_h, samples=samples)

            for col_idx, (label, img) in enumerate(
                [
                    (f"BEFORE — assets/surfaces/{old_name}", old_img),
                    (f"AFTER — surface-kit/{new_name}  ({title.split(':')[0]})", new_img),
                ]
            ):
                x = pad + col_idx * (res_w + pad)
                bar_col = (52, 38, 38) if col_idx == 0 else (34, 52, 42)
                draw.rectangle([x, y, x + res_w, y + header_h], fill=bar_col)
                draw.text((x + 10, y + 6), label, fill=(238, 242, 245), font=font_label)
                canvas.paste(img, (x, y + header_h))

    out_path.parent.mkdir(parents=True, exist_ok=True)
    canvas.save(out_path, format="WEBP", quality=86, method=4)
    print(f"Wrote Blender before/after comparison: {out_path} ({out_path.stat().st_size / 1024:.1f} KB)")


def main(argv: list[str] | None = None) -> int:
    repo_root = Path(__file__).resolve().parents[3]
    parser = argparse.ArgumentParser(description="Render low-sun Blender Cycles before/after surface comparison.")
    parser.add_argument("--old-surfaces", type=Path, default=repo_root / "assets/surfaces")
    parser.add_argument("--new-surfaces", type=Path, default=repo_root / "tools/surface-kit/surfaces")
    parser.add_argument("--out", type=Path, default=repo_root / "tools/surface-kit/proofs/blender_before_after.webp")
    parser.add_argument("--samples", type=int, default=36)
    args = parser.parse_args(argv)
    render_comparison(args.old_surfaces, args.new_surfaces, args.out, samples=args.samples)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
