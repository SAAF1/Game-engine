"""Cure A: Shoreline wet-shingle swash darkening, sky-film roughness, G16 lacy surf foam & G18 kelp wrack."""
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

CURE_A_PARAMS = {
    "swash_width_m": 1.40,
    "wet_albedo_multiplier": 0.42,
    "wet_roughness": 0.14,
    "dry_roughness": 0.78,
    "wet_coat_weight": 0.85,
    "wet_coat_roughness": 0.06,
    "wet_coat_ior": 1.333,
    "foam_alpha_gamma": 1.35,
    "foam_inner_fade_m": [0.00, 0.28],
    "foam_outer_fade_m": [0.55, 1.35],
    "kelp_wrack_band_m": [1.05, 1.85],
    "beach_slope_deg": 9.1,
}


def shore_x_offset(y: float) -> float:
    return 0.48 * math.sin(0.24 * y + 0.4) + 0.22 * math.sin(0.67 * y - 0.8)


def beach_height(x: float, y: float) -> float:
    d = x - shore_x_offset(y)
    # Gentle shore slope with subtle berm
    h = 0.16 * d + 0.03 * math.sin(0.35 * y + 0.5 * d)
    if d < 0.0:
        h = 0.18 * d
    return h


def build_beach_mesh(cured: bool) -> bpy.types.Object:
    mesh = bpy.data.meshes.new("BeachMesh")
    bm = bmesh.new()
    nx, ny = 120, 150
    x0, x1 = -4.5, 9.5
    y0, y1 = -2.0, 26.0
    rng = random.Random(42)

    verts = []
    for j in range(ny + 1):
        v_t = j / ny
        y = y0 + (y1 - y0) * v_t
        row = []
        for i in range(nx + 1):
            u_t = i / nx
            x = x0 + (x1 - x0) * u_t
            z = beach_height(x, y)
            if cured:
                # Subtle natural pebble-bank micro undulation
                z += 0.018 * math.sin(3.1 * x + 2.3 * y) * math.cos(1.9 * y - 1.7 * x)
                z += rng.uniform(-0.008, 0.008)
            v = bm.verts.new((x, y, z))
            row.append(v)
        verts.append(row)

    bm.verts.ensure_lookup_table()
    uv_layer = bm.loops.layers.uv.new("UVMap")
    swash_layer = bm.loops.layers.float.new("swash_dist")

    for j in range(ny):
        for i in range(nx):
            f = bm.faces.new((verts[j][i], verts[j][i + 1], verts[j + 1][i + 1], verts[j + 1][i]))
            f.smooth = True
            for loop in f.loops:
                co = loop.vert.co
                loop[uv_layer].uv = (co.x * 0.45, co.y * 0.45)
                # Signed distance inland from mean shoreline
                d = co.x - shore_x_offset(co.y)
                loop[swash_layer] = d

    bm.to_mesh(mesh)
    bm.free()

    obj = bpy.data.objects.new("Beach", mesh)
    bpy.context.scene.collection.objects.link(obj)
    obj.data.materials.append(make_beach_material(cured))
    return obj


def make_beach_material(cured: bool) -> bpy.types.Material:
    mat = bpy.data.materials.new(f"BeachMat_{'after' if cured else 'before'}")
    mat.use_nodes = True
    nt = mat.node_tree
    nt.nodes.clear()

    out = nt.nodes.new("ShaderNodeOutputMaterial")
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])

    tex_coord = nt.nodes.new("ShaderNodeTexCoord")
    dry_img = nt.nodes.new("ShaderNodeTexImage")
    dry_img.image = common.load_image_cached(common.G16_DIR / "shingle_dry.jpg", "sRGB")
    nt.links.new(tex_coord.outputs["UV"], dry_img.inputs["Vector"])

    # Pebble relief bump from luminance
    bump = nt.nodes.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 0.55 if cured else 0.22
    bump.inputs["Distance"].default_value = 0.035
    nt.links.new(dry_img.outputs["Color"], bump.inputs["Height"])
    nt.links.new(bump.outputs["Normal"], bsdf.inputs["Normal"])

    if not cured:
        nt.links.new(dry_img.outputs["Color"], bsdf.inputs["Base Color"])
        bsdf.inputs["Roughness"].default_value = CURE_A_PARAMS["dry_roughness"]
        return mat

    wet_img = nt.nodes.new("ShaderNodeTexImage")
    wet_img.image = common.load_image_cached(common.G16_DIR / "shingle_wet.jpg", "sRGB")
    nt.links.new(tex_coord.outputs["UV"], wet_img.inputs["Vector"])

    # Compute noisy swash wetness factor from vertex float attribute swash_dist
    attr = nt.nodes.new("ShaderNodeAttribute")
    attr.attribute_name = "swash_dist"

    noise = nt.nodes.new("ShaderNodeTexNoise")
    noise.inputs["Scale"].default_value = 0.85
    noise.inputs["Detail"].default_value = 5.0
    noise.inputs["Roughness"].default_value = 0.62
    nt.links.new(tex_coord.outputs["Object"], noise.inputs["Vector"])

    # Add +/- 0.30 m organic wave-runup variation to shoreline swash distance
    n_centered = nt.nodes.new("ShaderNodeMath")
    n_centered.operation = "SUBTRACT"
    n_centered.inputs[1].default_value = 0.5
    nt.links.new(noise.outputs["Fac"], n_centered.inputs[0])

    n_scaled = nt.nodes.new("ShaderNodeMath")
    n_scaled.operation = "MULTIPLY"
    n_scaled.inputs[1].default_value = 0.60
    nt.links.new(n_centered.outputs["Value"], n_scaled.inputs[0])

    d_noisy = nt.nodes.new("ShaderNodeMath")
    d_noisy.operation = "ADD"
    nt.links.new(attr.outputs["Fac"], d_noisy.inputs[0])
    nt.links.new(n_scaled.outputs["Value"], d_noisy.inputs[1])

    # MapRange: 0.0 m -> wetness 1.0, 1.40 m -> wetness 0.0 (smoothstep)
    wet_map = nt.nodes.new("ShaderNodeMapRange")
    wet_map.interpolation_type = "SMOOTHSTEP"
    wet_map.clamp = True
    wet_map.inputs["From Min"].default_value = -0.05
    wet_map.inputs["From Max"].default_value = CURE_A_PARAMS["swash_width_m"]
    wet_map.inputs["To Min"].default_value = 1.0
    wet_map.inputs["To Max"].default_value = 0.0
    nt.links.new(d_noisy.outputs["Value"], wet_map.inputs["Value"])

    # Wet darkening = dry * 0.42 blended with real G16 shingle_wet photo
    dark_dry = nt.nodes.new("ShaderNodeMix")
    dark_dry.data_type = "RGBA"
    dark_dry.blend_type = "MULTIPLY"
    dark_dry.inputs["Factor"].default_value = 1.0
    m = CURE_A_PARAMS["wet_albedo_multiplier"]
    dark_dry.inputs["B"].default_value = (m, m, m, 1.0)
    nt.links.new(dry_img.outputs["Color"], dark_dry.inputs["A"])

    wet_color = nt.nodes.new("ShaderNodeMix")
    wet_color.data_type = "RGBA"
    wet_color.inputs["Factor"].default_value = 0.55
    nt.links.new(dark_dry.outputs["Result"], wet_color.inputs["A"])
    nt.links.new(wet_img.outputs["Color"], wet_color.inputs["B"])

    final_col = nt.nodes.new("ShaderNodeMix")
    final_col.data_type = "RGBA"
    nt.links.new(wet_map.outputs["Result"], final_col.inputs["Factor"])
    nt.links.new(dry_img.outputs["Color"], final_col.inputs["A"])
    nt.links.new(wet_color.outputs["Result"], final_col.inputs["B"])
    nt.links.new(final_col.outputs["Result"], bsdf.inputs["Base Color"])

    # Roughness: 0.78 dry -> 0.14 glistening wet swash
    rough_map = nt.nodes.new("ShaderNodeMapRange")
    rough_map.clamp = True
    rough_map.inputs["From Min"].default_value = 0.0
    rough_map.inputs["From Max"].default_value = 1.0
    rough_map.inputs["To Min"].default_value = CURE_A_PARAMS["dry_roughness"]
    rough_map.inputs["To Max"].default_value = CURE_A_PARAMS["wet_roughness"]
    nt.links.new(wet_map.outputs["Result"], rough_map.inputs["Value"])
    nt.links.new(rough_map.outputs["Result"], bsdf.inputs["Roughness"])

    # Water film clearcoat for sky-reflecting wet shingle
    coat_mul = nt.nodes.new("ShaderNodeMath")
    coat_mul.operation = "MULTIPLY"
    coat_mul.inputs[1].default_value = CURE_A_PARAMS["wet_coat_weight"]
    nt.links.new(wet_map.outputs["Result"], coat_mul.inputs[0])
    nt.links.new(coat_mul.outputs["Value"], bsdf.inputs["Coat Weight"])
    bsdf.inputs["Coat Roughness"].default_value = CURE_A_PARAMS["wet_coat_roughness"]
    bsdf.inputs["Coat IOR"].default_value = CURE_A_PARAMS["wet_coat_ior"]
    return mat


def scatter_pebbles_and_boulders(cured: bool, beach_mat: bpy.types.Material) -> None:
    rng = random.Random(101)
    # 5 dark coastal boulders anchored along the waterline like G17 r3-c-golden
    boulder_specs = [
        (-0.35, 3.8, 0.55, 0.38, 0.24),
        (0.25, 7.6, 0.70, 0.52, 0.34),
        (-0.80, 11.2, 0.90, 0.60, 0.42),
        (0.55, 14.5, 0.85, 0.58, 0.36),
        (0.95, 2.3, 0.26, 0.18, 0.12),
    ]
    rock_mat = bpy.data.materials.new("ShoreRockMat")
    rock_mat.use_nodes = True
    nt = rock_mat.node_tree
    bsdf = nt.nodes["Principled BSDF"]
    tex = nt.nodes.new("ShaderNodeTexImage")
    tex.image = common.load_image_cached(common.G16_DIR / "rock_tide.jpg", "sRGB")
    tc = nt.nodes.new("ShaderNodeTexCoord")
    mp = nt.nodes.new("ShaderNodeMapping")
    mp.inputs["Scale"].default_value = (1.6, 1.6, 1.6)
    nt.links.new(tc.outputs["Object"], mp.inputs["Vector"])
    nt.links.new(mp.outputs["Vector"], tex.inputs["Vector"])
    nt.links.new(tex.outputs["Color"], bsdf.inputs["Base Color"])
    bsdf.inputs["Roughness"].default_value = 0.24 if cured else 0.72
    if cured:
        bsdf.inputs["Coat Weight"].default_value = 0.75
        bsdf.inputs["Coat Roughness"].default_value = 0.08
    bump = nt.nodes.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 0.45
    nt.links.new(tex.outputs["Color"], bump.inputs["Height"])
    nt.links.new(bump.outputs["Normal"], bsdf.inputs["Normal"])

    for idx, (bx_rel, by, sx, sy, sz) in enumerate(boulder_specs):
        bx = shore_x_offset(by) + bx_rel
        bz = beach_height(bx, by) + sz * 0.25
        bpy.ops.mesh.primitive_ico_sphere_add(subdivisions=3, radius=1.0, location=(bx, by, bz))
        b = bpy.context.active_object
        b.name = f"Boulder_{idx}"
        for v in b.data.vertices:
            n = mathutils.noise.noise(v.co * 1.9 + mathutils.Vector((idx * 3.1, 0.0, 0.0)))
            v.co.x *= sx * (1.0 + 0.18 * n)
            v.co.y *= sy * (1.0 + 0.18 * n)
            v.co.z *= sz * (1.0 + 0.14 * n)
        for p in b.data.polygons:
            p.use_smooth = True
        b.data.materials.append(rock_mat)

    # Foreground 3D river cobbles catching grazing wet vs dry highlights
    bm = bmesh.new()
    for _ in range(180):
        py = rng.uniform(0.6, 11.5)
        d = rng.uniform(-0.10, 3.8)
        px = shore_x_offset(py) + d
        pz = beach_height(px, py)
        rx = rng.uniform(0.032, 0.088)
        ry = rx * rng.uniform(0.65, 1.25)
        rz = rx * rng.uniform(0.20, 0.36)
        mat_loc = (
            mathutils.Matrix.Translation((px, py, pz + rz * 0.14))
            @ mathutils.Matrix.Rotation(rng.uniform(0, math.tau), 4, "Z")
            @ mathutils.Matrix.Diagonal((rx, ry, rz, 1.0))
        )
        bmesh.ops.create_icosphere(bm, subdivisions=1, radius=1.0, matrix=mat_loc)
    pebble_mesh = bpy.data.meshes.new("CobblesMesh")
    bm.to_mesh(pebble_mesh)
    bm.free()
    # Add UV + swash_dist attributes so cobbles share the beach wetness shader
    bm2 = bmesh.new()
    bm2.from_mesh(pebble_mesh)
    uv_l = bm2.loops.layers.uv.new("UVMap")
    sw_l = bm2.loops.layers.float.new("swash_dist")
    for f in bm2.faces:
        f.smooth = True
        for lp in f.loops:
            co = lp.vert.co
            lp[uv_l].uv = (co.x * 0.45, co.y * 0.45)
            lp[sw_l] = co.x - shore_x_offset(co.y)
    bm2.to_mesh(pebble_mesh)
    bm2.free()
    pebbles_obj = bpy.data.objects.new("Cobbles", pebble_mesh)
    bpy.context.scene.collection.objects.link(pebbles_obj)
    pebbles_obj.data.materials.append(beach_mat)


def build_ocean_mesh(cured: bool) -> bpy.types.Object:
    mesh = bpy.data.meshes.new("OceanMesh")
    bm = bmesh.new()
    nx, ny = 84, 110
    x0, x1 = -28.0, 2.2
    y0, y1 = -2.0, 44.0

    verts = []
    for j in range(ny + 1):
        y = y0 + (y1 - y0) * (j / ny)
        sx = shore_x_offset(y)
        row = []
        for i in range(nx + 1):
            x = x0 + (x1 - x0) * (i / nx)
            d_offshore = sx - x  # positive seaward
            if not cured:
                # Corrugated parallel sine ridges like View C before
                z = 0.045 * math.sin(2.5 * x) + 0.015 * math.sin(5.2 * x)
            else:
                # Realistic shoaling swell + choppy waves + gentle runup tongue
                swell = 0.14 * math.sin(0.85 * d_offshore - 0.18 * y)
                breaker = 0.22 * math.exp(-((d_offshore - 2.6) / 0.85) ** 2) * (
                    0.7 + 0.3 * math.sin(0.55 * y)
                )
                chop = 0.032 * math.sin(2.4 * x + 1.9 * y) * math.cos(1.7 * y - 1.3 * x)
                envelope = min(1.0, max(0.0, d_offshore / 1.1))
                z = (swell + breaker + chop) * envelope + 0.015
            row.append(bm.verts.new((x, y, z)))
        verts.append(row)

    bm.verts.ensure_lookup_table()
    uv_l = bm.loops.layers.uv.new("UVMap")
    offshore_l = bm.loops.layers.float.new("offshore_dist")
    for j in range(ny):
        for i in range(nx):
            f = bm.faces.new((verts[j][i], verts[j][i + 1], verts[j + 1][i + 1], verts[j + 1][i]))
            f.smooth = True
            for lp in f.loops:
                co = lp.vert.co
                lp[uv_l].uv = (co.x * 0.35, co.y * 0.35)
                lp[offshore_l] = shore_x_offset(co.y) - co.x
    bm.to_mesh(mesh)
    bm.free()

    ocean_mat = make_ocean_material(cured)
    obj = bpy.data.objects.new("Ocean", mesh)
    bpy.context.scene.collection.objects.link(obj)
    obj.data.materials.append(ocean_mat)

    # Far horizon sea plane so ocean reaches the sky horizon cleanly
    bpy.ops.mesh.primitive_plane_add(size=1.0, location=(-130.0, 160.0, -0.02))
    far_sea = bpy.context.active_object
    far_sea.name = "FarOceanHorizon"
    far_sea.scale = (340.0, 340.0, 1.0)
    far_mat = bpy.data.materials.new("FarSeaMat")
    far_mat.use_nodes = True
    fbsdf = far_mat.node_tree.nodes["Principled BSDF"]
    fbsdf.inputs["Base Color"].default_value = (0.016, 0.044, 0.056, 1.0) if cured else (0.045, 0.085, 0.115, 1.0)
    fbsdf.inputs["Roughness"].default_value = 0.18
    fbsdf.inputs["IOR"].default_value = 1.333
    far_sea.data.materials.append(far_mat)
    return obj


def make_ocean_material(cured: bool) -> bpy.types.Material:
    mat = bpy.data.materials.new(f"OceanMat_{'after' if cured else 'before'}")
    mat.use_nodes = True
    nt = mat.node_tree
    nt.nodes.clear()

    out = nt.nodes.new("ShaderNodeOutputMaterial")
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])

    if not cured:
        bsdf.inputs["Base Color"].default_value = (0.045, 0.085, 0.115, 1.0)
        bsdf.inputs["Roughness"].default_value = 0.14
        bsdf.inputs["IOR"].default_value = 1.333
        return mat

    # Choppy cold North Atlantic water + breaking crest foam from G16 foam_lace
    tc = nt.nodes.new("ShaderNodeTexCoord")
    n1 = nt.nodes.new("ShaderNodeTexNoise")
    n1.inputs["Scale"].default_value = 1.8
    n1.inputs["Detail"].default_value = 8.0
    n1.inputs["Roughness"].default_value = 0.62
    nt.links.new(tc.outputs["Object"], n1.inputs["Vector"])

    bump = nt.nodes.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 0.38
    bump.inputs["Distance"].default_value = 0.06
    nt.links.new(n1.outputs["Fac"], bump.inputs["Height"])
    nt.links.new(bump.outputs["Normal"], bsdf.inputs["Normal"])

    foam_img = nt.nodes.new("ShaderNodeTexImage")
    foam_img.image = common.load_image_cached(common.G16_DIR / "foam_lace.jpg", "Non-Color")
    mp = nt.nodes.new("ShaderNodeMapping")
    mp.inputs["Scale"].default_value = (0.45, 0.45, 1.0)
    nt.links.new(tc.outputs["Object"], mp.inputs["Vector"])
    nt.links.new(mp.outputs["Vector"], foam_img.inputs["Vector"])

    # Breaker foam band at offshore_dist in [0.0..3.4 m]
    attr = nt.nodes.new("ShaderNodeAttribute")
    attr.attribute_name = "offshore_dist"

    # Nearshore surf foam (0..1.1 m) + outer breaker crest (2.1..3.3 m)
    near_env = nt.nodes.new("ShaderNodeMapRange")
    near_env.interpolation_type = "SMOOTHSTEP"
    near_env.clamp = True
    near_env.inputs["From Min"].default_value = 0.0
    near_env.inputs["From Max"].default_value = 1.65
    near_env.inputs["To Min"].default_value = 1.0
    near_env.inputs["To Max"].default_value = 0.0
    nt.links.new(attr.outputs["Fac"], near_env.inputs["Value"])

    crest_dist = nt.nodes.new("ShaderNodeMath")
    crest_dist.operation = "SUBTRACT"
    crest_dist.inputs[1].default_value = 2.65
    nt.links.new(attr.outputs["Fac"], crest_dist.inputs[0])

    crest_abs = nt.nodes.new("ShaderNodeMath")
    crest_abs.operation = "ABSOLUTE"
    nt.links.new(crest_dist.outputs["Value"], crest_abs.inputs[0])

    crest_env = nt.nodes.new("ShaderNodeMapRange")
    crest_env.interpolation_type = "SMOOTHSTEP"
    crest_env.clamp = True
    crest_env.inputs["From Min"].default_value = 0.0
    crest_env.inputs["From Max"].default_value = 0.85
    crest_env.inputs["To Min"].default_value = 0.85
    crest_env.inputs["To Max"].default_value = 0.0
    nt.links.new(crest_abs.outputs["Value"], crest_env.inputs["Value"])

    env_max = nt.nodes.new("ShaderNodeMath")
    env_max.operation = "MAXIMUM"
    nt.links.new(near_env.outputs["Result"], env_max.inputs[0])
    nt.links.new(crest_env.outputs["Result"], env_max.inputs[1])

    foam_fac = nt.nodes.new("ShaderNodeMath")
    foam_fac.operation = "MULTIPLY"
    nt.links.new(env_max.outputs["Value"], foam_fac.inputs[0])
    nt.links.new(foam_img.outputs["Color"], foam_fac.inputs[1])

    col_mix = nt.nodes.new("ShaderNodeMix")
    col_mix.data_type = "RGBA"
    col_mix.inputs["A"].default_value = (0.018, 0.048, 0.056, 1.0)
    col_mix.inputs["B"].default_value = (0.86, 0.87, 0.85, 1.0)
    nt.links.new(foam_fac.outputs["Value"], col_mix.inputs["Factor"])
    nt.links.new(col_mix.outputs["Result"], bsdf.inputs["Base Color"])

    rough_mix = nt.nodes.new("ShaderNodeMapRange")
    rough_mix.clamp = True
    rough_mix.inputs["From Min"].default_value = 0.0
    rough_mix.inputs["From Max"].default_value = 0.8
    rough_mix.inputs["To Min"].default_value = 0.08
    rough_mix.inputs["To Max"].default_value = 0.62
    nt.links.new(foam_fac.outputs["Value"], rough_mix.inputs["Value"])
    nt.links.new(rough_mix.outputs["Result"], bsdf.inputs["Roughness"])
    bsdf.inputs["IOR"].default_value = 1.333
    return mat


def build_surf_foam_apron() -> None:
    """Two layered translucent G16 foam_lace swash sheets clinging to the wet shingle."""
    for layer_idx, (z_off, d_max, uv_scale, phase) in enumerate(
        [(0.012, 1.25, 0.58, 0.0), (0.022, 0.72, 0.78, 1.7)]
    ):
        mesh = bpy.data.meshes.new(f"FoamApron_{layer_idx}")
        bm = bmesh.new()
        nx, ny = 48, 130
        y0, y1 = -1.0, 24.0
        d0, d1 = -0.85, d_max
        verts = []
        for j in range(ny + 1):
            y = y0 + (y1 - y0) * (j / ny)
            sx = shore_x_offset(y) + 0.18 * math.sin(0.95 * y + phase)
            row = []
            for i in range(nx + 1):
                d = d0 + (d1 - d0) * (i / nx)
                x = sx + d
                z = max(beach_height(x, y) + z_off, 0.014 + z_off * 0.5)
                row.append(bm.verts.new((x, y, z)))
            verts.append(row)
        bm.verts.ensure_lookup_table()
        uv_l = bm.loops.layers.uv.new("UVMap")
        env_l = bm.loops.layers.float.new("foam_env")
        for j in range(ny):
            for i in range(nx):
                f = bm.faces.new(
                    (verts[j][i], verts[j][i + 1], verts[j + 1][i + 1], verts[j + 1][i])
                )
                f.smooth = True
                for lp in f.loops:
                    co = lp.vert.co
                    lp[uv_l].uv = (co.x * uv_scale + phase * 0.2, co.y * uv_scale)
                    d = co.x - (shore_x_offset(co.y) + 0.18 * math.sin(0.95 * co.y + phase))
                    # Smooth feathered envelope: 0 at outer edges, 1 along active swash lip
                    in_f = min(1.0, max(0.0, (d - d0) / 0.55))
                    out_f = 1.0 - min(1.0, max(0.0, (d - (d1 * 0.35)) / (d1 * 0.65)))
                    lp[env_l] = in_f * out_f
        bm.to_mesh(mesh)
        bm.free()

        obj = bpy.data.objects.new(f"FoamApron_{layer_idx}", mesh)
        bpy.context.scene.collection.objects.link(obj)

        mat = bpy.data.materials.new(f"FoamLaceMat_{layer_idx}")
        mat.use_nodes = True
        nt = mat.node_tree
        nt.nodes.clear()
        out = nt.nodes.new("ShaderNodeOutputMaterial")
        bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
        nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])

        tc = nt.nodes.new("ShaderNodeTexCoord")
        foam_img = nt.nodes.new("ShaderNodeTexImage")
        foam_img.image = common.load_image_cached(common.G16_DIR / "foam_lace.jpg", "Non-Color")
        nt.links.new(tc.outputs["UV"], foam_img.inputs["Vector"])

        # Gamma-shaped foam lace alpha * feathered shore envelope
        pwr = nt.nodes.new("ShaderNodeMath")
        pwr.operation = "POWER"
        pwr.inputs[1].default_value = 1.05
        nt.links.new(foam_img.outputs["Color"], pwr.inputs[0])

        fboost = nt.nodes.new("ShaderNodeMath")
        fboost.operation = "MULTIPLY"
        fboost.use_clamp = True
        fboost.inputs[1].default_value = 1.55
        nt.links.new(pwr.outputs["Value"], fboost.inputs[0])

        attr = nt.nodes.new("ShaderNodeAttribute")
        attr.attribute_name = "foam_env"

        # Break up uniform edges with coarse noise
        bnoise = nt.nodes.new("ShaderNodeTexNoise")
        bnoise.inputs["Scale"].default_value = 1.15
        bnoise.inputs["Detail"].default_value = 4.0
        nt.links.new(tc.outputs["Object"], bnoise.inputs["Vector"])

        bramp = nt.nodes.new("ShaderNodeMapRange")
        bramp.clamp = True
        bramp.inputs["From Min"].default_value = 0.22
        bramp.inputs["From Max"].default_value = 0.68
        bramp.inputs["To Min"].default_value = 0.28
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

        bsdf.inputs["Base Color"].default_value = (0.95, 0.96, 0.94, 1.0)
        bsdf.inputs["Roughness"].default_value = 0.38
        bsdf.inputs["Subsurface Weight"].default_value = 0.30
        nt.links.new(m2.outputs["Value"], bsdf.inputs["Alpha"])

        bump = nt.nodes.new("ShaderNodeBump")
        bump.inputs["Strength"].default_value = 0.35
        bump.inputs["Distance"].default_value = 0.015
        nt.links.new(foam_img.outputs["Color"], bump.inputs["Height"])
        nt.links.new(bump.outputs["Normal"], bsdf.inputs["Normal"])

        obj.data.materials.append(mat)


def scatter_kelp_wrack() -> None:
    """Scatter G18 kelp frond cards along the high-tide wrack line (d ~ 1.05..1.85 m)."""
    mat = bpy.data.materials.new("KelpWrackMat")
    mat.use_nodes = True
    nt = mat.node_tree
    nt.nodes.clear()
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])

    tc = nt.nodes.new("ShaderNodeTexCoord")
    img = nt.nodes.new("ShaderNodeTexImage")
    img.image = common.load_image_cached(common.G18_DIR / "kelp.jpg", "sRGB")
    nt.links.new(tc.outputs["UV"], img.inputs["Vector"])
    nt.links.new(img.outputs["Color"], bsdf.inputs["Base Color"])
    bsdf.inputs["Roughness"].default_value = 0.26
    bsdf.inputs["Coat Weight"].default_value = 0.65
    bsdf.inputs["Coat Roughness"].default_value = 0.10

    # Derive alpha from pure-black background cutout sheet
    rgb2bw = nt.nodes.new("ShaderNodeRGBToBW")
    nt.links.new(img.outputs["Color"], rgb2bw.inputs["Color"])
    alpha_map = nt.nodes.new("ShaderNodeMapRange")
    alpha_map.clamp = True
    alpha_map.inputs["From Min"].default_value = 0.012
    alpha_map.inputs["From Max"].default_value = 0.045
    alpha_map.inputs["To Min"].default_value = 0.0
    alpha_map.inputs["To Max"].default_value = 1.0
    nt.links.new(rgb2bw.outputs["Val"], alpha_map.inputs["Value"])
    nt.links.new(alpha_map.outputs["Result"], bsdf.inputs["Alpha"])

    # 3x2 grid tiles in G18/kelp.jpg
    tiles = [
        (0.02, 0.50, 0.34, 0.96),
        (0.36, 0.50, 0.62, 0.96),
        (0.64, 0.50, 0.98, 0.96),
        (0.05, 0.03, 0.34, 0.49),
        (0.35, 0.03, 0.65, 0.49),
        (0.68, 0.03, 0.94, 0.49),
    ]
    rng = random.Random(303)
    bm = bmesh.new()
    uv_l = bm.loops.layers.uv.new("UVMap")

    for _ in range(34):
        ky = rng.uniform(1.2, 14.5)
        d = rng.uniform(CURE_A_PARAMS["kelp_wrack_band_m"][0], CURE_A_PARAMS["kelp_wrack_band_m"][1])
        kx = shore_x_offset(ky) + d
        kz = beach_height(kx, ky) + 0.024
        size = rng.uniform(0.28, 0.54)
        rot = rng.uniform(0, math.tau)
        u0, v0, u1, v1 = rng.choice(tiles)
        dx, dy = math.cos(rot) * size * 0.5, math.sin(rot) * size * 0.5
        px, py = -dy, dx
        corners = [
            (kx - dx - px, ky - dy - py),
            (kx + dx - px, ky + dy - py),
            (kx + dx + px, ky + dy + py),
            (kx - dx + px, ky - dy + py),
        ]
        vs = [bm.verts.new((cx, cy, beach_height(cx, cy) + 0.022)) for cx, cy in corners]
        f = bm.faces.new(vs)
        uvs = [(u0, v0), (u1, v0), (u1, v1), (u0, v1)]
        for lp, uv in zip(f.loops, uvs):
            lp[uv_l].uv = uv

    kmesh = bpy.data.meshes.new("KelpWrack")
    bm.to_mesh(kmesh)
    bm.free()
    kobj = bpy.data.objects.new("KelpWrack", kmesh)
    bpy.context.scene.collection.objects.link(kobj)
    kobj.data.materials.append(mat)


def render_shore_panel(cured: bool, lighting: str, tag: str) -> Image.Image:
    scene = common.reset_cycles_scene(width=512, height=320, samples=14)
    if lighting == "golden":
        common.setup_world_sky(scene, mode="golden", strength=1.20)
        common.add_sun_lamp("Sun", (76.0, 0.0, 125.0), energy=4.8, color=(1.0, 0.78, 0.48), angle_deg=1.4)
        scene.view_settings.exposure = -0.10
    else:
        common.setup_world_sky(scene, mode="overcast")
        common.add_sun_lamp("SoftOvercastKey", (55.0, 0.0, 110.0), energy=0.55, color=(0.86, 0.90, 0.96), angle_deg=35.0)
        scene.view_settings.exposure = -0.35

    beach = build_beach_mesh(cured)
    scatter_pebbles_and_boulders(cured, beach.data.materials[0])
    build_ocean_mesh(cured)
    if cured:
        build_surf_foam_apron()
        scatter_kelp_wrack()

    common.add_camera(
        "ShoreCam",
        location=(3.15, -0.95, 1.38),
        target=(-0.15, 7.2, 0.12),
        lens=34.0,
    )
    return common.render_to_pil(scene, f"shore_{tag}")


def measure_shore_metrics(before_im: Image.Image, after_im: Image.Image) -> dict:
    """Measure swash darkening, smoothness across shoreline, and foam lace variance."""
    b_arr = np.asarray(before_im, dtype=np.float32) / 255.0
    a_arr = np.asarray(after_im, dtype=np.float32) / 255.0
    h, w = b_arr.shape[:2]
    b_luma = 0.2126 * b_arr[..., 0] + 0.7152 * b_arr[..., 1] + 0.0722 * b_arr[..., 2]
    a_luma = 0.2126 * a_arr[..., 0] + 0.7152 * a_arr[..., 1] + 0.0722 * a_arr[..., 2]

    def sl(y0, y1, x0, x1):
        return slice(int(h * y0), int(h * y1)), slice(int(w * x0), int(w * x1))

    swash_b = b_luma[sl(0.60, 0.95, 0.28, 0.62)]
    swash_a = a_luma[sl(0.60, 0.95, 0.28, 0.62)]
    dry_a = a_luma[sl(0.65, 0.97, 0.76, 0.97)]
    dry_b = b_luma[sl(0.65, 0.97, 0.76, 0.97)]
    wet_band_a = a_luma[sl(0.65, 0.97, 0.50, 0.67)]
    wet_band_b = b_luma[sl(0.65, 0.97, 0.50, 0.67)]

    foam_b = b_luma[sl(0.55, 0.95, 0.04, 0.44)]
    foam_a = a_luma[sl(0.55, 0.95, 0.04, 0.44)]
    hf_b = float(np.std(np.diff(foam_b, axis=1)))
    hf_a = float(np.std(np.diff(foam_a, axis=1)))

    foam_cov_b = float(np.mean(foam_b > 0.42))
    foam_cov_a = float(np.mean(foam_a > 0.42))

    return {
        "parameters": CURE_A_PARAMS,
        "before_swash_hf_detail": round(hf_b, 5),
        "after_swash_hf_detail": round(hf_a, 5),
        "before_surf_foam_coverage": round(foam_cov_b, 4),
        "after_surf_foam_coverage": round(foam_cov_a, 4),
        "before_wet_to_dry_ratio": round(float(np.mean(wet_band_b) / max(np.mean(dry_b), 1e-4)), 4),
        "after_wet_to_dry_ratio": round(float(np.mean(wet_band_a) / max(np.mean(dry_a), 1e-4)), 4),
        "swash_mean_delta_luma": round(float(np.mean(swash_a) - np.mean(swash_b)), 4),
    }


def main() -> None:
    common.ensure_dirs()
    b_gold = render_shore_panel(cured=False, lighting="golden", tag="before_golden")
    a_gold = render_shore_panel(cured=True, lighting="golden", tag="after_golden")
    b_over = render_shore_panel(cured=False, lighting="overcast", tag="before_overcast")
    a_over = render_shore_panel(cured=True, lighting="overcast", tag="after_overcast")

    g17 = Image.open(common.G17_DIR / "r3-c-golden.jpg").convert("RGB")
    gw, gh = g17.size
    g17_crop = g17.crop((0, int(gh * 0.25), int(gw * 0.68), gh)).resize((512, 320), Image.Resampling.LANCZOS)

    aw, ah = a_gold.size
    zoom = a_gold.crop((int(aw * 0.14), int(ah * 0.46), int(aw * 0.78), ah)).resize((512, 320), Image.Resampling.LANCZOS)

    grid = common.make_grid(
        [
            [
                common.label_panel(b_gold, "BEFORE (Golden): Corrugated sea + dry shingle"),
                common.label_panel(a_gold, "AFTER (Cure A): 1.4m wet swash + foam + kelp"),
                common.label_panel(g17_crop, "TARGET PHOTO (G17 r3-c-golden shoreline)"),
            ],
            [
                common.label_panel(b_over, "BEFORE (Overcast): Dry cutline, zero surf"),
                common.label_panel(a_over, "AFTER (Cure A Overcast): Wet swash + surf"),
                common.label_panel(zoom, "DETAIL ZOOM: G16 foam lace + wet sheen + kelp"),
            ],
        ]
    )
    out_jpg = common.RENDERS_DIR / "cure_a_shore.jpg"
    grid.save(out_jpg, quality=88, optimize=True)

    metrics = measure_shore_metrics(b_gold, a_gold)
    common.update_metrics("cure_a_shore", metrics)
    print("Cure A saved:", out_jpg, metrics)


if __name__ == "__main__":
    main()
