"""Blender Cycles CPU (bpy==5.3.1) real-object visual proofs beside source photos.

Produces three side-by-side proof images demonstrating our generated surfaces on real 3D geometry
in low golden sun:
  1. real_sail_in_sun.webp    — G15 photos | old canvas | billowing sail with sail_weave + masked overlays
  2. real_stone_wall.webp     — G16 photos | coastal dry-stone wall + tide outcrop (rock_lichen, rock_tide, turf_wind)
  3. real_shingle_beach.webp  — G16 photos | northern shingle beach (shingle_dry, shingle_wet, weed_line, foam_lace)
"""

from __future__ import annotations

import argparse
import json
import math
from pathlib import Path
import tempfile

import bpy
from mathutils import Vector
import numpy as np
from PIL import Image, ImageDraw, ImageFont

from .render_compare import _load_font, _prepare_graded_maps


# ---------------------------------------------------------------------------
# Helpers: Reoriented Normal Mapping (RNM) & Cycles scene setup
# ---------------------------------------------------------------------------


def _rnm_blend(base_u8: np.ndarray, detail_u8: np.ndarray, alpha: np.ndarray) -> np.ndarray:
    """Reoriented Normal Mapping (Barré-Brisebois & Hill) weighted by `alpha` (H, W, 1)."""
    t = (base_u8.astype(np.float32) / 255.0) * 2.0 - 1.0
    u = (detail_u8.astype(np.float32) / 255.0) * 2.0 - 1.0
    # Weight detail normal toward neutral (0, 0, 1) by alpha before RNM
    u_w = np.stack(
        [
            u[..., 0] * alpha[..., 0],
            u[..., 1] * alpha[..., 0],
            1.0 + (u[..., 2] - 1.0) * alpha[..., 0],
        ],
        axis=-1,
    )
    u_w /= np.maximum(np.linalg.norm(u_w, axis=-1, keepdims=True), 1e-6)

    t_p = np.stack([t[..., 0], t[..., 1], t[..., 2] + 1.0], axis=-1)
    u_p = np.stack([-u_w[..., 0], -u_w[..., 1], u_w[..., 2]], axis=-1)
    dot = np.sum(t_p * u_p, axis=-1, keepdims=True)
    r = t_p * (dot / np.maximum(t_p[..., 2:3], 1e-4)) - u_p
    r[..., 2] = np.maximum(r[..., 2], 0.05)
    r /= np.maximum(np.linalg.norm(r, axis=-1, keepdims=True), 1e-6)
    return np.clip(np.rint((r * 0.5 + 0.5) * 255.0), 0.0, 255.0).astype(np.uint8)


def _setup_cycles(res_w: int, res_h: int, samples: int = 40) -> bpy.types.Scene:
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = samples
    scene.cycles.use_denoising = True
    scene.cycles.seed = 0
    scene.cycles.use_animated_seed = False
    scene.cycles.max_bounces = 6
    scene.cycles.diffuse_bounces = 3
    scene.cycles.glossy_bounces = 3
    scene.cycles.transmission_bounces = 4
    scene.render.resolution_x = res_w
    scene.render.resolution_y = res_h
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = "PNG"
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.look = "None"
    scene.view_settings.exposure = 0.0
    return scene


def _setup_maritime_sky_and_sun(
    scene: bpy.types.Scene,
    sun_elev_deg: float = 16.0,
    sun_azim_deg: float = -55.0,
    sun_energy: float = 5.4,
    sky_color: tuple[float, float, float] = (0.14, 0.22, 0.34),
    sky_strength: float = 0.72,
) -> None:
    world = bpy.data.worlds.new("MaritimeWorld")
    scene.world = world
    world.use_nodes = True
    nt = world.node_tree
    nt.nodes.clear()
    out = nt.nodes.new("ShaderNodeOutputWorld")
    bg = nt.nodes.new("ShaderNodeBackground")
    tex_coord = nt.nodes.new("ShaderNodeTexCoord")
    sep = nt.nodes.new("ShaderNodeSeparateXYZ")
    ramp = nt.nodes.new("ShaderNodeValToRGB")
    ramp.color_ramp.elements[0].position = 0.0
    ramp.color_ramp.elements[0].color = (0.36, 0.32, 0.28, 1.0)  # warm horizon haze
    ramp.color_ramp.elements[1].position = 0.38
    ramp.color_ramp.elements[1].color = (*sky_color, 1.0)  # deep maritime zenith
    nt.links.new(tex_coord.outputs["Generated"], sep.inputs["Vector"])
    nt.links.new(sep.outputs["Z"], ramp.inputs["Fac"])
    nt.links.new(ramp.outputs["Color"], bg.inputs["Color"])
    bg.inputs["Strength"].default_value = sky_strength
    nt.links.new(bg.outputs["Background"], out.inputs["Surface"])

    sun_data = bpy.data.lights.new("LowGoldenSun", type="SUN")
    sun_data.energy = sun_energy
    sun_data.color = (1.0, 0.84, 0.62)
    sun_data.angle = math.radians(1.6)
    sun_obj = bpy.data.objects.new("LowGoldenSun", sun_data)
    scene.collection.objects.link(sun_obj)
    sun_obj.rotation_euler = (math.radians(90.0 - sun_elev_deg), 0.0, math.radians(sun_azim_deg))


def _place_camera(scene: bpy.types.Scene, loc: tuple[float, float, float], target: tuple[float, float, float], lens: float = 46.0) -> None:
    cam_data = bpy.data.cameras.new("Cam")
    cam_data.lens = lens
    cam_obj = bpy.data.objects.new("Cam", cam_data)
    scene.collection.objects.link(cam_obj)
    cam_obj.location = loc
    aim = (Vector(target) - Vector(loc)).to_track_quat("-Z", "Y")
    cam_obj.rotation_euler = aim.to_euler()
    scene.camera = cam_obj


def _make_pbr_material(
    name: str,
    p_diff: Path,
    p_nor: Path,
    p_arm: Path,
    uv_scale: tuple[float, float] = (1.0, 1.0),
    ao_factor: float = 0.85,
    normal_strength: float = 1.0,
    translucent: float = 0.0,
) -> bpy.types.Material:
    mat = bpy.data.materials.new(name=name)
    mat.use_nodes = True
    nt = mat.node_tree
    nt.nodes.clear()

    out = nt.nodes.new("ShaderNodeOutputMaterial")
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")

    tex_coord = nt.nodes.new("ShaderNodeTexCoord")
    mapping = nt.nodes.new("ShaderNodeMapping")
    mapping.inputs["Scale"].default_value = (uv_scale[0], uv_scale[1], 1.0)
    nt.links.new(tex_coord.outputs["UV"], mapping.inputs["Vector"])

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
    mix_ao.inputs["Factor"].default_value = ao_factor
    nt.links.new(tex_diff.outputs["Color"], mix_ao.inputs["A"])
    nt.links.new(sep_arm.outputs["Red"], mix_ao.inputs["B"])

    tex_nor = nt.nodes.new("ShaderNodeTexImage")
    tex_nor.image = bpy.data.images.load(str(p_nor), check_existing=False)
    tex_nor.image.colorspace_settings.name = "Non-Color"
    nt.links.new(mapping.outputs["Vector"], tex_nor.inputs["Vector"])

    nor_map = nt.nodes.new("ShaderNodeNormalMap")
    nor_map.space = "TANGENT"
    nor_map.inputs["Strength"].default_value = normal_strength
    nt.links.new(tex_nor.outputs["Color"], nor_map.inputs["Color"])

    nt.links.new(mix_ao.outputs["Result"], bsdf.inputs["Base Color"])
    nt.links.new(sep_arm.outputs["Green"], bsdf.inputs["Roughness"])
    nt.links.new(sep_arm.outputs["Blue"], bsdf.inputs["Metallic"])
    nt.links.new(nor_map.outputs["Normal"], bsdf.inputs["Normal"])

    if translucent > 0.01:
        trans = nt.nodes.new("ShaderNodeBsdfTranslucent")
        nt.links.new(mix_ao.outputs["Result"], trans.inputs["Color"])
        nt.links.new(nor_map.outputs["Normal"], trans.inputs["Normal"])
        mix_sh = nt.nodes.new("ShaderNodeMixShader")
        mix_sh.inputs["Fac"].default_value = min(0.32, translucent * 0.55)
        nt.links.new(bsdf.outputs["BSDF"], mix_sh.inputs[1])
        nt.links.new(trans.outputs["BSDF"], mix_sh.inputs[2])
        nt.links.new(mix_sh.outputs["Shader"], out.inputs["Surface"])
    else:
        nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])

    return mat


def _make_photo_mosaic(photo_items: list[tuple[str, Path]], cell_w: int, cell_h: int) -> Image.Image:
    """Create a crisp 2x2 labeled reference mosaic of source photos."""
    pad = 8
    lbl_h = 24
    w = pad + 2 * (cell_w + pad)
    h = pad + 2 * (cell_h + lbl_h + pad)
    out = Image.new("RGB", (w, h), (24, 26, 30))
    draw = ImageDraw.Draw(out)
    font = _load_font(13)
    for idx, (label, path) in enumerate(photo_items[:4]):
        r, c = divmod(idx, 2)
        x = pad + c * (cell_w + pad)
        y = pad + r * (cell_h + lbl_h + pad)
        draw.rectangle([x, y, x + cell_w, y + lbl_h], fill=(42, 46, 52))
        draw.text((x + 6, y + 4), label, fill=(235, 240, 244), font=font)
        im = Image.open(path).convert("RGB").resize((cell_w, cell_h), Image.Resampling.LANCZOS)
        out.paste(im, (x, y + lbl_h))
    return out


# ---------------------------------------------------------------------------
# Proof 1: Billowing Sail in Low Sun (G15 Photos | Old Canvas | New Sail + Overlays)
# ---------------------------------------------------------------------------


def _composite_sail_with_overlays(new_dir: Path, tmp_dir: Path, size: int = 1536) -> tuple[Path, Path, Path]:
    """Composite tiled sail_weave + 4 vertical sail_seams + 1 horizontal sail_reef + 1 isolated sail_patch."""
    scans = new_dir / "scans"
    ovs = new_dir / "overlays"

    # Tile base sail_weave across the sail (12x12 repeats -> readable flax weave across a 3m sail!)
    n_rep = 12
    tile_px = size // n_rep
    base_diff = np.asarray(Image.open(scans / "sail_weave_diff.webp").convert("RGB").resize((tile_px, tile_px), Image.Resampling.LANCZOS))
    base_nor = np.asarray(Image.open(scans / "sail_weave_nor.webp").convert("RGB").resize((tile_px, tile_px), Image.Resampling.LANCZOS))
    base_arm = np.asarray(Image.open(scans / "sail_weave_arm.webp").convert("RGB").resize((tile_px, tile_px), Image.Resampling.LANCZOS))

    diff = np.tile(base_diff, (n_rep, n_rep, 1)).astype(np.float32)
    nor = np.tile(base_nor, (n_rep, n_rep, 1))
    arm = np.tile(base_arm, (n_rep, n_rep, 1)).astype(np.float32)

    def apply_layer(ov_diff: np.ndarray, ov_nor: np.ndarray, ov_arm: np.ndarray, ov_mask: np.ndarray, x0: int, y0: int) -> None:
        nonlocal diff, nor, arm
        oh, ow = ov_mask.shape
        x1 = min(size, x0 + ow)
        y1 = min(size, y0 + oh)
        sx0 = max(0, -x0)
        sy0 = max(0, -y0)
        dx0 = max(0, x0)
        dy0 = max(0, y0)
        w_eff = x1 - dx0
        h_eff = y1 - dy0
        if w_eff <= 0 or h_eff <= 0:
            return
        m = (ov_mask[sy0 : sy0 + h_eff, sx0 : sx0 + w_eff].astype(np.float32) / 255.0)[..., None]
        od = ov_diff[sy0 : sy0 + h_eff, sx0 : sx0 + w_eff].astype(np.float32)
        oa = ov_arm[sy0 : sy0 + h_eff, sx0 : sx0 + w_eff].astype(np.float32)
        on = ov_nor[sy0 : sy0 + h_eff, sx0 : sx0 + w_eff]

        diff[dy0:y1, dx0:x1] = diff[dy0:y1, dx0:x1] * (1.0 - m) + od * m
        arm[dy0:y1, dx0:x1] = arm[dy0:y1, dx0:x1] * (1.0 - m) + oa * m
        nor[dy0:y1, dx0:x1] = _rnm_blend(nor[dy0:y1, dx0:x1], on, m)

    # 1. Four vertical cloth-panel seams (`sail_seam`, strip_v: tiles along V, clamped along U)
    seam_w = size // 3
    seam_d = np.tile(np.asarray(Image.open(ovs / "sail_seam_diff.webp").convert("RGB").resize((seam_w, seam_w), Image.Resampling.LANCZOS)), (3, 1, 1))
    seam_n = np.tile(np.asarray(Image.open(ovs / "sail_seam_nor.webp").convert("RGB").resize((seam_w, seam_w), Image.Resampling.LANCZOS)), (3, 1, 1))
    seam_a = np.tile(np.asarray(Image.open(ovs / "sail_seam_arm.webp").convert("RGB").resize((seam_w, seam_w), Image.Resampling.LANCZOS)), (3, 1, 1))
    seam_m = np.tile(np.asarray(Image.open(ovs / "sail_seam_mask.webp").convert("L").resize((seam_w, seam_w), Image.Resampling.LANCZOS)), (3, 1))
    for u_frac in (0.20, 0.40, 0.60, 0.80):
        x0 = int(round(u_frac * size - seam_w * 0.5))
        apply_layer(seam_d, seam_n, seam_a, seam_m, x0, 0)

    # 2. One horizontal reef band with eyelets & knotted cords (`sail_reef`, strip_h: tiles along U, clamped along V)
    reef_h = size // 3
    reef_d = np.tile(np.asarray(Image.open(ovs / "sail_reef_diff.webp").convert("RGB").resize((reef_h, reef_h), Image.Resampling.LANCZOS)), (1, 3, 1))
    reef_n = np.tile(np.asarray(Image.open(ovs / "sail_reef_nor.webp").convert("RGB").resize((reef_h, reef_h), Image.Resampling.LANCZOS)), (1, 3, 1))
    reef_a = np.tile(np.asarray(Image.open(ovs / "sail_reef_arm.webp").convert("RGB").resize((reef_h, reef_h), Image.Resampling.LANCZOS)), (1, 3, 1))
    reef_m = np.tile(np.asarray(Image.open(ovs / "sail_reef_mask.webp").convert("L").resize((reef_h, reef_h), Image.Resampling.LANCZOS)), (1, 3))
    apply_layer(reef_d, reef_n, reef_a, reef_m, 0, int(round(size * 0.16)))

    # 3. ONE isolated sewn canvas repair patch (`sail_patch`, decal: NEVER repeats!)
    patch_sz = int(round(size * 0.46))
    patch_d = np.asarray(Image.open(ovs / "sail_patch_diff.webp").convert("RGB").resize((patch_sz, patch_sz), Image.Resampling.LANCZOS))
    patch_n = np.asarray(Image.open(ovs / "sail_patch_nor.webp").convert("RGB").resize((patch_sz, patch_sz), Image.Resampling.LANCZOS))
    patch_a = np.asarray(Image.open(ovs / "sail_patch_arm.webp").convert("RGB").resize((patch_sz, patch_sz), Image.Resampling.LANCZOS))
    patch_m = np.asarray(Image.open(ovs / "sail_patch_mask.webp").convert("L").resize((patch_sz, patch_sz), Image.Resampling.LANCZOS))
    apply_layer(patch_d, patch_n, patch_a, patch_m, int(round(size * 0.48)), int(round(size * 0.44)))

    p_diff = tmp_dir / "sail_comp_diff.png"
    p_nor = tmp_dir / "sail_comp_nor.png"
    p_arm = tmp_dir / "sail_comp_arm.png"
    Image.fromarray(np.clip(np.rint(diff), 0, 255).astype(np.uint8)).save(p_diff)
    Image.fromarray(nor).save(p_nor)
    Image.fromarray(np.clip(np.rint(arm), 0, 255).astype(np.uint8)).save(p_arm)
    return p_diff, p_nor, p_arm


def _build_billowing_sail_scene(
    sail_mat: bpy.types.Material,
    spar_mat: bpy.types.Material,
    rope_mat: bpy.types.Material,
) -> None:
    """Create a real wind-filled square sail bent to a wooden yardarm with tarred bolt-rope & sheets."""
    nu, nv = 64, 52
    width, height = 3.1, 2.55
    verts: list[tuple[float, float, float]] = []
    uvs: list[tuple[float, float]] = []
    faces: list[tuple[int, int, int, int]] = []

    for j in range(nv + 1):
        v = j / nv  # 0 at foot, 1 at head (yardarm)
        for i in range(nu + 1):
            u = i / nu
            # Subtle trapezoid taper (slightly wider at foot than yardarm) + arched roach at foot
            taper = 1.0 + 0.08 * (1.0 - v)
            x = (u - 0.5) * width * taper
            roach = 0.14 * math.sin(math.pi * u) * (1.0 - v) ** 2
            z = v * height + roach
            # Wind belly pushing forward (-Y) with natural vertical cloth panel flutes
            belly = -0.56 * math.sin(math.pi * u) ** 0.85 * math.sin(math.pi * (0.06 + 0.94 * v)) ** 0.90
            panel_flute = -0.018 * abs(math.sin(5.0 * math.pi * u)) * math.sin(math.pi * v)
            wind_ripple = 0.014 * math.sin(7.0 * math.pi * v + 2.0 * math.pi * u) * math.sin(math.pi * u) * math.sin(math.pi * v)
            y = belly + panel_flute + wind_ripple
            verts.append((x, y, z))
            uvs.append((u, v))

    for j in range(nv):
        for i in range(nu):
            a = j * (nu + 1) + i
            b = a + 1
            c = a + (nu + 1) + 1
            d = a + (nu + 1)
            faces.append((a, b, c, d))

    mesh = bpy.data.meshes.new("BillowingSail")
    mesh.from_pydata(verts, [], faces)
    uv_layer = mesh.uv_layers.new(name="UVMap")
    for poly in mesh.polygons:
        for loop_idx in poly.loop_indices:
            v_idx = mesh.loops[loop_idx].vertex_index
            uv_layer.data[loop_idx].uv = uvs[v_idx]
    mesh.update()

    sail_obj = bpy.data.objects.new("BillowingSail", mesh)
    bpy.context.scene.collection.objects.link(sail_obj)
    bpy.context.view_layer.objects.active = sail_obj
    sail_obj.select_set(True)
    bpy.ops.object.shade_smooth()
    sail_obj.data.materials.append(sail_mat)

    # Top wooden yardarm spar
    bpy.ops.mesh.primitive_cylinder_add(vertices=28, radius=0.075, depth=width + 0.65, location=(0.0, 0.05, height + 0.05))
    yard = bpy.context.active_object
    yard.rotation_euler = (0.0, math.radians(90.0), 0.0)
    bpy.ops.object.shade_smooth()
    yard.data.materials.append(spar_mat)

    # Tarred standing rigging mast behind sail + diagonal sheets at lower clews
    bpy.ops.mesh.primitive_cylinder_add(vertices=28, radius=0.11, depth=4.6, location=(0.0, 0.24, 1.5))
    mast = bpy.context.active_object
    bpy.ops.object.shade_smooth()
    mast.data.materials.append(spar_mat)

    for side in (-1.0, 1.0):
        bpy.ops.mesh.primitive_cylinder_add(
            vertices=16,
            radius=0.024,
            depth=1.4,
            location=(side * (width * 0.54 + 0.16), 0.16, -0.45),
        )
        sheet = bpy.context.active_object
        sheet.rotation_euler = (math.radians(-18.0), math.radians(side * 22.0), 0.0)
        bpy.ops.object.shade_smooth()
        sheet.data.materials.append(rope_mat)


def render_sail_proof(
    photos_dir: Path,
    old_dir: Path,
    new_dir: Path,
    out_path: Path,
    samples: int = 36,
) -> None:
    res_w, res_h = 540, 500
    with tempfile.TemporaryDirectory(prefix="sk-sail-") as tmp:
        tmp_dir = Path(tmp)
        _, p_spar_d, p_spar_n, p_spar_a = _prepare_graded_maps(new_dir, "hull_black", tmp_dir)
        _, p_rope_d, p_rope_n, p_rope_a = _prepare_graded_maps(new_dir, "rope_tarred", tmp_dir)

        # Render 1: BEFORE — old assets/surfaces/canvas
        _, p_old_d, p_old_n, p_old_a = _prepare_graded_maps(old_dir, "canvas", tmp_dir)
        scene = _setup_cycles(res_w, res_h, samples=samples)
        _setup_maritime_sky_and_sun(scene, sun_elev_deg=16.0, sun_azim_deg=-62.0, sun_energy=5.6)
        sail_old = _make_pbr_material("OldCanvas", p_old_d, p_old_n, p_old_a, uv_scale=(3.5, 3.0), translucent=0.35)
        spar_m = _make_pbr_material("SparOld", p_spar_d, p_spar_n, p_spar_a, uv_scale=(2.0, 1.0))
        rope_m = _make_pbr_material("RopeOld", p_rope_d, p_rope_n, p_rope_a, uv_scale=(2.0, 6.0))
        _build_billowing_sail_scene(sail_old, spar_m, rope_m)
        _place_camera(scene, loc=(0.52, -4.35, 1.38), target=(0.0, -0.18, 1.30), lens=50.0)
        p_out_old = tmp_dir / "sail_old.png"
        scene.render.filepath = str(p_out_old)
        bpy.ops.render.render(write_still=True)
        img_old = Image.open(p_out_old).convert("RGB")

        # Render 2: AFTER — new sail_weave + masked overlays (sail_seam, sail_reef, sail_patch)
        p_new_d, p_new_n, p_new_a = _composite_sail_with_overlays(new_dir, tmp_dir, size=1536)
        scene = _setup_cycles(res_w, res_h, samples=samples)
        _setup_maritime_sky_and_sun(scene, sun_elev_deg=16.0, sun_azim_deg=-62.0, sun_energy=5.6)
        sail_new = _make_pbr_material("NewSail", p_new_d, p_new_n, p_new_a, uv_scale=(1.0, 1.0), translucent=0.42)
        spar_m2 = _make_pbr_material("SparNew", p_spar_d, p_spar_n, p_spar_a, uv_scale=(2.0, 1.0))
        rope_m2 = _make_pbr_material("RopeNew", p_rope_d, p_rope_n, p_rope_a, uv_scale=(2.0, 6.0))
        _build_billowing_sail_scene(sail_new, spar_m2, rope_m2)
        _place_camera(scene, loc=(0.52, -4.35, 1.38), target=(0.0, -0.18, 1.30), lens=50.0)
        p_out_new = tmp_dir / "sail_new.png"
        scene.render.filepath = str(p_out_new)
        bpy.ops.render.render(write_still=True)
        img_new = Image.open(p_out_new).convert("RGB")

    # Assemble 3-panel proof: [G15 Source Photos | BEFORE Old Canvas | AFTER New Sail + Overlays]
    mosaic = _make_photo_mosaic(
        [
            ("G15/sail_weave.jpg", photos_dir / "G15/sail_weave.jpg"),
            ("G15/sail_seam.jpg", photos_dir / "G15/sail_seam.jpg"),
            ("G15/sail_reef.jpg", photos_dir / "G15/sail_reef.jpg"),
            ("G15/sail_patch.jpg", photos_dir / "G15/sail_patch.jpg"),
        ],
        cell_w=214,
        cell_h=214,
    )
    # Match height cleanly
    mosaic = mosaic.resize((res_w - 60, res_h), Image.Resampling.LANCZOS)

    pad, header_h, banner_h = 14, 30, 46
    panels = [
        ("G15 Source Photos (weave + seam + reef + patch)", mosaic, (44, 48, 56)),
        ("BEFORE — assets/surfaces/canvas (low 16 deg sun)", img_old, (54, 38, 38)),
        ("AFTER — sail_weave + masked seams, reef band & 1 patch", img_new, (34, 54, 42)),
    ]
    sheet_w = pad + sum(im.width + pad for _, im, _ in panels)
    sheet_h = banner_h + pad + header_h + res_h + pad
    sheet = Image.new("RGB", (sheet_w, sheet_h), (20, 22, 26))
    draw = ImageDraw.Draw(sheet)
    draw.text(
        (pad, 12),
        "Real-Object Proof 1 — Billowing Sail in Low Sun (Blender Cycles CPU, 16 deg sun)",
        fill=(242, 244, 248),
        font=_load_font(20),
    )
    x = pad
    font_lbl = _load_font(14)
    for label, im, bar_col in panels:
        draw.rectangle([x, banner_h + pad, x + im.width, banner_h + pad + header_h], fill=bar_col)
        draw.text((x + 8, banner_h + pad + 7), label, fill=(238, 242, 246), font=font_lbl)
        sheet.paste(im, (x, banner_h + pad + header_h))
        x += im.width + pad

    out_path.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(out_path, format="WEBP", quality=86, method=4)
    print(f"Wrote real sail proof: {out_path} ({out_path.stat().st_size / 1024:.1f} KB)")


# ---------------------------------------------------------------------------
# Proof 2: Coastal Dry-Stone Wall & Tide Outcrop (G16 rock_lichen, rock_tide, turf_wind)
# ---------------------------------------------------------------------------


def _add_displaced_stone_block(
    name: str,
    loc: tuple[float, float, float],
    scale: tuple[float, float, float],
    mat: bpy.types.Material,
    seed: int,
) -> None:
    rng = np.random.default_rng(seed)
    bpy.ops.mesh.primitive_cube_add(size=1.0, location=loc)
    obj = bpy.context.active_object
    obj.name = name
    obj.scale = scale
    bpy.ops.object.transform_apply(scale=True)

    # Subdivide + organic granite displacement + bevel-like rounded edges
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.subdivide(number_cuts=5, smoothness=0.28)
    bpy.ops.object.mode_set(mode="OBJECT")

    mesh = obj.data
    sx, sy, sz = scale
    phase = rng.uniform(0.0, 2.0 * math.pi, size=6)
    for v in mesh.vertices:
        p = v.co
        # Smooth granite fracture undulation
        n1 = math.sin(p.x * 5.2 + phase[0]) * math.cos(p.z * 6.4 + phase[1])
        n2 = math.sin((p.x + p.y) * 9.5 + phase[2]) * math.sin(p.z * 8.2 + phase[3])
        d = 0.022 * n1 + 0.010 * n2
        nrm = v.normal
        v.co = Vector((p.x + nrm.x * d, p.y + nrm.y * d, p.z + nrm.z * d))

    # Box-projected world-scale UV with per-stone deterministic offset so adjacent blocks never look cloned
    uv_layer = mesh.uv_layers.active or mesh.uv_layers.new(name="UVMap")
    uo = float(rng.uniform(0.0, 1.0))
    vo = float(rng.uniform(0.0, 1.0))
    for poly in mesh.polygons:
        nx, ny, nz = abs(poly.normal.x), abs(poly.normal.y), abs(poly.normal.z)
        for li in poly.loop_indices:
            co = mesh.vertices[mesh.loops[li].vertex_index].co
            if ny >= nx and ny >= nz:
                uv_layer.data[li].uv = (co.x * 0.85 + uo, co.z * 0.85 + vo)
            elif nx >= ny and nx >= nz:
                uv_layer.data[li].uv = (co.y * 0.85 + uo, co.z * 0.85 + vo)
            else:
                uv_layer.data[li].uv = (co.x * 0.85 + uo, co.y * 0.85 + vo)
    mesh.update()
    bpy.ops.object.shade_smooth()
    obj.data.materials.append(mat)


def _add_terrain_strip(
    name: str,
    width: float,
    depth: float,
    nx: int,
    ny: int,
    z_fn,
    mat: bpy.types.Material,
    uv_scale: tuple[float, float] = (1.0, 1.0),
) -> bpy.types.Object:
    verts = []
    uvs = []
    faces = []
    for j in range(ny + 1):
        v = j / ny
        y = (v - 0.5) * depth
        for i in range(nx + 1):
            u = i / nx
            x = (u - 0.5) * width
            z = float(z_fn(x, y, u, v))
            verts.append((x, y, z))
            uvs.append((u * uv_scale[0], v * uv_scale[1]))
    for j in range(ny):
        for i in range(nx):
            a = j * (nx + 1) + i
            faces.append((a, a + 1, a + nx + 2, a + nx + 1))

    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(verts, [], faces)
    uv_layer = mesh.uv_layers.new(name="UVMap")
    for poly in mesh.polygons:
        for li in poly.loop_indices:
            uv_layer.data[li].uv = uvs[mesh.loops[li].vertex_index]
    mesh.update()
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(obj)
    bpy.context.view_layer.objects.active = obj
    obj.select_set(True)
    bpy.ops.object.shade_smooth()
    obj.data.materials.append(mat)
    return obj


def render_stone_wall_proof(
    photos_dir: Path,
    new_dir: Path,
    out_path: Path,
    samples: int = 40,
) -> None:
    res_w, res_h = 840, 520
    with tempfile.TemporaryDirectory(prefix="sk-wall-") as tmp:
        tmp_dir = Path(tmp)
        _, p_rl_d, p_rl_n, p_rl_a = _prepare_graded_maps(new_dir, "rock_lichen", tmp_dir)
        _, p_rt_d, p_rt_n, p_rt_a = _prepare_graded_maps(new_dir, "rock_tide", tmp_dir)
        _, p_tf_d, p_tf_n, p_tf_a = _prepare_graded_maps(new_dir, "turf_wind", tmp_dir)
        _, p_ht_d, p_ht_n, p_ht_a = _prepare_graded_maps(new_dir, "heather_scrub", tmp_dir)

        scene = _setup_cycles(res_w, res_h, samples=samples)
        _setup_maritime_sky_and_sun(scene, sun_elev_deg=17.0, sun_azim_deg=-52.0, sun_energy=5.6)

        mat_lichen = _make_pbr_material("RockLichen", p_rl_d, p_rl_n, p_rl_a, uv_scale=(1.0, 1.0), normal_strength=1.15)
        mat_tide = _make_pbr_material("RockTide", p_rt_d, p_rt_n, p_rt_a, uv_scale=(1.0, 1.0), normal_strength=1.20)
        mat_turf = _make_pbr_material("TurfWind", p_tf_d, p_tf_n, p_tf_a, uv_scale=(2.4, 1.6), normal_strength=1.10)
        mat_heather = _make_pbr_material("HeatherScrub", p_ht_d, p_ht_n, p_ht_a, uv_scale=(2.0, 1.6), normal_strength=1.15)

        # 1. Lower dark wet intertidal rock shelf (`rock_tide`) rising from water
        def tide_z(x: float, y: float, u: float, v: float) -> float:
            slope = 0.68 * (v**0.85) - 0.08
            crag = 0.14 * math.sin(x * 1.9 + 0.5) * math.cos(y * 2.4) + 0.06 * math.sin(x * 4.3 - y * 3.7)
            return slope + crag

        _add_terrain_strip("TideOutcrop", 6.2, 2.8, 72, 42, tide_z, mat_tide, uv_scale=(3.2, 1.6))

        # 2. Coursed dry-stone coastal harbour wall (`rock_lichen`) resting on the intertidal outcrop
        courses = [
            (0.68, 0.40, 0.72, 0.00),
            (1.06, 0.36, 0.66, 0.34),
            (1.40, 0.34, 0.62, 0.14),
            (1.72, 0.30, 0.58, 0.42),
        ]
        seed = 100
        for row_idx, (zc, h_blk, y_off, x_shift) in enumerate(courses):
            x_cur = -2.45 + x_shift
            while x_cur < 2.25:
                rng = np.random.default_rng(seed)
                w_blk = float(rng.uniform(0.56, 0.92))
                d_blk = float(rng.uniform(0.58, 0.72))
                jy = float(rng.uniform(-0.04, 0.04))
                jz = float(rng.uniform(-0.02, 0.02))
                _add_displaced_stone_block(
                    f"Stone_{row_idx}_{seed}",
                    loc=(x_cur + w_blk * 0.5, y_off + jy, zc + jz),
                    scale=(w_blk * 0.97, d_blk, h_blk * 0.96),
                    mat=mat_lichen,
                    seed=seed,
                )
                x_cur += w_blk + 0.012
                seed += 1

        # Extra weathered intertidal boulders jutting out along the base
        for b_idx, (bx, by, bz, sc) in enumerate(
            [
                (-1.65, -0.35, 0.36, (0.95, 0.78, 0.52)),
                (1.45, -0.42, 0.34, (1.05, 0.84, 0.48)),
                (0.18, -0.62, 0.24, (0.76, 0.64, 0.38)),
            ]
        ):
            _add_displaced_stone_block(f"TideBoulder_{b_idx}", (bx, by, bz), sc, mat_tide, seed=500 + b_idx)

        # 3. Wind-cropped grass bank cresting the wall (`turf_wind`) + dark heather hill behind
        def turf_z(x: float, y: float, u: float, v: float) -> float:
            # Sits right on top of the stone wall (y in 0.4..3.2, z starts ~1.84 and rises gently to 2.55)
            crest = 1.84 + 0.52 * (v**0.72)
            undul = 0.07 * math.sin(x * 1.4 + 0.8) + 0.04 * math.cos(x * 3.1 + y * 2.2)
            lip = -0.14 * max(0.0, 0.12 - v) / 0.12
            return crest + undul + lip

        turf_obj = _add_terrain_strip("TurfBank", 6.4, 2.8, 56, 36, turf_z, mat_turf, uv_scale=(1.0, 1.0))
        turf_obj.location = (0.0, 1.82, 0.0)

        def heather_z(x: float, y: float, u: float, v: float) -> float:
            return 1.96 + 0.95 * (v**0.80) + 0.10 * math.sin(x * 0.9)

        heather_obj = _add_terrain_strip("HeatherRidge", 12.0, 4.2, 48, 28, heather_z, mat_heather, uv_scale=(1.5, 1.5))
        heather_obj.location = (0.0, 4.4, 0.0)

        # 4. Dark northern sea plane reflecting the low sun & rock
        bpy.ops.mesh.primitive_plane_add(size=18.0, location=(0.0, -3.5, 0.16))
        water = bpy.context.active_object
        w_mat = bpy.data.materials.new("NorthSea")
        w_mat.use_nodes = True
        w_bsdf = w_mat.node_tree.nodes.get("Principled BSDF")
        w_bsdf.inputs["Base Color"].default_value = (0.015, 0.032, 0.042, 1.0)
        w_bsdf.inputs["Roughness"].default_value = 0.12
        w_bsdf.inputs["IOR"].default_value = 1.333
        water.data.materials.append(w_mat)

        _place_camera(scene, loc=(-0.95, -3.55, 1.52), target=(0.12, 0.55, 1.18), lens=38.0)
        out_png = tmp_dir / "stone_wall.png"
        scene.render.filepath = str(out_png)
        bpy.ops.render.render(write_still=True)
        render_img = Image.open(out_png).convert("RGB")

    mosaic = _make_photo_mosaic(
        [
            ("G16/rock_lichen.jpg", photos_dir / "G16/rock_lichen.jpg"),
            ("G16/rock_tide.jpg", photos_dir / "G16/rock_tide.jpg"),
            ("G16/turf_wind.jpg", photos_dir / "G16/turf_wind.jpg"),
            ("G16/heather_scrub.jpg", photos_dir / "G16/heather_scrub.jpg"),
        ],
        cell_w=228,
        cell_h=228,
    ).resize((500, res_h), Image.Resampling.LANCZOS)

    pad, header_h, banner_h = 14, 30, 46
    sheet_w = pad + mosaic.width + pad + render_img.width + pad
    sheet_h = banner_h + pad + header_h + res_h + pad
    sheet = Image.new("RGB", (sheet_w, sheet_h), (20, 22, 26))
    draw = ImageDraw.Draw(sheet)
    draw.text(
        (pad, 12),
        "Real-Object Proof 2 — Coastal Stone Wall & Intertidal Outcrop in Low Sun (G16)",
        fill=(242, 244, 248),
        font=_load_font(20),
    )
    font_lbl = _load_font(14)
    for x, label, im, bar_col in [
        (pad, "G16 Photos (rock_lichen, rock_tide, turf, heather)", mosaic, (44, 48, 56)),
        (pad + mosaic.width + pad, "AFTER — Dry-Stone Wall (rock_lichen) + Wet Base (rock_tide) + Turf Crest", render_img, (34, 54, 42)),
    ]:
        draw.rectangle([x, banner_h + pad, x + im.width, banner_h + pad + header_h], fill=bar_col)
        draw.text((x + 8, banner_h + pad + 7), label, fill=(238, 242, 246), font=font_lbl)
        sheet.paste(im, (x, banner_h + pad + header_h))

    out_path.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(out_path, format="WEBP", quality=86, method=4)
    print(f"Wrote real stone wall proof: {out_path} ({out_path.stat().st_size / 1024:.1f} KB)")


# ---------------------------------------------------------------------------
# Proof 3: Northern Shingle Beach Strip (G16 shingle_dry, shingle_wet, weed_line, foam_lace)
# ---------------------------------------------------------------------------


def _build_beach_blended_material(
    p_dry: tuple[Path, Path, Path],
    p_wet: tuple[Path, Path, Path],
    p_weed: tuple[Path, Path, Path],
    p_foam: tuple[Path, Path, Path, Path],
) -> bpy.types.Material:
    """Multi-zone coastal beach shader blending wet shingle -> weed wrack -> dry berm + lacy swash foam."""
    mat = bpy.data.materials.new(name="ShingleBeachComposite")
    mat.use_nodes = True
    nt = mat.node_tree
    nt.nodes.clear()

    out = nt.nodes.new("ShaderNodeOutputMaterial")
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])

    tex_coord = nt.nodes.new("ShaderNodeTexCoord")
    sep_uv = nt.nodes.new("ShaderNodeSeparateXYZ")
    nt.links.new(tex_coord.outputs["UV"], sep_uv.inputs["Vector"])

    # Organic wiggle along the shoreline (v = 0 sea edge .. 1 upper dry berm)
    noise = nt.nodes.new("ShaderNodeTexNoise")
    noise.inputs["Scale"].default_value = 4.5
    noise.inputs["Detail"].default_value = 5.0
    nt.links.new(tex_coord.outputs["UV"], noise.inputs["Vector"])

    wiggle = nt.nodes.new("ShaderNodeMath")
    wiggle.operation = "MULTIPLY_ADD"
    wiggle.inputs[1].default_value = 0.09
    wiggle.inputs[2].default_value = -0.045
    nt.links.new(noise.outputs["Fac"], wiggle.inputs[0])

    v_wig = nt.nodes.new("ShaderNodeMath")
    v_wig.operation = "ADD"
    nt.links.new(sep_uv.outputs["Y"], v_wig.inputs[0])
    nt.links.new(wiggle.outputs["Value"], v_wig.inputs[1])

    def load_layer(paths: tuple[Path, Path, Path], sx: float, sy: float):
        mp = nt.nodes.new("ShaderNodeMapping")
        mp.inputs["Scale"].default_value = (sx, sy, 1.0)
        nt.links.new(tex_coord.outputs["UV"], mp.inputs["Vector"])
        td = nt.nodes.new("ShaderNodeTexImage")
        td.image = bpy.data.images.load(str(paths[0]), check_existing=False)
        td.image.colorspace_settings.name = "sRGB"
        nt.links.new(mp.outputs["Vector"], td.inputs["Vector"])

        tn = nt.nodes.new("ShaderNodeTexImage")
        tn.image = bpy.data.images.load(str(paths[1]), check_existing=False)
        tn.image.colorspace_settings.name = "Non-Color"
        nt.links.new(mp.outputs["Vector"], tn.inputs["Vector"])

        ta = nt.nodes.new("ShaderNodeTexImage")
        ta.image = bpy.data.images.load(str(paths[2]), check_existing=False)
        ta.image.colorspace_settings.name = "Non-Color"
        nt.links.new(mp.outputs["Vector"], ta.inputs["Vector"])

        sa = nt.nodes.new("ShaderNodeSeparateColor")
        nt.links.new(ta.outputs["Color"], sa.inputs["Color"])
        # Multiply diffuse * AO
        ma = nt.nodes.new("ShaderNodeMix")
        ma.data_type = "RGBA"
        ma.blend_type = "MULTIPLY"
        ma.inputs["Factor"].default_value = 0.85
        nt.links.new(td.outputs["Color"], ma.inputs["A"])
        nt.links.new(sa.outputs["Red"], ma.inputs["B"])
        return ma.outputs["Result"], tn.outputs["Color"], sa.outputs["Green"]

    c_wet, n_wet, r_wet = load_layer(p_wet, 3.6, 2.8)
    c_dry, n_dry, r_dry = load_layer(p_dry, 3.6, 2.8)
    # Weed line wraps horizontally along beach (U * 3.0) and spans cleanly across wrack band in V
    mp_weed = nt.nodes.new("ShaderNodeMapping")
    mp_weed.inputs["Scale"].default_value = (3.0, 2.4, 1.0)
    mp_weed.inputs["Location"].default_value = (0.0, -0.78, 0.0)
    nt.links.new(tex_coord.outputs["UV"], mp_weed.inputs["Vector"])
    wd = nt.nodes.new("ShaderNodeTexImage")
    wd.image = bpy.data.images.load(str(p_weed[0]), check_existing=False)
    wd.image.colorspace_settings.name = "sRGB"
    nt.links.new(mp_weed.outputs["Vector"], wd.inputs["Vector"])
    wn = nt.nodes.new("ShaderNodeTexImage")
    wn.image = bpy.data.images.load(str(p_weed[1]), check_existing=False)
    wn.image.colorspace_settings.name = "Non-Color"
    nt.links.new(mp_weed.outputs["Vector"], wn.inputs["Vector"])
    wa = nt.nodes.new("ShaderNodeTexImage")
    wa.image = bpy.data.images.load(str(p_weed[2]), check_existing=False)
    wa.image.colorspace_settings.name = "Non-Color"
    nt.links.new(mp_weed.outputs["Vector"], wa.inputs["Vector"])
    wsa = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(wa.outputs["Color"], wsa.inputs["Color"])
    wma = nt.nodes.new("ShaderNodeMix")
    wma.data_type = "RGBA"
    wma.blend_type = "MULTIPLY"
    wma.inputs["Factor"].default_value = 0.85
    nt.links.new(wd.outputs["Color"], wma.inputs["A"])
    nt.links.new(wsa.outputs["Red"], wma.inputs["B"])
    c_weed, n_weed, r_weed = wma.outputs["Result"], wn.outputs["Color"], wsa.outputs["Green"]

    # Mask 1: wet (v < 0.44) -> dry (v > 0.56)
    ramp_dry = nt.nodes.new("ShaderNodeMapRange")
    ramp_dry.inputs["From Min"].default_value = 0.40
    ramp_dry.inputs["From Max"].default_value = 0.56
    nt.links.new(v_wig.outputs["Value"], ramp_dry.inputs["Value"])

    def mix_rgba(fac, a, b):
        m = nt.nodes.new("ShaderNodeMix")
        m.data_type = "RGBA"
        nt.links.new(fac, m.inputs["Factor"])
        nt.links.new(a, m.inputs["A"])
        nt.links.new(b, m.inputs["B"])
        return m.outputs["Result"]

    def mix_float(fac, a, b):
        m = nt.nodes.new("ShaderNodeMix")
        m.data_type = "FLOAT"
        nt.links.new(fac, m.inputs["Factor"])
        nt.links.new(a, m.inputs["A"])
        nt.links.new(b, m.inputs["B"])
        return m.outputs["Result"]

    c_sh = mix_rgba(ramp_dry.outputs["Result"], c_wet, c_dry)
    n_sh = mix_rgba(ramp_dry.outputs["Result"], n_wet, n_dry)
    r_sh = mix_float(ramp_dry.outputs["Result"], r_wet, r_dry)

    # Mask 2: high-water weed wrack band centered at v = 0.55 (width ~0.22)
    weed_ramp = nt.nodes.new("ShaderNodeValToRGB")
    weed_ramp.color_ramp.elements[0].position = 0.42
    weed_ramp.color_ramp.elements[0].color = (0.0, 0.0, 0.0, 1.0)
    e1 = weed_ramp.color_ramp.elements.new(0.51)
    e1.color = (1.0, 1.0, 1.0, 1.0)
    e2 = weed_ramp.color_ramp.elements.new(0.61)
    e2.color = (1.0, 1.0, 1.0, 1.0)
    weed_ramp.color_ramp.elements[3].position = 0.70
    weed_ramp.color_ramp.elements[3].color = (0.0, 0.0, 0.0, 1.0)
    nt.links.new(v_wig.outputs["Value"], weed_ramp.inputs["Fac"])

    c_bw = mix_rgba(weed_ramp.outputs["Color"], c_sh, c_weed)
    n_bw = mix_rgba(weed_ramp.outputs["Color"], n_sh, n_weed)
    r_bw = mix_float(weed_ramp.outputs["Color"], r_sh, r_weed)

    # Mask 3: lacy sea foam swash edge (v in 0.05..0.34) driven by foam_lace_mask.webp!
    mp_foam = nt.nodes.new("ShaderNodeMapping")
    mp_foam.inputs["Scale"].default_value = (3.4, 2.6, 1.0)
    nt.links.new(tex_coord.outputs["UV"], mp_foam.inputs["Vector"])
    tf_d = nt.nodes.new("ShaderNodeTexImage")
    tf_d.image = bpy.data.images.load(str(p_foam[0]), check_existing=False)
    tf_d.image.colorspace_settings.name = "sRGB"
    nt.links.new(mp_foam.outputs["Vector"], tf_d.inputs["Vector"])
    tf_m = nt.nodes.new("ShaderNodeTexImage")
    tf_m.image = bpy.data.images.load(str(p_foam[3]), check_existing=False)
    tf_m.image.colorspace_settings.name = "Non-Color"
    nt.links.new(mp_foam.outputs["Vector"], tf_m.inputs["Vector"])

    foam_band = nt.nodes.new("ShaderNodeValToRGB")
    foam_band.color_ramp.elements[0].position = 0.04
    foam_band.color_ramp.elements[0].color = (0.0, 0.0, 0.0, 1.0)
    fb1 = foam_band.color_ramp.elements.new(0.14)
    fb1.color = (0.95, 0.95, 0.95, 1.0)
    fb2 = foam_band.color_ramp.elements.new(0.24)
    fb2.color = (0.80, 0.80, 0.80, 1.0)
    foam_band.color_ramp.elements[3].position = 0.35
    foam_band.color_ramp.elements[3].color = (0.0, 0.0, 0.0, 1.0)
    nt.links.new(v_wig.outputs["Value"], foam_band.inputs["Fac"])

    foam_alpha = nt.nodes.new("ShaderNodeMath")
    foam_alpha.operation = "MULTIPLY"
    nt.links.new(tf_m.outputs["Color"], foam_alpha.inputs[0])
    nt.links.new(foam_band.outputs["Color"], foam_alpha.inputs[1])

    c_final = mix_rgba(foam_alpha.outputs["Value"], c_bw, tf_d.outputs["Color"])
    r_foam_const = nt.nodes.new("ShaderNodeValue")
    r_foam_const.outputs[0].default_value = 0.36
    r_final = mix_float(foam_alpha.outputs["Value"], r_bw, r_foam_const.outputs[0])

    nor_map = nt.nodes.new("ShaderNodeNormalMap")
    nor_map.space = "TANGENT"
    nor_map.inputs["Strength"].default_value = 1.25
    nt.links.new(n_bw, nor_map.inputs["Color"])

    nt.links.new(c_final, bsdf.inputs["Base Color"])
    nt.links.new(r_final, bsdf.inputs["Roughness"])
    nt.links.new(nor_map.outputs["Normal"], bsdf.inputs["Normal"])
    return mat


def render_shingle_beach_proof(
    photos_dir: Path,
    new_dir: Path,
    out_path: Path,
    samples: int = 40,
) -> None:
    res_w, res_h = 840, 520
    with tempfile.TemporaryDirectory(prefix="sk-beach-") as tmp:
        tmp_dir = Path(tmp)
        _, p_sd_d, p_sd_n, p_sd_a = _prepare_graded_maps(new_dir, "shingle_dry", tmp_dir)
        _, p_sw_d, p_sw_n, p_sw_a = _prepare_graded_maps(new_dir, "shingle_wet", tmp_dir)
        _, p_wl_d, p_wl_n, p_wl_a = _prepare_graded_maps(new_dir, "weed_line", tmp_dir)
        _, p_fl_d, p_fl_n, p_fl_a = _prepare_graded_maps(new_dir, "foam_lace", tmp_dir)
        p_fl_m = tmp_dir / "foam_lace_mask.png"
        Image.open(new_dir / "overlays/foam_lace_mask.webp").convert("L").save(p_fl_m)

        scene = _setup_cycles(res_w, res_h, samples=samples)
        # Side-raking golden low sun (17 deg) so wet pebbles gleam without washing out weed_line & dry berm
        _setup_maritime_sky_and_sun(scene, sun_elev_deg=17.0, sun_azim_deg=108.0, sun_energy=5.4)

        beach_mat = _build_beach_blended_material(
            (p_sd_d, p_sd_n, p_sd_a),
            (p_sw_d, p_sw_n, p_sw_a),
            (p_wl_d, p_wl_n, p_wl_a),
            (p_fl_d, p_fl_n, p_fl_a, p_fl_m),
        )

        # Smooth natural sloping shingle beach berm extending off-frame on both sides
        def beach_z(x: float, y: float, u: float, v: float) -> float:
            berm = -0.22 + 1.05 * (v**1.06) + 0.06 * math.exp(-((v - 0.56) / 0.18) ** 2)
            cusp = 0.055 * math.sin(x * 0.72 + 0.4) * (0.4 + 0.6 * v)
            return berm + cusp

        _add_terrain_strip("ShingleBeach", 22.0, 8.0, 128, 72, beach_z, beach_mat, uv_scale=(2.2, 1.0))

        # Shallow dark coastal sea water lapping naturally onto the wet shingle swash zone (z = 0.09)
        bpy.ops.mesh.primitive_plane_add(size=40.0, location=(0.0, -4.5, 0.09))
        water = bpy.context.active_object
        w_mat = bpy.data.materials.new("SwashWater")
        w_mat.use_nodes = True
        w_bsdf = w_mat.node_tree.nodes.get("Principled BSDF")
        w_bsdf.inputs["Base Color"].default_value = (0.012, 0.028, 0.040, 1.0)
        w_bsdf.inputs["Roughness"].default_value = 0.10
        w_bsdf.inputs["IOR"].default_value = 1.333
        water.data.materials.append(w_mat)

        # Elevated oblique coastal view showing water + foam_lace -> wet shingle -> weed_line -> dry berm
        _place_camera(scene, loc=(-2.35, -2.55, 1.65), target=(0.85, 0.40, 0.24), lens=38.0)
        out_png = tmp_dir / "shingle_beach.png"
        scene.render.filepath = str(out_png)
        bpy.ops.render.render(write_still=True)
        render_img = Image.open(out_png).convert("RGB")

    mosaic = _make_photo_mosaic(
        [
            ("G16/shingle_dry.jpg", photos_dir / "G16/shingle_dry.jpg"),
            ("G16/shingle_wet.jpg", photos_dir / "G16/shingle_wet.jpg"),
            ("G16/weed_line.jpg", photos_dir / "G16/weed_line.jpg"),
            ("G16/foam_lace.jpg", photos_dir / "G16/foam_lace.jpg"),
        ],
        cell_w=228,
        cell_h=228,
    ).resize((500, res_h), Image.Resampling.LANCZOS)

    pad, header_h, banner_h = 14, 30, 46
    sheet_w = pad + mosaic.width + pad + render_img.width + pad
    sheet_h = banner_h + pad + header_h + res_h + pad
    sheet = Image.new("RGB", (sheet_w, sheet_h), (20, 22, 26))
    draw = ImageDraw.Draw(sheet)
    draw.text(
        (pad, 12),
        "Real-Object Proof 3 — Northern Shingle Beach in Low Grazing Sun (G16)",
        fill=(242, 244, 248),
        font=_load_font(20),
    )
    font_lbl = _load_font(14)
    for x, label, im, bar_col in [
        (pad, "G16 Photos (shingle_dry, shingle_wet, weed, foam)", mosaic, (44, 48, 56)),
        (pad + mosaic.width + pad, "AFTER — Wet Swash + Foam Lace + Wrack Line + Dry Berm (17 deg sun)", render_img, (34, 54, 42)),
    ]:
        draw.rectangle([x, banner_h + pad, x + im.width, banner_h + pad + header_h], fill=bar_col)
        draw.text((x + 8, banner_h + pad + 7), label, fill=(238, 242, 246), font=font_lbl)
        sheet.paste(im, (x, banner_h + pad + header_h))

    out_path.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(out_path, format="WEBP", quality=86, method=4)
    print(f"Wrote real shingle beach proof: {out_path} ({out_path.stat().st_size / 1024:.1f} KB)")


def main(argv: list[str] | None = None) -> int:
    repo_root = Path(__file__).resolve().parents[3]
    parser = argparse.ArgumentParser(description="Render Blender Cycles real-object visual proofs beside source photos.")
    parser.add_argument("--photos", type=Path, required=True, help="Root folder containing G15/, G10/, G16/ photos")
    parser.add_argument("--old-surfaces", type=Path, default=repo_root / "assets/surfaces")
    parser.add_argument("--new-surfaces", type=Path, default=repo_root / "tools/surface-kit/surfaces")
    parser.add_argument("--proofs", type=Path, default=repo_root / "tools/surface-kit/proofs")
    parser.add_argument("--samples", type=int, default=24)
    parser.add_argument("--only", nargs="*", choices=["sail", "wall", "beach"], default=None)
    args = parser.parse_args(argv)

    targets = set(args.only) if args.only else {"sail", "wall", "beach"}
    if "sail" in targets:
        render_sail_proof(args.photos, args.old_surfaces, args.new_surfaces, args.proofs / "real_sail_in_sun.webp", samples=args.samples)
    if "wall" in targets:
        render_stone_wall_proof(args.photos, args.new_surfaces, args.proofs / "real_stone_wall.webp", samples=args.samples)
    if "beach" in targets:
        render_shingle_beach_proof(args.photos, args.new_surfaces, args.proofs / "real_shingle_beach.webp", samples=args.samples)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
