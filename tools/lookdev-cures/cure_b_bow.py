"""Cure B: Bow-wave cellular spray plumes, feathered G16 foam apron & calibrated wet-oak hull."""
from __future__ import annotations

import math
import random
import sys
from pathlib import Path

import bpy
import bmesh
import mathutils
import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
import common  # noqa: E402

CURE_B_PARAMS = {
    "wet_oak_albedo_multiplier": 0.58,
    "wet_oak_albedo_range": [0.55, 0.65],
    "wet_oak_roughness": 0.20,
    "wet_oak_roughness_range": [0.18, 0.25],
    "dry_oak_roughness": 0.74,
    "wet_oak_coat_weight": 0.60,
    "wet_oak_coat_roughness": 0.08,
    "wet_band_height_m": 0.92,
    "before_soot_albedo_multiplier": 0.15,
    "foam_apron_width_m": 2.60,
    "foam_apron_alpha_gamma": 1.12,
    "spray_plume_layers": 4,
    "ocean_chop_bump_strength": 0.46,
}


def hull_half_beam(x: float, z: float) -> float:
    """Brig forward hull half-beam (x in [-9.0, 0.0], stem at x=0, z in [-1.0, 2.5])."""
    x_stem = 0.38 * max(z, -0.5)
    dx = x_stem - x
    if dx <= 0.0:
        return 0.0
    t = min(1.0, dx / 7.5)
    base_beam = 3.15 * (1.0 - (1.0 - t) ** 2.25)
    flare = 1.0 + 0.12 * max(0.0, z) * (1.0 - 0.65 * t)
    keel_taper = 0.82 + 0.18 * min(1.0, max(0.0, (z + 0.8) / 1.4))
    return max(0.0, base_beam * flare * keel_taper)


def sea_height(x: float, y: float, cured: bool) -> float:
    if not cured:
        return 0.025 * math.sin(0.85 * y + 0.22 * x)
    return (
        0.090 * math.sin(0.75 * x + 1.10 * y)
        + 0.050 * math.cos(1.65 * y - 1.20 * x)
        + 0.022 * math.sin(3.1 * x + 2.7 * y)
    )


def build_brig_bow(cured: bool) -> bpy.types.Object:
    mesh = bpy.data.meshes.new("BrigBowMesh")
    bm = bmesh.new()

    nx, nz = 68, 34
    z0, z1 = -0.95, 2.40
    x_aft = -9.2

    verts = []
    for k in range(nz + 1):
        z = z0 + (z1 - z0) * (k / nz)
        x_stem = 0.38 * max(z, -0.5)
        row = []
        for i in range(nx + 1):
            t = i / nx
            x = x_aft + (x_stem - x_aft) * t
            y = -hull_half_beam(x, z)
            strake_groove = -0.008 * math.exp(-(((z % 0.24) - 0.01) / 0.012) ** 2)
            row.append(bm.verts.new((x, y - strake_groove, z)))
        verts.append(row)

    bm.verts.ensure_lookup_table()
    uv_l = bm.loops.layers.uv.new("UVMap")
    for k in range(nz):
        for i in range(nx):
            f = bm.faces.new((verts[k][i], verts[k][i + 1], verts[k + 1][i + 1], verts[k + 1][i]))
            f.smooth = True
            for lp in f.loops:
                co = lp.vert.co
                lp[uv_l].uv = (co.x * 0.38, co.z * 0.62)

    bm.to_mesh(mesh)
    bm.free()

    hull = bpy.data.objects.new("BrigBow", mesh)
    bpy.context.scene.collection.objects.link(hull)
    hull.data.materials.append(make_hull_material(cured))

    dark_oak = make_simple_wood_mat("DarkOakTimber", (0.055, 0.042, 0.032), 0.62)
    ochre_trim = make_simple_wood_mat("OchreTrim", (0.31, 0.19, 0.085), 0.68)
    iron_mat = make_simple_wood_mat("ForgedIron", (0.04, 0.042, 0.045), 0.42, metallic=0.80)
    red_port = make_simple_wood_mat("GunportRed", (0.24, 0.048, 0.038), 0.65)

    # Stempost bar along raked cutwater
    stem_bm = bmesh.new()
    for k in range(18):
        za = z0 + (z1 - z0) * (k / 18)
        zb = z0 + (z1 - z0) * ((k + 1) / 18)
        xa = 0.38 * max(za, -0.5)
        xb = 0.38 * max(zb, -0.5)
        mat_s = (
            mathutils.Matrix.Translation(((xa + xb) * 0.5 + 0.06, -0.02, (za + zb) * 0.5))
            @ mathutils.Matrix.Rotation(math.atan2(xb - xa, zb - za), 4, "Y")
            @ mathutils.Matrix.Diagonal((0.24, 0.22, (zb - za) * 1.05, 1.0))
        )
        bmesh.ops.create_cube(stem_bm, size=1.0, matrix=mat_s)
    sm = bpy.data.meshes.new("StemPost")
    stem_bm.to_mesh(sm)
    stem_bm.free()
    stem_obj = bpy.data.objects.new("StemPost", sm)
    bpy.context.scene.collection.objects.link(stem_obj)
    stem_obj.data.materials.append(dark_oak)

    for z_rail, mat_r, thick in [(2.38, dark_oak, 0.11), (1.78, ochre_trim, 0.08), (1.22, dark_oak, 0.09)]:
        pts = []
        for i in range(28):
            t = i / 27
            x_s = 0.38 * max(z_rail, -0.5) + 0.08
            x = x_aft + (x_s - x_aft) * t
            y = -hull_half_beam(x, z_rail) - 0.04
            pts.append((x, y, z_rail + (0.22 * t * t if z_rail > 1.5 else 0.0)))
        curve_data = bpy.data.curves.new(f"Rail_{z_rail}", type="CURVE")
        curve_data.dimensions = "3D"
        curve_data.bevel_depth = thick
        curve_data.bevel_resolution = 2
        sp = curve_data.splines.new("POLY")
        sp.points.add(len(pts) - 1)
        for idx, p in enumerate(pts):
            sp.points[idx].co = (p[0], p[1], p[2], 1.0)
        robj = bpy.data.objects.new(f"Rail_{z_rail}", curve_data)
        bpy.context.scene.collection.objects.link(robj)
        robj.data.materials.append(mat_r)

    # Bow gunport frame at x=-5.6, z=1.68
    gx, gz = -5.6, 1.68
    gy = -hull_half_beam(gx, gz) - 0.03
    bpy.ops.mesh.primitive_cube_add(size=1.0, location=(gx, gy, gz))
    gp = bpy.context.active_object
    gp.scale = (0.64, 0.16, 0.56)
    gp.data.materials.append(red_port)

    # Bower anchor hanging along bow shoulder
    ax = -2.65
    ay = -hull_half_beam(ax, 1.20) - 0.14
    bpy.ops.mesh.primitive_cylinder_add(vertices=12, radius=0.045, depth=1.35, location=(ax, ay, 1.38))
    shank = bpy.context.active_object
    shank.rotation_euler = (0.08, -0.14, 0.0)
    shank.data.materials.append(iron_mat)
    arm_c = bpy.data.curves.new("AnchorArms", type="CURVE")
    arm_c.dimensions = "3D"
    arm_c.bevel_depth = 0.045
    sp = arm_c.splines.new("POLY")
    arm_pts = [
        (ax - 0.52, ay - 0.02, 0.98),
        (ax - 0.28, ay - 0.03, 0.78),
        (ax, ay - 0.03, 0.71),
        (ax + 0.28, ay - 0.03, 0.79),
        (ax + 0.50, ay - 0.02, 1.00),
    ]
    sp.points.add(len(arm_pts) - 1)
    for idx, p in enumerate(arm_pts):
        sp.points[idx].co = (p[0], p[1], p[2], 1.0)
    aobj = bpy.data.objects.new("AnchorArms", arm_c)
    bpy.context.scene.collection.objects.link(aobj)
    aobj.data.materials.append(iron_mat)
    return hull


def make_simple_wood_mat(name: str, rgb: tuple[float, float, float], rough: float, metallic: float = 0.0) -> bpy.types.Material:
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    bsdf = mat.node_tree.nodes["Principled BSDF"]
    bsdf.inputs["Base Color"].default_value = (*rgb, 1.0)
    bsdf.inputs["Roughness"].default_value = rough
    bsdf.inputs["Metallic"].default_value = metallic
    return mat


def make_hull_material(cured: bool) -> bpy.types.Material:
    """Weathered ochre upper planking + weathered oak lower hull: Before (0.15 soot) vs After (0.58 glossy oak)."""
    mat = bpy.data.materials.new(f"HullMat_{'after' if cured else 'before'}")
    mat.use_nodes = True
    nt = mat.node_tree
    nt.nodes.clear()

    out = nt.nodes.new("ShaderNodeOutputMaterial")
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])

    tc = nt.nodes.new("ShaderNodeTexCoord")
    sep = nt.nodes.new("ShaderNodeSeparateXYZ")
    nt.links.new(tc.outputs["Object"], sep.inputs["Vector"])

    mp_grain = nt.nodes.new("ShaderNodeMapping")
    mp_grain.inputs["Scale"].default_value = (1.6, 1.6, 14.0)
    nt.links.new(tc.outputs["Object"], mp_grain.inputs["Vector"])

    grain = nt.nodes.new("ShaderNodeTexNoise")
    grain.inputs["Scale"].default_value = 3.2
    grain.inputs["Detail"].default_value = 8.0
    grain.inputs["Roughness"].default_value = 0.65
    nt.links.new(mp_grain.outputs["Vector"], grain.inputs["Vector"])

    band = nt.nodes.new("ShaderNodeMapRange")
    band.clamp = True
    band.inputs["From Min"].default_value = 1.20
    band.inputs["From Max"].default_value = 1.26
    nt.links.new(sep.outputs["Z"], band.inputs["Value"])

    # Weathered brown-tarred oak lower hull (mid-dark warm oak so 0.15 soot vs 0.58 wet oak reads clearly!)
    low_ramp = nt.nodes.new("ShaderNodeValToRGB")
    low_ramp.color_ramp.elements[0].position = 0.25
    low_ramp.color_ramp.elements[0].color = (0.095, 0.068, 0.044, 1.0)
    low_ramp.color_ramp.elements[1].position = 0.78
    low_ramp.color_ramp.elements[1].color = (0.195, 0.138, 0.088, 1.0)
    nt.links.new(grain.outputs["Fac"], low_ramp.inputs["Fac"])

    hi_ramp = nt.nodes.new("ShaderNodeValToRGB")
    hi_ramp.color_ramp.elements[0].position = 0.28
    hi_ramp.color_ramp.elements[0].color = (0.28, 0.175, 0.082, 1.0)
    hi_ramp.color_ramp.elements[1].position = 0.76
    hi_ramp.color_ramp.elements[1].color = (0.44, 0.285, 0.138, 1.0)
    nt.links.new(grain.outputs["Fac"], hi_ramp.inputs["Fac"])

    dry_hull = nt.nodes.new("ShaderNodeMix")
    dry_hull.data_type = "RGBA"
    nt.links.new(band.outputs["Result"], dry_hull.inputs["Factor"])
    nt.links.new(low_ramp.outputs["Color"], dry_hull.inputs["A"])
    nt.links.new(hi_ramp.outputs["Color"], dry_hull.inputs["B"])

    splash_n = nt.nodes.new("ShaderNodeTexNoise")
    splash_n.inputs["Scale"].default_value = 1.05
    splash_n.inputs["Detail"].default_value = 4.0
    nt.links.new(tc.outputs["Object"], splash_n.inputs["Vector"])

    n_off = nt.nodes.new("ShaderNodeMath")
    n_off.operation = "MULTIPLY"
    n_off.inputs[1].default_value = 0.36
    nt.links.new(splash_n.outputs["Fac"], n_off.inputs[0])

    z_noisy = nt.nodes.new("ShaderNodeMath")
    z_noisy.operation = "SUBTRACT"
    nt.links.new(sep.outputs["Z"], z_noisy.inputs[0])
    nt.links.new(n_off.outputs["Value"], z_noisy.inputs[1])

    wet_zone = nt.nodes.new("ShaderNodeMapRange")
    wet_zone.interpolation_type = "SMOOTHSTEP"
    wet_zone.clamp = True
    wet_zone.inputs["From Min"].default_value = 0.05
    wet_zone.inputs["From Max"].default_value = CURE_B_PARAMS["wet_band_height_m"]
    wet_zone.inputs["To Min"].default_value = 1.0
    wet_zone.inputs["To Max"].default_value = 0.0
    nt.links.new(z_noisy.outputs["Value"], wet_zone.inputs["Value"])

    wet_mult = CURE_B_PARAMS["wet_oak_albedo_multiplier"] if cured else CURE_B_PARAMS["before_soot_albedo_multiplier"]
    wet_tint = nt.nodes.new("ShaderNodeMix")
    wet_tint.data_type = "RGBA"
    wet_tint.blend_type = "MULTIPLY"
    wet_tint.inputs["Factor"].default_value = 1.0
    wet_tint.inputs["B"].default_value = (wet_mult, wet_mult, wet_mult, 1.0)
    nt.links.new(dry_hull.outputs["Result"], wet_tint.inputs["A"])

    final_col = nt.nodes.new("ShaderNodeMix")
    final_col.data_type = "RGBA"
    nt.links.new(wet_zone.outputs["Result"], final_col.inputs["Factor"])
    nt.links.new(dry_hull.outputs["Result"], final_col.inputs["A"])
    nt.links.new(wet_tint.outputs["Result"], final_col.inputs["B"])
    nt.links.new(final_col.outputs["Result"], bsdf.inputs["Base Color"])

    rough_map = nt.nodes.new("ShaderNodeMapRange")
    rough_map.clamp = True
    rough_map.inputs["To Min"].default_value = CURE_B_PARAMS["dry_oak_roughness"]
    rough_map.inputs["To Max"].default_value = CURE_B_PARAMS["wet_oak_roughness"] if cured else 0.58
    nt.links.new(wet_zone.outputs["Result"], rough_map.inputs["Value"])
    nt.links.new(rough_map.outputs["Result"], bsdf.inputs["Roughness"])

    if cured:
        coat_mul = nt.nodes.new("ShaderNodeMath")
        coat_mul.operation = "MULTIPLY"
        coat_mul.inputs[1].default_value = CURE_B_PARAMS["wet_oak_coat_weight"]
        nt.links.new(wet_zone.outputs["Result"], coat_mul.inputs[0])
        nt.links.new(coat_mul.outputs["Value"], bsdf.inputs["Coat Weight"])
        bsdf.inputs["Coat Roughness"].default_value = CURE_B_PARAMS["wet_oak_coat_roughness"]
        bsdf.inputs["Coat IOR"].default_value = 1.333

    bump = nt.nodes.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 0.30
    bump.inputs["Distance"].default_value = 0.015
    nt.links.new(grain.outputs["Fac"], bump.inputs["Height"])
    nt.links.new(bump.outputs["Normal"], bsdf.inputs["Normal"])
    return mat


def build_before_comb_ribbon() -> None:
    """Reproduce L8b's comb-streaked striped ribbon sheet with razor-flat horizontal waterline cutoff."""
    mesh = bpy.data.meshes.new("BeforeCombRibbon")
    bm = bmesh.new()
    nx, nz = 64, 10
    verts = []
    for k in range(nz + 1):
        v_t = k / nz
        row = []
        for i in range(nx + 1):
            u_t = i / nx
            x = -8.2 + 8.55 * u_t
            crest = (0.14 + 0.42 * math.exp(-((x + 1.4) / 2.4) ** 2)) * (0.78 + 0.22 * math.sin(3.4 * x))
            z = 0.005 + crest * v_t
            y = -hull_half_beam(min(x, 0.0), z) - 0.10 - 0.14 * (1.0 - v_t)
            row.append(bm.verts.new((x, y, z)))
        verts.append(row)
    bm.verts.ensure_lookup_table()
    for k in range(nz):
        for i in range(nx):
            f = bm.faces.new((verts[k][i], verts[k][i + 1], verts[k + 1][i + 1], verts[k + 1][i]))
            f.smooth = True
    bm.to_mesh(mesh)
    bm.free()

    obj = bpy.data.objects.new("BeforeCombRibbon", mesh)
    bpy.context.scene.collection.objects.link(obj)

    mat = bpy.data.materials.new("BeforeCombFoamMat")
    mat.use_nodes = True
    nt = mat.node_tree
    nt.nodes.clear()
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])

    tc = nt.nodes.new("ShaderNodeTexCoord")
    mp = nt.nodes.new("ShaderNodeMapping")
    mp.inputs["Rotation"].default_value = (0.0, 0.65, 0.0)
    mp.inputs["Scale"].default_value = (1.6, 1.0, 1.0)
    nt.links.new(tc.outputs["Object"], mp.inputs["Vector"])

    wave = nt.nodes.new("ShaderNodeTexWave")
    wave.wave_type = "BANDS"
    wave.inputs["Scale"].default_value = 2.8
    wave.inputs["Distortion"].default_value = 1.6
    nt.links.new(mp.outputs["Vector"], wave.inputs["Vector"])

    ramp = nt.nodes.new("ShaderNodeValToRGB")
    ramp.color_ramp.elements[0].position = 0.24
    ramp.color_ramp.elements[0].color = (0.04, 0.04, 0.04, 1.0)
    ramp.color_ramp.elements[1].position = 0.50
    ramp.color_ramp.elements[1].color = (0.94, 0.94, 0.94, 1.0)
    nt.links.new(wave.outputs["Fac"], ramp.inputs["Fac"])

    nt.links.new(ramp.outputs["Color"], bsdf.inputs["Base Color"])
    bsdf.inputs["Roughness"].default_value = 0.55
    nt.links.new(ramp.outputs["Color"], bsdf.inputs["Alpha"])
    obj.data.materials.append(mat)


def make_foam_lace_material(name: str, env_attr: str, gamma: float, boost: float = 1.15) -> bpy.types.Material:
    """Photographic frothy foam shader driven by G16 foam_lace.jpg + soft envelope attribute."""
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    nt = mat.node_tree
    nt.nodes.clear()

    out = nt.nodes.new("ShaderNodeOutputMaterial")
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])

    tc = nt.nodes.new("ShaderNodeTexCoord")
    fimg = nt.nodes.new("ShaderNodeTexImage")
    fimg.image = common.load_image_cached(common.G16_DIR / "foam_lace.jpg", "Non-Color")
    nt.links.new(tc.outputs["UV"], fimg.inputs["Vector"])

    fpwr = nt.nodes.new("ShaderNodeMath")
    fpwr.operation = "POWER"
    fpwr.inputs[1].default_value = gamma
    nt.links.new(fimg.outputs["Color"], fpwr.inputs[0])

    fboost = nt.nodes.new("ShaderNodeMath")
    fboost.operation = "MULTIPLY"
    fboost.use_clamp = True
    fboost.inputs[1].default_value = boost
    nt.links.new(fpwr.outputs["Value"], fboost.inputs[0])

    attr = nt.nodes.new("ShaderNodeAttribute")
    attr.attribute_name = env_attr

    # Macro organic breakup noise so no sheet edge looks uniform
    bnoise = nt.nodes.new("ShaderNodeTexNoise")
    bnoise.inputs["Scale"].default_value = 1.4
    bnoise.inputs["Detail"].default_value = 5.0
    nt.links.new(tc.outputs["Object"], bnoise.inputs["Vector"])

    bramp = nt.nodes.new("ShaderNodeMapRange")
    bramp.clamp = True
    bramp.inputs["From Min"].default_value = 0.22
    bramp.inputs["From Max"].default_value = 0.72
    bramp.inputs["To Min"].default_value = 0.20
    bramp.inputs["To Max"].default_value = 1.0
    nt.links.new(bnoise.outputs["Fac"], bramp.inputs["Value"])

    m1 = nt.nodes.new("ShaderNodeMath")
    m1.operation = "MULTIPLY"
    nt.links.new(fboost.outputs["Value"], m1.inputs[0])
    nt.links.new(attr.outputs["Fac"], m1.inputs[1])

    m2 = nt.nodes.new("ShaderNodeMath")
    m2.operation = "MULTIPLY"
    m2.use_clamp = True
    nt.links.new(m1.outputs["Value"], m2.inputs[0])
    nt.links.new(bramp.outputs["Result"], m2.inputs[1])

    bsdf.inputs["Base Color"].default_value = (0.96, 0.97, 0.95, 1.0)
    bsdf.inputs["Roughness"].default_value = 0.38
    bsdf.inputs["Subsurface Weight"].default_value = 0.35
    nt.links.new(m2.outputs["Value"], bsdf.inputs["Alpha"])

    bump = nt.nodes.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 0.42
    bump.inputs["Distance"].default_value = 0.02
    nt.links.new(fimg.outputs["Color"], bump.inputs["Height"])
    nt.links.new(bump.outputs["Normal"], bsdf.inputs["Normal"])
    return mat


def build_after_cellular_spray_and_apron() -> None:
    """Cure B: Layered frothy G16 foam-lace spray plumes + surface wake apron riding strictly above waves."""
    # 1. Four staggered frothy spray-plume layers arching outward from stem & bow shoulder (like Plate 9/1)
    spray_mat = make_foam_lace_material("BowSprayPlumeMat", "plume_env", gamma=0.76, boost=2.15)
    rng = random.Random(77)

    for layer in range(CURE_B_PARAMS["spray_plume_layers"]):
        mesh = bpy.data.meshes.new(f"SprayPlume_{layer}")
        bm = bmesh.new()
        nx, nz = 56, 12
        y_off = 0.06 + layer * 0.16
        h_scale = 1.0 - layer * 0.17
        phase = layer * 1.9
        verts = []
        for k in range(nz + 1):
            v_t = k / nz
            row = []
            for i in range(nx + 1):
                u_t = i / nx
                x = -7.8 + 8.35 * u_t
                bow_arch = math.exp(-((x + 1.15) / 2.35) ** 2) * 0.64 + 0.14 * math.exp(-((x + 4.8) / 3.2) ** 2)
                turb = 0.72 + 0.28 * math.sin(2.9 * x + phase) * math.cos(5.3 * x - phase * 0.7)
                crest_h = bow_arch * turb * h_scale
                y_hull = -hull_half_beam(min(x, 0.0), 0.15)
                curl_out = y_off + 0.42 * (v_t ** 1.35) * (0.4 + 0.6 * bow_arch)
                y = y_hull - curl_out
                z_base = sea_height(x, y, cured=True) - 0.02
                z = z_base + crest_h * v_t
                row.append(bm.verts.new((x, y, z)))
            verts.append(row)
        bm.verts.ensure_lookup_table()
        uv_l = bm.loops.layers.uv.new("UVMap")
        env_l = bm.loops.layers.float.new("plume_env")
        for k in range(nz):
            for i in range(nx):
                f = bm.faces.new((verts[k][i], verts[k][i + 1], verts[k + 1][i + 1], verts[k + 1][i]))
                f.smooth = True
                for lp in f.loops:
                    co = lp.vert.co
                    lp[uv_l].uv = (co.x * 0.75 + phase * 0.25, co.z * 1.65 + phase * 0.13)
                    bow_f = min(1.0, max(0.0, (0.52 - co.x) / 0.55))
                    aft_f = min(1.0, max(0.0, (co.x + 7.8) / 2.2))
                    z_rel = max(0.0, co.z - sea_height(co.x, co.y, cured=True))
                    top_f = max(0.0, 1.0 - (z_rel / max(0.32 * h_scale + 0.36, 0.2)))
                    lp[env_l] = bow_f * aft_f * (top_f ** 0.65)
        bm.to_mesh(mesh)
        bm.free()
        obj = bpy.data.objects.new(f"SprayPlume_{layer}", mesh)
        bpy.context.scene.collection.objects.link(obj)
        obj.data.materials.append(spray_mat)

    # 2. Feathered lacy surface foam apron riding strictly ABOVE sea_height(x, y) spreading 2.6m beamward
    apron_mat = make_foam_lace_material("BowFoamApronMat", "apron_env", gamma=0.86, boost=1.95)
    amesh = bpy.data.meshes.new("BowFoamApron")
    abm = bmesh.new()
    nx, ny = 72, 34
    verts = []
    for j in range(ny + 1):
        v_t = j / ny
        row = []
        for i in range(nx + 1):
            u_t = i / nx
            x = -9.6 + 10.35 * u_t
            aft_frac = max(0.0, (-x + 0.55) / 10.15)
            width = 0.68 + (CURE_B_PARAMS["foam_apron_width_m"] - 0.68) * (aft_frac ** 0.70)
            y_hull = -hull_half_beam(min(x, 0.0), 0.0)
            y = y_hull + 0.08 - width * v_t
            z = sea_height(x, y, cured=True) + 0.018 + 0.035 * ((1.0 - v_t) ** 2.2)
            row.append(abm.verts.new((x, y, z)))
        verts.append(row)
    abm.verts.ensure_lookup_table()
    uv_l = abm.loops.layers.uv.new("UVMap")
    env_l = abm.loops.layers.float.new("apron_env")
    for j in range(ny):
        for i in range(nx):
            f = abm.faces.new((verts[j][i], verts[j][i + 1], verts[j + 1][i + 1], verts[j + 1][i]))
            f.smooth = True
            for lp in f.loops:
                co = lp.vert.co
                lp[uv_l].uv = (co.x * 0.52, co.y * 0.52)
                aft_frac = max(0.0, (-co.x + 0.55) / 10.15)
                width = 0.68 + (CURE_B_PARAMS["foam_apron_width_m"] - 0.68) * (aft_frac ** 0.70)
                y_hull = -hull_half_beam(min(co.x, 0.0), 0.0)
                dist_out = max(0.0, (y_hull - co.y) / max(width, 0.25))
                bow_taper = min(1.0, max(0.0, (0.72 - co.x) / 0.85))
                lp[env_l] = bow_taper * ((1.0 - min(1.0, dist_out)) ** 1.35)
    abm.to_mesh(amesh)
    abm.free()
    aobj = bpy.data.objects.new("BowFoamApron", amesh)
    bpy.context.scene.collection.objects.link(aobj)
    aobj.data.materials.append(apron_mat)


def build_sea_plane(cured: bool) -> bpy.types.Object:
    mesh = bpy.data.meshes.new("SeaPlane")
    bm = bmesh.new()
    nx, ny = 84, 84
    x0, x1 = -32.0, 26.0
    y0, y1 = -32.0, 28.0
    verts = []
    for j in range(ny + 1):
        y = y0 + (y1 - y0) * (j / ny)
        row = []
        for i in range(nx + 1):
            x = x0 + (x1 - x0) * (i / nx)
            row.append(bm.verts.new((x, y, sea_height(x, y, cured))))
        verts.append(row)
    bm.verts.ensure_lookup_table()
    for j in range(ny):
        for i in range(nx):
            f = bm.faces.new((verts[j][i], verts[j][i + 1], verts[j + 1][i + 1], verts[j + 1][i]))
            f.smooth = True
    bm.to_mesh(mesh)
    bm.free()

    obj = bpy.data.objects.new("SeaPlane", mesh)
    bpy.context.scene.collection.objects.link(obj)

    mat = bpy.data.materials.new(f"SeaMat_{'after' if cured else 'before'}")
    mat.use_nodes = True
    nt = mat.node_tree
    nt.nodes.clear()
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])

    bsdf.inputs["Base Color"].default_value = (0.015, 0.044, 0.052, 1.0) if cured else (0.045, 0.075, 0.088, 1.0)
    bsdf.inputs["Roughness"].default_value = 0.07 if cured else 0.24
    bsdf.inputs["IOR"].default_value = 1.333

    tc = nt.nodes.new("ShaderNodeTexCoord")
    n1 = nt.nodes.new("ShaderNodeTexNoise")
    n1.inputs["Scale"].default_value = 2.8 if cured else 0.70
    n1.inputs["Detail"].default_value = 10.0 if cured else 2.0
    n1.inputs["Roughness"].default_value = 0.66 if cured else 0.45
    nt.links.new(tc.outputs["Object"], n1.inputs["Vector"])

    bump = nt.nodes.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = CURE_B_PARAMS["ocean_chop_bump_strength"] if cured else 0.10
    bump.inputs["Distance"].default_value = 0.06
    nt.links.new(n1.outputs["Fac"], bump.inputs["Height"])
    nt.links.new(bump.outputs["Normal"], bsdf.inputs["Normal"])
    obj.data.materials.append(mat)
    return obj


def render_bow_panel(cured: bool, lighting: str, tag: str) -> Image.Image:
    scene = common.reset_cycles_scene(width=460, height=276, samples=12)
    if lighting == "overcast":
        common.setup_world_sky(scene, mode="overcast")
        common.add_sun_lamp("OvercastFill", (52.0, 0.0, 28.0), energy=0.75, color=(0.88, 0.91, 0.96), angle_deg=35.0)
        scene.view_settings.exposure = -0.10
    else:
        common.setup_world_sky(scene, mode="golden", strength=1.15)
        # Front-right raking golden sunlight illuminating starboard hull planking, wet oak sheen & white spray
        common.add_sun_lamp("GoldenSun", (74.0, 0.0, 32.0), energy=4.8, color=(1.0, 0.78, 0.48), angle_deg=1.4)
        scene.view_settings.exposure = -0.15

    build_brig_bow(cured)
    build_sea_plane(cured)
    if cured:
        build_after_cellular_spray_and_apron()
    else:
        build_before_comb_ribbon()

    common.add_camera(
        "BowCam",
        location=(-2.85, -13.0, 1.52),
        target=(-2.85, -0.50, 0.78),
        lens=42.0,
    )
    return common.render_to_pil(scene, f"bow_{tag}")


def measure_bow_metrics(before_im: Image.Image, after_im: Image.Image) -> dict:
    b = np.asarray(before_im, dtype=np.float32) / 255.0
    a = np.asarray(after_im, dtype=np.float32) / 255.0
    h, w = b.shape[:2]
    bl = 0.2126 * b[..., 0] + 0.7152 * b[..., 1] + 0.0722 * b[..., 2]
    al = 0.2126 * a[..., 0] + 0.7152 * a[..., 1] + 0.0722 * a[..., 2]

    def sl(y0, y1, x0, x1):
        return slice(int(h * y0), int(h * y1)), slice(int(w * x0), int(w * x1))

    wl_b = bl[sl(0.55, 0.75, 0.16, 0.86)]
    wl_a = al[sl(0.55, 0.75, 0.16, 0.86)]
    cutoff_grad_b = float(np.max(np.abs(np.diff(np.mean(wl_b, axis=1)))))
    cutoff_grad_a = float(np.max(np.abs(np.diff(np.mean(wl_a, axis=1)))))

    # Strictly below the ribbon cutoff (offshore water apron band y=0.71..0.92)
    fg_b = bl[sl(0.71, 0.92, 0.08, 0.78)]
    fg_a = al[sl(0.71, 0.92, 0.08, 0.78)]
    fg_foam_b = float(np.mean(fg_b > 0.28))
    fg_foam_a = float(np.mean(fg_a > 0.28))

    hull_wet_b = float(np.mean(bl[sl(0.45, 0.59, 0.24, 0.74)]))
    hull_wet_a = float(np.mean(al[sl(0.45, 0.59, 0.24, 0.74)]))

    chop_b = float(np.std(np.diff(bl[sl(0.72, 0.98, 0.06, 0.94)], axis=1)))
    chop_a = float(np.std(np.diff(al[sl(0.72, 0.98, 0.06, 0.94)], axis=1)))

    return {
        "parameters": CURE_B_PARAMS,
        "before_waterline_cutoff_grad": round(cutoff_grad_b, 5),
        "after_waterline_cutoff_grad": round(cutoff_grad_a, 5),
        "before_fg_foam_apron_cov": round(fg_foam_b, 4),
        "after_fg_foam_apron_cov": round(fg_foam_a, 4),
        "before_wet_hull_luma": round(hull_wet_b, 4),
        "after_wet_hull_luma": round(hull_wet_a, 4),
        "before_ocean_chop_detail": round(chop_b, 5),
        "after_ocean_chop_detail": round(chop_a, 5),
    }


def crop_plate_bow(path: Path) -> Image.Image:
    im = Image.open(path).convert("RGB")
    w, h = im.size
    return im.crop((int(w * 0.45), int(h * 0.64), int(w * 0.78), int(h * 0.96))).resize((460, 276), Image.Resampling.LANCZOS)


def main() -> None:
    common.ensure_dirs()
    b_over = render_bow_panel(cured=False, lighting="overcast", tag="before_overcast")
    a_over = render_bow_panel(cured=True, lighting="overcast", tag="after_overcast")
    b_gold = render_bow_panel(cured=False, lighting="golden", tag="before_golden")
    a_gold = render_bow_panel(cured=True, lighting="golden", tag="after_golden")

    p9 = crop_plate_bow(common.PLATES_DIR / "plate_09_overcast_drizzle.jpg")
    p1 = crop_plate_bow(common.PLATES_DIR / "plate_01_golden_godrays.jpg")

    grid = common.make_grid(
        [
            [
                common.label_panel(b_over, "BEFORE (Overcast): Comb ribbon + 0.15 soot"),
                common.label_panel(a_over, "AFTER (Cure B): Foam plumes + 0.58 oak"),
                common.label_panel(p9, "TARGET PLATE 9 (Overcast bow)"),
            ],
            [
                common.label_panel(b_gold, "BEFORE (Golden): Comb ribbon + soot smudge"),
                common.label_panel(a_gold, "AFTER (Cure B Golden): Apron + 0.20 sheen"),
                common.label_panel(p1, "TARGET PLATE 1 (Golden bow)"),
            ],
        ]
    )
    out_jpg = common.RENDERS_DIR / "cure_b_bow.jpg"
    grid.save(out_jpg, quality=88, optimize=True)

    metrics = measure_bow_metrics(b_gold, a_gold)
    common.update_metrics("cure_b_bow", metrics)
    print("Cure B saved:", out_jpg, metrics)


if __name__ == "__main__":
    main()
