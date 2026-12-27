#!/usr/bin/env python3
"""Cycles CPU photorealistic render & photo-comparison suite for tools/rocks/.

Generates three high-resolution verification sheets under tools/rocks/renders/:
  1. renders/rocks_vs_photo.jpg    - All 6 normal-baked low-poly rocks on a northern
                                     shingle & tidal shore beside G16 rock_lichen,
                                     G16 rock_tide, and G17 r3-c-golden shore photos.
  2. renders/rocks_detail_bake.jpg - 6x3 proof grid: [High-Poly 81,920 tris] vs
                                     [LOD0 <=6k WITHOUT Normal Map] vs
                                     [LOD0 <=6k WITH 1024 Normal Map + G16 Surface].
  3. renders/rocks_lineup.jpg      - All 6 rocks beside a 1.80 m reference figure.

Usage:
    /home/antigravity/.cache/bpy531-venv/bin/python tools/rocks/render.py
"""

from __future__ import annotations

import argparse
import math
import sys
import tempfile
from pathlib import Path

import bpy
import bmesh
from mathutils import Euler, Vector
from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).resolve().parent
REPO_ROOT = HERE.parents[1]
if str(HERE) not in sys.path:
    sys.path.insert(0, str(HERE))

from rock_sculpt import ROCK_ORDER, ROCK_SPECS, RockSpec  # noqa: E402

DEFAULT_PHOTOS_ROOT = Path("/home/antigravity/SAAF1/worktrees/gemini-photos/collab/gemini/photos")
FALLBACK_SCANS = REPO_ROOT / "assets" / "surfaces" / "scans"


def _find_photo(photos_root: Path, rel: str, fallback_scan: str) -> Path:
    cand = photos_root / rel
    if cand.exists():
        return cand
    fb = FALLBACK_SCANS / fallback_scan
    if fb.exists():
        return fb
    raise FileNotFoundError(f"Missing reference texture: {cand} (fallback {fb})")


def _load_image_cached(path: Path, colorspace: str = "sRGB") -> bpy.types.Image:
    key = f"{path.name}__{colorspace}"
    if key in bpy.data.images:
        return bpy.data.images[key]
    img = bpy.data.images.load(str(path), check_existing=False)
    img.name = key
    img.colorspace_settings.name = colorspace
    return img


def _setup_cycles_render(res_x: int, res_y: int, samples: int = 16, seed: int = 42) -> None:
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = samples
    scene.cycles.use_adaptive_sampling = True
    scene.cycles.adaptive_threshold = 0.04
    scene.cycles.use_denoising = False
    scene.cycles.seed = seed
    scene.cycles.use_animated_seed = False
    scene.cycles.max_bounces = 2
    scene.cycles.diffuse_bounces = 1
    scene.cycles.glossy_bounces = 1
    scene.cycles.transmission_bounces = 0
    scene.cycles.volume_bounces = 0
    scene.cycles.transparent_max_bounces = 0
    scene.render.resolution_x = res_x
    scene.render.resolution_y = res_y
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = "PNG"
    scene.view_settings.view_transform = "AgX"
    try:
        scene.view_settings.look = "AgX - Medium High Contrast"
    except Exception:
        pass
    scene.view_settings.exposure = 0.0


def _setup_northern_sky(sun_elev_deg: float = 22.0, sun_azim_deg: float = -48.0, overcast: float = 0.35) -> None:
    """Create crisp northern coastal daylight (cool sky dome + low coastal sun)."""
    scene = bpy.context.scene
    world = bpy.data.worlds.new("NorthernCoastWorld")
    scene.world = world
    world.use_nodes = True
    nt = world.node_tree
    nt.nodes.clear()

    out = nt.nodes.new("ShaderNodeOutputWorld")
    bg = nt.nodes.new("ShaderNodeBackground")
    bg.inputs["Strength"].default_value = 0.85

    tex_coord = nt.nodes.new("ShaderNodeTexCoord")
    sep = nt.nodes.new("ShaderNodeSeparateXYZ")
    ramp = nt.nodes.new("ShaderNodeValToRGB")
    # Northern coastal horizon haze -> cool steel-blue zenith
    ramp.color_ramp.elements[0].position = 0.0
    ramp.color_ramp.elements[0].color = (0.58, 0.62, 0.68, 1.0)
    e1 = ramp.color_ramp.elements.new(0.22)
    e1.color = (0.42, 0.52, 0.66, 1.0)
    ramp.color_ramp.elements[1].position = 0.85
    ramp.color_ramp.elements[1].color = (0.20, 0.34, 0.56, 1.0)

    nt.links.new(tex_coord.outputs["Generated"], sep.inputs["Vector"])
    nt.links.new(sep.outputs["Z"], ramp.inputs["Fac"])
    nt.links.new(ramp.outputs["Color"], bg.inputs["Color"])
    nt.links.new(bg.outputs["Background"], out.inputs["Surface"])

    # Warm-neutral low northern sun
    sun_data = bpy.data.lights.new("NorthernSun", type="SUN")
    sun_data.energy = 3.6 * (1.0 - 0.45 * overcast)
    sun_data.angle = math.radians(1.4 + 4.0 * overcast)
    sun_data.color = (1.0, 0.93, 0.82)
    sun_obj = bpy.data.objects.new("NorthernSun", sun_data)
    bpy.context.collection.objects.link(sun_obj)
    sun_obj.rotation_euler = Euler(
        (math.radians(90.0 - sun_elev_deg), 0.0, math.radians(sun_azim_deg)),
        "XYZ",
    )


def _create_clay_material(name: str = "RockClay") -> bpy.types.Material:
    mat = bpy.data.materials.new(name=name)
    mat.use_nodes = True
    nt = mat.node_tree
    bsdf = nt.nodes.get("Principled BSDF")
    bsdf.inputs["Base Color"].default_value = (0.44, 0.43, 0.41, 1.0)
    bsdf.inputs["Roughness"].default_value = 0.74
    bsdf.inputs["Metallic"].default_value = 0.0
    return mat


def _create_g16_baked_rock_material(
    spec: RockSpec,
    normal_path: Path,
    ao_path: Path,
    rock_lichen_path: Path,
    rock_tide_path: Path,
    rock_height_m: float,
    pure_baked_normal: bool = True,
) -> bpy.types.Material:
    """Photoreal G16 coastal rock shader combining:
    - Box-projected G16 rock_lichen (dry upper rock) & G16 rock_tide (wet lower tidal zone)
    - Baked 1024x1024 AO cavity mask for deep crevice darkening
    - Baked 1024x1024 OpenGL (+Y) tangent-space normal map on UVMap (pure baked detail!)
    """
    mat = bpy.data.materials.new(name=f"G16_{spec.name}")
    mat.use_nodes = True
    nt = mat.node_tree
    nt.nodes.clear()

    out = nt.nodes.new("ShaderNodeOutputMaterial")
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    bsdf.inputs["Metallic"].default_value = 0.0
    bsdf.inputs["IOR"].default_value = 1.48

    # Object coordinates for seamless box-projected G16 surface photos
    tc = nt.nodes.new("ShaderNodeTexCoord")
    mapping = nt.nodes.new("ShaderNodeMapping")
    mapping.inputs["Scale"].default_value = (0.78, 0.78, 0.78)
    nt.links.new(tc.outputs["Object"], mapping.inputs["Vector"])

    # G16 rock_lichen (dry granite/lichen upper surfaces)
    tex_lichen = nt.nodes.new("ShaderNodeTexImage")
    tex_lichen.image = _load_image_cached(rock_lichen_path, "sRGB")
    tex_lichen.projection = "BOX"
    tex_lichen.projection_blend = 0.25
    nt.links.new(mapping.outputs["Vector"], tex_lichen.inputs["Vector"])

    # G16 rock_tide (dark wet intertidal rock + barnacles/weed)
    tex_tide = nt.nodes.new("ShaderNodeTexImage")
    tex_tide.image = _load_image_cached(rock_tide_path, "sRGB")
    tex_tide.projection = "BOX"
    tex_tide.projection_blend = 0.25
    nt.links.new(mapping.outputs["Vector"], tex_tide.inputs["Vector"])

    # UVMap for baked 1024x1024 normal & AO maps
    uv_node = nt.nodes.new("ShaderNodeUVMap")
    uv_node.uv_map = "UVMap"

    tex_nor = nt.nodes.new("ShaderNodeTexImage")
    tex_nor.image = _load_image_cached(normal_path, "Non-Color")
    nt.links.new(uv_node.outputs["UV"], tex_nor.inputs["Vector"])

    nor_map = nt.nodes.new("ShaderNodeNormalMap")
    nor_map.space = "TANGENT"
    nor_map.uv_map = "UVMap"
    nor_map.inputs["Strength"].default_value = 1.0
    nt.links.new(tex_nor.outputs["Color"], nor_map.inputs["Color"])

    tex_ao = nt.nodes.new("ShaderNodeTexImage")
    tex_ao.image = _load_image_cached(ao_path, "Non-Color")
    nt.links.new(uv_node.outputs["UV"], tex_ao.inputs["Vector"])

    # Organic tidal line blend: normalized object Z + low-frequency noise -> dry lichen vs wet tide
    sep_obj = nt.nodes.new("ShaderNodeSeparateXYZ")
    nt.links.new(tc.outputs["Object"], sep_obj.inputs["Vector"])

    wave_noise = nt.nodes.new("ShaderNodeTexNoise")
    wave_noise.inputs["Scale"].default_value = 1.6
    wave_noise.inputs["Detail"].default_value = 3.0
    nt.links.new(tc.outputs["Object"], wave_noise.inputs["Vector"])

    # z_perturbed = z / rock_height + (noise - 0.5) * 0.22
    div_h = nt.nodes.new("ShaderNodeMath")
    div_h.operation = "DIVIDE"
    div_h.inputs[1].default_value = max(rock_height_m, 0.25)
    nt.links.new(sep_obj.outputs["Z"], div_h.inputs[0])

    noise_centered = nt.nodes.new("ShaderNodeMapRange")
    noise_centered.inputs["From Min"].default_value = 0.0
    noise_centered.inputs["From Max"].default_value = 1.0
    noise_centered.inputs["To Min"].default_value = -0.14
    noise_centered.inputs["To Max"].default_value = 0.14
    nt.links.new(wave_noise.outputs["Fac"], noise_centered.inputs["Value"])

    z_pert = nt.nodes.new("ShaderNodeMath")
    z_pert.operation = "ADD"
    nt.links.new(div_h.outputs["Value"], z_pert.inputs[0])
    nt.links.new(noise_centered.outputs["Result"], z_pert.inputs[1])

    # Dry factor: 0 below tide line, 1 above tide line + transition band
    dry_fac = nt.nodes.new("ShaderNodeMapRange")
    dry_fac.clamp = True
    dry_fac.interpolation_type = "SMOOTHSTEP"
    dry_fac.inputs["From Min"].default_value = max(0.05, spec.tide_line_frac - 0.12)
    dry_fac.inputs["From Max"].default_value = min(0.92, spec.tide_line_frac + 0.18)
    dry_fac.inputs["To Min"].default_value = 0.0
    dry_fac.inputs["To Max"].default_value = 1.0
    nt.links.new(z_pert.outputs["Value"], dry_fac.inputs["Value"])

    # Mix rock_tide (wet base) -> rock_lichen (dry top)
    mix_col = nt.nodes.new("ShaderNodeMix")
    mix_col.data_type = "RGBA"
    nt.links.new(dry_fac.outputs["Result"], mix_col.inputs["Factor"])
    nt.links.new(tex_tide.outputs["Color"], mix_col.inputs["A"])
    nt.links.new(tex_lichen.outputs["Color"], mix_col.inputs["B"])

    # Slightly darken wet tidal zone (realistic water-soaked stone darkening)
    wet_darken = nt.nodes.new("ShaderNodeMapRange")
    wet_darken.clamp = True
    wet_darken.inputs["From Min"].default_value = 0.0
    wet_darken.inputs["From Max"].default_value = 1.0
    wet_darken.inputs["To Min"].default_value = 0.68
    wet_darken.inputs["To Max"].default_value = 0.96
    nt.links.new(dry_fac.outputs["Result"], wet_darken.inputs["Value"])

    # Multiply by AO crevice darkening (0.40 in deepest cracks -> 1.0 on open ridges)
    ao_scale = nt.nodes.new("ShaderNodeMapRange")
    ao_scale.clamp = True
    ao_scale.inputs["From Min"].default_value = 0.0
    ao_scale.inputs["From Max"].default_value = 1.0
    ao_scale.inputs["To Min"].default_value = 0.36
    ao_scale.inputs["To Max"].default_value = 1.0
    nt.links.new(tex_ao.outputs["Color"], ao_scale.inputs["Value"])

    comb_shade = nt.nodes.new("ShaderNodeMath")
    comb_shade.operation = "MULTIPLY"
    nt.links.new(wet_darken.outputs["Result"], comb_shade.inputs[0])
    nt.links.new(ao_scale.outputs["Result"], comb_shade.inputs[1])

    final_col = nt.nodes.new("ShaderNodeMix")
    final_col.data_type = "RGBA"
    final_col.blend_type = "MULTIPLY"
    final_col.inputs["Factor"].default_value = 1.0
    nt.links.new(mix_col.outputs["Result"], final_col.inputs["A"])
    nt.links.new(comb_shade.outputs["Value"], final_col.inputs["B"])

    # Roughness: wet intertidal zone glossy/damp (0.34-0.48), dry lichened top matte (0.84-0.94)
    rough_map = nt.nodes.new("ShaderNodeMapRange")
    rough_map.clamp = True
    rough_map.inputs["From Min"].default_value = 0.0
    rough_map.inputs["From Max"].default_value = 1.0
    rough_map.inputs["To Min"].default_value = 0.36 + 0.14 * (1.0 - spec.wetness)
    rough_map.inputs["To Max"].default_value = 0.88
    nt.links.new(dry_fac.outputs["Result"], rough_map.inputs["Value"])

    nt.links.new(final_col.outputs["Result"], bsdf.inputs["Base Color"])
    nt.links.new(rough_map.outputs["Result"], bsdf.inputs["Roughness"])
    nt.links.new(nor_map.outputs["Normal"], bsdf.inputs["Normal"])
    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])
    return mat


def _import_glb_object(glb_path: Path, want_suffix: str | None = None) -> bpy.types.Object:
    """Import a GLB and return the matching mesh object (removing unwanted LODs)."""
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=str(glb_path))
    added = [o for o in bpy.data.objects if o not in before]
    chosen = None
    for o in added:
        if o.type == "MESH":
            if want_suffix is None or o.name.endswith(want_suffix):
                chosen = o
                break
    if chosen is None:
        for o in added:
            if o.type == "MESH":
                chosen = o
                break
    if chosen is None:
        raise RuntimeError(f"No mesh imported from {glb_path}")

    # Bake parent transforms into mesh and delete siblings/empties
    bpy.ops.object.select_all(action="DESELECT")
    chosen.select_set(True)
    bpy.context.view_layer.objects.active = chosen
    bpy.ops.object.parent_clear(type="CLEAR_KEEP_TRANSFORM")
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)

    for o in added:
        if o != chosen:
            bpy.data.objects.remove(o, do_unlink=True)
    return chosen


def _aim_camera(cam_obj: bpy.types.Object, eye: Vector, target: Vector, lens_mm: float = 48.0) -> None:
    cam_obj.location = eye
    direction = target - eye
    rot_quat = direction.to_track_quat("-Z", "Y")
    cam_obj.rotation_euler = rot_quat.to_euler()
    cam_obj.data.lens = lens_mm
    cam_obj.data.clip_start = 0.05
    cam_obj.data.clip_end = 500.0


def _build_shingle_shore_ground(shingle_dry_path: Path, shingle_wet_path: Path, with_water: bool = True) -> None:
    """Create a wide sloping northern coastal shingle beach (extending past horizon) + wind-rippled surf edge."""
    # Large undulating shingle ground plane extending far beyond camera frustum (no cut-off corners!)
    bpy.ops.mesh.primitive_grid_add(x_subdivisions=64, y_subdivisions=64, size=180.0, location=(0.0, 20.0, 0.0))
    ground = bpy.context.active_object
    ground.name = "NorthernShingleBeach"
    bm = bmesh.new()
    bm.from_mesh(ground.data)
    for v in bm.verts:
        # Gentle beach slope into water (-Y) and rising coastal shingle berm (+Y)
        if with_water:
            sea_slope = -0.055 * max(0.0, -v.co.y - 1.4)
            berm_rise = 0.045 * max(0.0, v.co.y - 4.5)
        else:
            sea_slope = 0.0
            berm_rise = 0.02 * max(0.0, v.co.y - 5.0)
        ripple = 0.03 * math.sin(v.co.x * 0.45) * math.cos(v.co.y * 0.55) * min(1.0, abs(v.co.y) * 0.25)
        v.co.z = sea_slope + berm_rise + ripple - 0.015
    for f in bm.faces:
        f.smooth = True
    bm.normal_update()
    bm.to_mesh(ground.data)
    bm.free()

    mat = bpy.data.materials.new("ShingleShoreMat")
    mat.use_nodes = True
    nt = mat.node_tree
    nt.nodes.clear()
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")

    tc = nt.nodes.new("ShaderNodeTexCoord")
    mp = nt.nodes.new("ShaderNodeMapping")
    mp.inputs["Scale"].default_value = (0.52, 0.52, 0.52)
    nt.links.new(tc.outputs["Object"], mp.inputs["Vector"])

    t_dry = nt.nodes.new("ShaderNodeTexImage")
    t_dry.image = _load_image_cached(shingle_dry_path, "sRGB")
    nt.links.new(mp.outputs["Vector"], t_dry.inputs["Vector"])

    t_wet = nt.nodes.new("ShaderNodeTexImage")
    t_wet.image = _load_image_cached(shingle_wet_path, "sRGB")
    nt.links.new(mp.outputs["Vector"], t_wet.inputs["Vector"])

    # Blend wet shingle toward foreground/water (-Y) and dry shingle up-beach (+Y)
    sep = nt.nodes.new("ShaderNodeSeparateXYZ")
    nt.links.new(tc.outputs["Object"], sep.inputs["Vector"])
    wet_mask = nt.nodes.new("ShaderNodeMapRange")
    wet_mask.clamp = True
    wet_mask.interpolation_type = "SMOOTHSTEP"
    wet_mask.inputs["From Min"].default_value = -2.4
    wet_mask.inputs["From Max"].default_value = 2.0
    wet_mask.inputs["To Min"].default_value = 0.0
    wet_mask.inputs["To Max"].default_value = 1.0
    nt.links.new(sep.outputs["Y"], wet_mask.inputs["Value"])

    mix = nt.nodes.new("ShaderNodeMix")
    mix.data_type = "RGBA"
    nt.links.new(wet_mask.outputs["Result"], mix.inputs["Factor"])
    nt.links.new(t_wet.outputs["Color"], mix.inputs["A"])
    nt.links.new(t_dry.outputs["Color"], mix.inputs["B"])

    rough = nt.nodes.new("ShaderNodeMapRange")
    rough.clamp = True
    rough.inputs["From Min"].default_value = 0.0
    rough.inputs["From Max"].default_value = 1.0
    rough.inputs["To Min"].default_value = 0.52
    rough.inputs["To Max"].default_value = 0.90
    nt.links.new(wet_mask.outputs["Result"], rough.inputs["Value"])

    bump = nt.nodes.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 0.42
    bump.inputs["Distance"].default_value = 0.035
    nt.links.new(mix.outputs["Result"], bump.inputs["Height"])

    nt.links.new(mix.outputs["Result"], bsdf.inputs["Base Color"])
    nt.links.new(rough.outputs["Result"], bsdf.inputs["Roughness"])
    nt.links.new(bump.outputs["Normal"], bsdf.inputs["Normal"])
    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])
    ground.data.materials.append(mat)

    if with_water:
        # Realistic wind-rippled northern coastal seawater lapping at the lower beach edge
        bpy.ops.mesh.primitive_plane_add(size=180.0, location=(0.0, -35.0, -0.05))
        water = bpy.context.active_object
        water.name = "CoastalWater"
        wmat = bpy.data.materials.new("NorthernSeaWater")
        wmat.use_nodes = True
        wnt = wmat.node_tree
        wbsdf = wnt.nodes.get("Principled BSDF")
        wbsdf.inputs["Base Color"].default_value = (0.03, 0.065, 0.075, 1.0)
        wbsdf.inputs["Roughness"].default_value = 0.16
        wbsdf.inputs["IOR"].default_value = 1.333

        wtc = wnt.nodes.new("ShaderNodeTexCoord")
        # Dual-scale anisotropic wind swell + fine capillary chop (no flat plastic mirror!)
        wmap1 = wnt.nodes.new("ShaderNodeMapping")
        wmap1.inputs["Scale"].default_value = (1.6, 4.2, 1.0)
        wnt.links.new(wtc.outputs["Object"], wmap1.inputs["Vector"])
        wn1 = wnt.nodes.new("ShaderNodeTexNoise")
        wn1.inputs["Scale"].default_value = 3.2
        wn1.inputs["Detail"].default_value = 6.0
        wn1.inputs["Roughness"].default_value = 0.58
        wnt.links.new(wmap1.outputs["Vector"], wn1.inputs["Vector"])

        wn2 = wnt.nodes.new("ShaderNodeTexNoise")
        wn2.inputs["Scale"].default_value = 18.0
        wn2.inputs["Detail"].default_value = 4.0
        wnt.links.new(wtc.outputs["Object"], wn2.inputs["Vector"])

        wmix = wnt.nodes.new("ShaderNodeMath")
        wmix.operation = "MULTIPLY_ADD"
        wmix.inputs[1].default_value = 0.35
        wnt.links.new(wn2.outputs["Fac"], wmix.inputs[0])
        wnt.links.new(wn1.outputs["Fac"], wmix.inputs[2])

        wb = wnt.nodes.new("ShaderNodeBump")
        wb.inputs["Strength"].default_value = 0.32
        wb.inputs["Distance"].default_value = 0.045
        wnt.links.new(wmix.outputs["Value"], wb.inputs["Height"])
        wnt.links.new(wb.outputs["Normal"], wbsdf.inputs["Normal"])
        water.data.materials.append(wmat)


def _add_human_scale_figure(location: Vector, height_m: float = 1.80) -> bpy.types.Object:
    """Build a clean 1.80 m stylized human scale reference silhouette standing on z = 0."""
    bm = bmesh.new()

    def add_part(scale: tuple[float, float, float], loc: tuple[float, float, float], segs: int = 16) -> None:
        m = bmesh.new()
        bmesh.ops.create_uvsphere(m, u_segments=segs, v_segments=10, radius=1.0)
        for v in m.verts:
            v.co = Vector((v.co.x * scale[0] + loc[0], v.co.y * scale[1] + loc[1], v.co.z * scale[2] + loc[2]))
        for f in m.faces:
            f.smooth = True
        vmap = {v.index: bm.verts.new(v.co) for v in m.verts}
        for f in m.faces:
            nf = bm.faces.new([vmap[v.index] for v in f.verts])
            nf.smooth = True
        m.free()

    # Proportions totaling exactly 1.80 m height (feet at z=0, crown of head at z=1.80)
    add_part((0.06, 0.09, 0.045), (-0.11, 0.02, 0.045))   # left foot
    add_part((0.06, 0.09, 0.045), (0.11, 0.02, 0.045))    # right foot
    add_part((0.075, 0.075, 0.42), (-0.10, 0.0, 0.46))    # left leg
    add_part((0.075, 0.075, 0.42), (0.10, 0.0, 0.46))     # right leg
    add_part((0.17, 0.11, 0.11), (0.0, 0.0, 0.90))        # pelvis
    add_part((0.20, 0.12, 0.27), (0.0, 0.0, 1.22))        # torso
    add_part((0.24, 0.10, 0.075), (0.0, 0.0, 1.44))       # shoulders
    add_part((0.055, 0.055, 0.32), (-0.25, 0.0, 1.15))    # left arm
    add_part((0.055, 0.055, 0.32), (0.25, 0.0, 1.15))     # right arm
    add_part((0.055, 0.055, 0.065), (0.0, 0.0, 1.54))     # neck
    add_part((0.095, 0.105, 0.115), (0.0, 0.0, 1.685))    # head (top = 1.800 m)

    # Normalize exact z in [0, height_m]
    zs = [v.co.z for v in bm.verts]
    z0, z1 = min(zs), max(zs)
    sc = height_m / max(z1 - z0, 1e-4)
    for v in bm.verts:
        v.co.z = (v.co.z - z0) * sc
        v.co.x *= sc
        v.co.y *= sc

    me = bpy.data.meshes.new("HumanScale180")
    bm.to_mesh(me)
    bm.free()
    obj = bpy.data.objects.new("HumanScale180", me)
    obj.location = location
    bpy.context.collection.objects.link(obj)

    mat = bpy.data.materials.new("ScaleFigureMat")
    mat.use_nodes = True
    bsdf = mat.node_tree.nodes.get("Principled BSDF")
    bsdf.inputs["Base Color"].default_value = (0.14, 0.17, 0.22, 1.0)
    bsdf.inputs["Roughness"].default_value = 0.65
    obj.data.materials.append(mat)
    return obj


def _get_font(size: int) -> ImageFont.FreeTypeFont | ImageFont.ImageFont:
    for path in (
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
    ):
        if Path(path).exists():
            return ImageFont.truetype(path, size)
    return ImageFont.load_default()


def render_detail_bake_sheet(
    raw_dir: Path,
    maps_dir: Path,
    out_jpg: Path,
    rock_lichen_path: Path,
    rock_tide_path: Path,
    samples: int = 16,
) -> None:
    """Render 6x3 proof sheet: [High-Poly 81,920 tris] vs [LOD0 <=6k NO Normal] vs [LOD0 <=6k WITH 1024 Normal + G16]."""
    cell_w, cell_h = 420, 280
    hdr_h = 48
    row_lbl_w = 0
    pad = 8
    cols = 3
    rows = len(ROCK_ORDER)
    sheet_w = cols * cell_w + (cols + 1) * pad + row_lbl_w
    sheet_h = hdr_h + rows * cell_h + (rows + 1) * pad

    sheet = Image.new("RGB", (sheet_w, sheet_h), (24, 27, 32))
    draw = ImageDraw.Draw(sheet)
    font_hdr = _get_font(14)
    font_sub = _get_font(12)

    col_titles = [
        "1. High-Poly Sculpt (81,920 tris, clay)",
        "2. LOD0 (<=6k tris) WITHOUT Normal Map",
        "3. LOD0 (<=6k tris) WITH 1024 Normal + G16",
    ]
    for ci, title in enumerate(col_titles):
        cx = pad + ci * (cell_w + pad) + cell_w // 2
        bbox = draw.textbbox((0, 0), title, font=font_hdr)
        tw = bbox[2] - bbox[0]
        draw.text((cx - tw // 2, 14), title, fill=(235, 240, 246), font=font_hdr)

    with tempfile.TemporaryDirectory(prefix="rock-detail-") as td:
        td_path = Path(td)
        for ri, name in enumerate(ROCK_ORDER):
            spec = ROCK_SPECS[name]
            hp_glb = raw_dir / f"{name}_highpoly.glb"
            lod_glb = raw_dir / f"{name}.glb"
            nor_path = maps_dir / f"{name}_normal.webp"
            ao_path = maps_dir / f"{name}_ao.webp"

            bpy.ops.wm.read_factory_settings(use_empty=True)
            _setup_cycles_render(cell_w, cell_h, samples=samples, seed=spec.seed)
            _setup_northern_sky(sun_elev_deg=26.0, sun_azim_deg=-52.0, overcast=0.25)

            # Subtle neutral plinth beneath rock for grounded contact shadow
            bpy.ops.mesh.primitive_plane_add(size=18.0, location=(0.0, 0.0, 0.0))
            floor = bpy.context.active_object
            fmat = bpy.data.materials.new("StudioFloor")
            fmat.use_nodes = True
            fbsdf = fmat.node_tree.nodes.get("Principled BSDF")
            fbsdf.inputs["Base Color"].default_value = (0.16, 0.17, 0.18, 1.0)
            fbsdf.inputs["Roughness"].default_value = 0.92
            floor.data.materials.append(fmat)

            hp_obj = _import_glb_object(hp_glb)
            lod0_obj = _import_glb_object(lod_glb, want_suffix="_LOD0")

            # Frame camera cleanly around LOD0 bounding box
            vcos = [lod0_obj.matrix_world @ v.co for v in lod0_obj.data.vertices]
            xmin = min(v.x for v in vcos)
            xmax = max(v.x for v in vcos)
            ymin = min(v.y for v in vcos)
            ymax = max(v.y for v in vcos)
            zmin = min(v.z for v in vcos)
            zmax = max(v.z for v in vcos)
            center = Vector((0.5 * (xmin + xmax), 0.5 * (ymin + ymax), 0.5 * (zmin + zmax)))
            radius = max(xmax - xmin, ymax - ymin, zmax - zmin) * 0.55

            cam_data = bpy.data.cameras.new("Cam")
            cam_obj = bpy.data.objects.new("Cam", cam_data)
            bpy.context.collection.objects.link(cam_obj)
            bpy.context.scene.camera = cam_obj
            eye = center + Vector((radius * 1.65, -radius * 2.15, radius * 0.95))
            _aim_camera(cam_obj, eye, center, lens_mm=52.0)

            clay_mat = _create_clay_material("DetailClay")
            g16_mat = _create_g16_baked_rock_material(
                spec=spec,
                normal_path=nor_path,
                ao_path=ao_path,
                rock_lichen_path=rock_lichen_path,
                rock_tide_path=rock_tide_path,
                rock_height_m=zmax - zmin,
                pure_baked_normal=True,
            )

            hp_tris = len(hp_obj.data.polygons)
            lod0_tris = len(lod0_obj.data.polygons)

            configs = [
                ("hp", hp_obj, lod0_obj, clay_mat, f"{name} | HP {hp_tris:,} tris"),
                ("lod_flat", lod0_obj, hp_obj, clay_mat, f"{name} | LOD0 {lod0_tris:,} tris (no normal)"),
                ("lod_baked", lod0_obj, hp_obj, g16_mat, f"{name} | LOD0 {lod0_tris:,} tris + 1024 normal + G16"),
            ]

            for ci, (tag, show_obj, hide_obj, mat, caption) in enumerate(configs):
                show_obj.hide_render = False
                hide_obj.hide_render = True
                show_obj.data.materials.clear()
                show_obj.data.materials.append(mat)

                out_png = td_path / f"{name}_{tag}.png"
                bpy.context.scene.render.filepath = str(out_png)
                bpy.ops.render.render(write_still=True)

                tile = Image.open(out_png).convert("RGB")
                tdraw = ImageDraw.Draw(tile)
                tdraw.rectangle([0, cell_h - 30, cell_w, cell_h], fill=(16, 18, 22))
                tdraw.text((10, cell_h - 24), caption, fill=(235, 240, 246), font=font_sub)

                px = pad + ci * (cell_w + pad)
                py = hdr_h + pad + ri * (cell_h + pad)
                sheet.paste(tile, (px, py))

    out_jpg.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(out_jpg, format="JPEG", quality=91, optimize=True)
    print(f"Wrote {out_jpg} ({out_jpg.stat().st_size / 1024:.1f} KB)")


def render_lineup_sheet(
    raw_dir: Path,
    maps_dir: Path,
    out_jpg: Path,
    rock_lichen_path: Path,
    rock_tide_path: Path,
    shingle_dry_path: Path,
    shingle_wet_path: Path,
    samples: int = 24,
) -> None:
    """Render all 6 normal-baked low-poly rocks side-by-side beside a 1.80 m human figure."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    w, h = 1600, 640
    _setup_cycles_render(w, h, samples=samples, seed=108)
    _setup_northern_sky(sun_elev_deg=24.0, sun_azim_deg=-42.0, overcast=0.25)
    _build_shingle_shore_ground(shingle_dry_path, shingle_wet_path, with_water=False)

    # Place 1.80 m figure on the far left and all 6 rocks cleanly spaced along X (centered near x=0)
    x_start = -9.6
    x_cursor = x_start
    _add_human_scale_figure(Vector((x_cursor, 0.0, 0.0)), height_m=1.80)
    x_cursor += 1.05

    placements = []
    for name in ROCK_ORDER:
        spec = ROCK_SPECS[name]
        lod0_obj = _import_glb_object(raw_dir / f"{name}.glb", want_suffix="_LOD0")
        vcos = [v.co for v in lod0_obj.data.vertices]
        rw = max(v.x for v in vcos) - min(v.x for v in vcos)
        rh = max(v.z for v in vcos) - min(v.z for v in vcos)
        lod0_obj.location = Vector((x_cursor + rw * 0.5, 0.0, 0.0))
        mat = _create_g16_baked_rock_material(
            spec=spec,
            normal_path=maps_dir / f"{name}_normal.webp",
            ao_path=maps_dir / f"{name}_ao.webp",
            rock_lichen_path=rock_lichen_path,
            rock_tide_path=rock_tide_path,
            rock_height_m=rh,
            pure_baked_normal=True,
        )
        lod0_obj.data.materials.clear()
        lod0_obj.data.materials.append(mat)
        placements.append((name, x_cursor + rw * 0.5, rw, rh, len(lod0_obj.data.polygons)))
        x_cursor += rw + 0.50

    x_end = x_cursor - 0.50
    total_span = x_end - (x_start - 0.35)
    x_mid = 0.5 * ((x_start - 0.35) + x_end)
    lens_mm = 36.0
    # 36 mm full-frame horizontal sensor width -> exact distance for full span + 1.8 m margin
    cam_dist = (total_span + 2.2) * (lens_mm / 36.0)

    cam_data = bpy.data.cameras.new("LineupCam")
    cam_obj = bpy.data.objects.new("LineupCam", cam_data)
    bpy.context.collection.objects.link(cam_obj)
    bpy.context.scene.camera = cam_obj
    _aim_camera(cam_obj, Vector((x_mid, -cam_dist, 2.75)), Vector((x_mid, 0.0, 0.90)), lens_mm=lens_mm)

    with tempfile.TemporaryDirectory(prefix="rock-lineup-") as td:
        tmp_png = Path(td) / "lineup.png"
        bpy.context.scene.render.filepath = str(tmp_png)
        bpy.ops.render.render(write_still=True)

        img = Image.open(tmp_png).convert("RGB")
        # Add clean 2-row bottom caption bar so zero text clips
        bar_h = 84
        out_img = Image.new("RGB", (w, h + bar_h), (20, 23, 28))
        out_img.paste(img, (0, 0))
        draw = ImageDraw.Draw(out_img)
        font_hdr = _get_font(18)
        font_sm = _get_font(14)
        draw.text(
            (18, h + 8),
            "Northern Coastal Rocks Lineup (LOD0 <=6k tris + 1024x1024 Baked OpenGL +Y Normal Maps + G16 Surfaces) beside 1.80 m Figure",
            fill=(235, 240, 246),
            font=font_hdr,
        )
        row1 = "   |   ".join(f"{n} ({rw:.2f}x{rh:.2f}m, {t:,}t)" for n, _, rw, rh, t in placements[:3])
        row2 = "   |   ".join(f"{n} ({rw:.2f}x{rh:.2f}m, {t:,}t)" for n, _, rw, rh, t in placements[3:])
        draw.text((18, h + 36), f"Left -> Right:  [1.80 m Figure]   |   {row1}", fill=(190, 204, 218), font=font_sm)
        draw.text((18, h + 58), f"Continued:      {row2}", fill=(190, 204, 218), font=font_sm)

        out_jpg.parent.mkdir(parents=True, exist_ok=True)
        out_img.save(out_jpg, format="JPEG", quality=91, optimize=True)
        print(f"Wrote {out_jpg} ({out_jpg.stat().st_size / 1024:.1f} KB)")


def render_vs_photo_sheet(
    raw_dir: Path,
    maps_dir: Path,
    out_jpg: Path,
    rock_lichen_path: Path,
    rock_tide_path: Path,
    shingle_dry_path: Path,
    shingle_wet_path: Path,
    shore_photo_path: Path,
    samples: int = 24,
) -> None:
    """Render our 6 normal-baked low-poly rocks on a northern shingle/tide shore directly beside
    real G16 rock_lichen, G16 rock_tide, and G17 r3-c-golden northern shore photos.
    """
    hero_w, hero_h = 1600, 640
    close_w, close_h = 560, 440

    with tempfile.TemporaryDirectory(prefix="rock-vs-photo-") as td:
        td_path = Path(td)

        # ---- 1) Wide coastal shore diorama with all 6 rocks arranged naturally ----
        bpy.ops.wm.read_factory_settings(use_empty=True)
        _setup_cycles_render(hero_w, hero_h, samples=samples, seed=2026)
        _setup_northern_sky(sun_elev_deg=17.0, sun_azim_deg=-62.0, overcast=0.30)
        _build_shingle_shore_ground(shingle_dry_path, shingle_wet_path, with_water=True)

        # Natural northern coastal composition: all 6 rocks visible in frame on wet/dry shingle
        layout = [
            ("shore_slab", (-3.15, -0.85, -0.02), 16.0),
            ("sea_boulder", (-0.85, -0.55, -0.02), -22.0),
            ("tidal_outcrop", (1.95, -0.10, -0.03), 10.0),
            ("split_talus", (-2.25, 1.55, -0.01), 34.0),
            ("skerry_crag", (0.55, 2.35, -0.02), -14.0),
            ("mossy_cobble_cluster", (3.55, 1.55, -0.01), -28.0),
        ]
        rock_objs = {}
        for name, loc, yaw_deg in layout:
            spec = ROCK_SPECS[name]
            obj = _import_glb_object(raw_dir / f"{name}.glb", want_suffix="_LOD0")
            vcos = [v.co for v in obj.data.vertices]
            rh = max(v.z for v in vcos) - min(v.z for v in vcos)
            obj.location = Vector(loc)
            obj.rotation_euler = Euler((0.0, 0.0, math.radians(yaw_deg)), "XYZ")
            mat = _create_g16_baked_rock_material(
                spec=spec,
                normal_path=maps_dir / f"{name}_normal.webp",
                ao_path=maps_dir / f"{name}_ao.webp",
                rock_lichen_path=rock_lichen_path,
                rock_tide_path=rock_tide_path,
                rock_height_m=rh,
                pure_baked_normal=True,
            )
            obj.data.materials.clear()
            obj.data.materials.append(mat)
            rock_objs[name] = obj

        cam_data = bpy.data.cameras.new("ShoreCam")
        cam_obj = bpy.data.objects.new("ShoreCam", cam_data)
        bpy.context.collection.objects.link(cam_obj)
        bpy.context.scene.camera = cam_obj
        _aim_camera(cam_obj, Vector((-3.6, -6.9, 2.05)), Vector((0.35, 0.65, 0.72)), lens_mm=32.0)

        hero_png = td_path / "shore_hero.png"
        bpy.context.scene.render.filepath = str(hero_png)
        bpy.ops.render.render(write_still=True)

        # ---- 2) Close-up surface & crack fidelity shot of sea_boulder + tidal_outcrop ----
        _setup_cycles_render(close_w, close_h, samples=samples, seed=2027)
        _aim_camera(cam_obj, Vector((0.45, -3.35, 1.30)), Vector((0.65, -0.20, 0.50)), lens_mm=46.0)
        close_png = td_path / "shore_closeup.png"
        bpy.context.scene.render.filepath = str(close_png)
        bpy.ops.render.render(write_still=True)

        # ---- 3) Assemble comparison board ----
        pad = 10
        hdr_h = 46
        bot_h = close_h
        total_w = hero_w
        total_h = hdr_h + hero_h + pad + bot_h + pad
        board = Image.new("RGB", (total_w, total_h), (20, 23, 28))
        draw = ImageDraw.Draw(board)
        font_hdr = _get_font(18)
        font_lbl = _get_font(14)

        draw.text(
            (16, 12),
            "Northern Coastal Rocks (LOD0 <=6k + 1024 Baked Normal Maps + G16 Surfaces) vs Real Northern Shore & G16 Reference Photos",
            fill=(238, 242, 247),
            font=font_hdr,
        )

        hero_im = Image.open(hero_png).convert("RGB")
        hdraw = ImageDraw.Draw(hero_im)
        badge_txt = "OUR 6 BAKED LOW-POLY ROCKS ON NORTHERN SHINGLE SHORE (Cycles CPU)"
        bb = hdraw.textbbox((0, 0), badge_txt, font=font_lbl)
        hdraw.rectangle([12, 12, 28 + (bb[2] - bb[0]), 42], fill=(16, 18, 22))
        hdraw.text((20, 18), badge_txt, fill=(240, 244, 248), font=font_lbl)
        board.paste(hero_im, (0, hdr_h))

        # Bottom row: [G17 Northern Shore Photo] | [G16 rock_lichen & rock_tide] | [Our Close-Up]
        by = hdr_h + hero_h + pad
        g17_w = 660
        g16_w = total_w - g17_w - close_w - 2 * pad

        # G17 real shore photo (center-crop to fit cleanly without distortion)
        g17_src = Image.open(shore_photo_path).convert("RGB")
        g17_scale = max(g17_w / g17_src.width, bot_h / g17_src.height)
        g17_rs = g17_src.resize((int(g17_src.width * g17_scale), int(g17_src.height * g17_scale)), Image.Resampling.LANCZOS)
        cx0 = (g17_rs.width - g17_w) // 2
        cy0 = (g17_rs.height - bot_h) // 2
        g17_crop = g17_rs.crop((cx0, cy0, cx0 + g17_w, cy0 + bot_h))
        gd = ImageDraw.Draw(g17_crop)
        gd.rectangle([0, bot_h - 32, g17_w, bot_h], fill=(16, 18, 22))
        gd.text((12, bot_h - 26), "REFERENCE PHOTO: Northern Shore (G17/r3-c-golden.jpg)", fill=(240, 244, 248), font=font_lbl)
        board.paste(g17_crop, (0, by))

        # G16 rock_lichen (top) & G16 rock_tide (bottom)
        half_h = (bot_h - pad) // 2
        for idx_g, (gpath, glbl) in enumerate([
            (rock_lichen_path, "G16/rock_lichen.jpg (Dry Top)"),
            (rock_tide_path, "G16/rock_tide.jpg (Wet Tide)"),
        ]):
            gs = Image.open(gpath).convert("RGB")
            sc = max(g16_w / gs.width, half_h / gs.height)
            gr = gs.resize((int(gs.width * sc), int(gs.height * sc)), Image.Resampling.LANCZOS)
            gx0 = (gr.width - g16_w) // 2
            gy0 = (gr.height - half_h) // 2
            gc = gr.crop((gx0, gy0, gx0 + g16_w, gy0 + half_h))
            gcd = ImageDraw.Draw(gc)
            gcd.rectangle([0, half_h - 28, g16_w, half_h], fill=(16, 18, 22))
            gcd.text((10, half_h - 23), glbl, fill=(240, 244, 248), font=font_lbl)
            board.paste(gc, (g17_w + pad, by + idx_g * (half_h + pad)))

        # Our close-up render
        close_im = Image.open(close_png).convert("RGB")
        cd = ImageDraw.Draw(close_im)
        cd.rectangle([0, bot_h - 32, close_w, bot_h], fill=(16, 18, 22))
        cd.text((12, bot_h - 26), "OUR CLOSE-UP: sea_boulder + tidal_outcrop (LOD0 + 1024 Normal)", fill=(240, 244, 248), font=font_lbl)
        board.paste(close_im, (g17_w + pad + g16_w + pad, by))

        out_jpg.parent.mkdir(parents=True, exist_ok=True)
        board.save(out_jpg, format="JPEG", quality=90, optimize=True)
        print(f"Wrote {out_jpg} ({out_jpg.stat().st_size / 1024:.1f} KB)")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--raw-dir",
        type=Path,
        default=Path(tempfile.gettempdir()) / "q3-rocks-raw",
        help="Directory holding raw LOD and *_highpoly.glb files (from make.py --save-highpoly).",
    )
    parser.add_argument("--maps-dir", type=Path, default=HERE / "maps")
    parser.add_argument("--out-dir", type=Path, default=HERE / "renders")
    parser.add_argument("--photos-root", type=Path, default=DEFAULT_PHOTOS_ROOT)
    parser.add_argument("--samples", type=int, default=32)
    parser.add_argument("--only", type=str, default="", help="Optional comma-separated: detail,lineup,vs_photo")
    args = parser.parse_args()

    wanted = {s.strip() for s in args.only.split(",") if s.strip()} if args.only else {"detail", "lineup", "vs_photo"}
    rock_lichen = _find_photo(args.photos_root, "G16/rock_lichen.jpg", "mossy_rock_diff.webp")
    rock_tide = _find_photo(args.photos_root, "G16/rock_tide.jpg", "seaside_rock_diff.webp")
    shingle_dry = _find_photo(args.photos_root, "G16/shingle_dry.jpg", "ganges_river_pebbles_diff.webp")
    shingle_wet = _find_photo(args.photos_root, "G16/shingle_wet.jpg", "dark_rock_02_diff.webp")
    shore_photo = _find_photo(args.photos_root, "G17/r3-c-golden.jpg", "seaside_rock_diff.webp")

    if "detail" in wanted:
        render_detail_bake_sheet(
            raw_dir=args.raw_dir,
            maps_dir=args.maps_dir,
            out_jpg=args.out_dir / "rocks_detail_bake.jpg",
            rock_lichen_path=rock_lichen,
            rock_tide_path=rock_tide,
            samples=max(10, args.samples),
        )
    if "lineup" in wanted:
        render_lineup_sheet(
            raw_dir=args.raw_dir,
            maps_dir=args.maps_dir,
            out_jpg=args.out_dir / "rocks_lineup.jpg",
            rock_lichen_path=rock_lichen,
            rock_tide_path=rock_tide,
            shingle_dry_path=shingle_dry,
            shingle_wet_path=shingle_wet,
            samples=args.samples,
        )
    if "vs_photo" in wanted:
        render_vs_photo_sheet(
            raw_dir=args.raw_dir,
            maps_dir=args.maps_dir,
            out_jpg=args.out_dir / "rocks_vs_photo.jpg",
            rock_lichen_path=rock_lichen,
            rock_tide_path=rock_tide,
            shingle_dry_path=shingle_dry,
            shingle_wet_path=shingle_wet,
            shore_photo_path=shore_photo,
            samples=args.samples + 6,
        )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
