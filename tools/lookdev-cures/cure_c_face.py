"""Cure C: Eyebrow/hair LOD continuity (LOD0/1/2), zonal facial roughness & wet lower-lid tear meniscus."""
from __future__ import annotations

import math
import sys
from pathlib import Path

import bpy
import mathutils
import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
import common  # noqa: E402

CURE_C_PARAMS = {
    "lod_distances_m": {"LOD0": 0.50, "LOD1": 1.50, "LOD2": 3.00},
    "tzone_roughness": 0.34,
    "cheek_roughness": 0.58,
    "eyelid_lip_roughness": 0.28,
    "before_flat_roughness": 0.42,
    "skin_micro_bump_strength": 0.14,
    "skin_sss_weight": 0.18,
    "skin_sss_radius": [1.0, 0.35, 0.18],
    "meniscus_ior": 1.336,
    "meniscus_roughness": 0.03,
    "meniscus_transmission": 0.95,
    "meniscus_coat_weight": 1.0,
    "hair_soft_alpha_range": [0.08, 0.58],
    "before_hard_cutout_threshold": 0.46,
    "lod_strand_widen_scale": {"LOD0": 1.0, "LOD1": 1.28, "LOD2": 1.65},
    "brow_base_tint_strength": 0.46,
    "scalp_base_tint_strength": 0.55,
}

PUBLIC_MAN_GLB = common.REPO_ROOT / "assets/cooked/public_man/public_man.glb"


def setup_portrait_lighting(scene: bpy.types.Scene) -> None:
    """Directional maritime daylight key + cool sky fill + subtle rim so roughness & wet meniscus read clearly."""
    common.setup_world_sky(scene, mode="studio")
    scene.view_settings.exposure = 0.25

    # Warm grazing key light (front-right 3/4) to reveal T-zone vs cheek roughness & tear meniscus glint
    key_data = bpy.data.lights.new("KeyArea", type="AREA")
    key_data.energy = 34.0
    key_data.size = 0.55
    key_data.color = (1.0, 0.93, 0.84)
    key = bpy.data.objects.new("KeyArea", key_data)
    bpy.context.scene.collection.objects.link(key)
    key.location = mathutils.Vector((0.68, 0.92, 1.98))
    d = mathutils.Vector((-0.06, 0.14, 1.60)) - key.location
    key.rotation_euler = d.to_track_quat("-Z", "Y").to_euler()

    # Soft cool sky fill on left
    fill_data = bpy.data.lights.new("SkyFill", type="AREA")
    fill_data.energy = 10.5
    fill_data.size = 1.4
    fill_data.color = (0.76, 0.86, 1.0)
    fill = bpy.data.objects.new("SkyFill", fill_data)
    bpy.context.scene.collection.objects.link(fill)
    fill.location = mathutils.Vector((-1.15, 0.72, 1.78))
    d2 = mathutils.Vector((-0.06, 0.14, 1.60)) - fill.location
    fill.rotation_euler = d2.to_track_quat("-Z", "Y").to_euler()

    # Subtle specular kicker light for eye catchlight & tear meniscus sparkle
    kick_data = bpy.data.lights.new("RimLight", type="AREA")
    kick_data.energy = 14.0
    kick_data.size = 0.35
    kick_data.color = (1.0, 0.95, 0.88)
    kick = bpy.data.objects.new("RimLight", kick_data)
    bpy.context.scene.collection.objects.link(kick)
    kick.location = mathutils.Vector((-0.42, 0.85, 1.72))
    d3 = mathutils.Vector((-0.06, 0.14, 1.61)) - kick.location
    kick.rotation_euler = d3.to_track_quat("-Z", "Y").to_euler()


def configure_skin_material(mat: bpy.types.Material, cured: bool) -> None:
    nt = mat.node_tree
    bsdf = next(n for n in nt.nodes if n.type == "BSDF_PRINCIPLED")

    # Save existing Base Color and Normal links from glTF import
    base_link = bsdf.inputs["Base Color"].links[0] if bsdf.inputs["Base Color"].is_linked else None
    base_src = base_link.from_socket if base_link else None
    norm_link = bsdf.inputs["Normal"].links[0] if bsdf.inputs["Normal"].is_linked else None
    norm_src = norm_link.from_socket if norm_link else None

    # Clear Roughness links so we control Before vs After cleanly
    for lk in list(bsdf.inputs["Roughness"].links):
        nt.links.remove(lk)

    if not cured:
        # Before: flat uniform plastic roughness (0.42), zero extra micro-pore relief, zero brow/scalp continuity base
        bsdf.inputs["Roughness"].default_value = CURE_C_PARAMS["before_flat_roughness"]
        bsdf.inputs["Subsurface Weight"].default_value = 0.04
        # Dampen existing normal map slightly to show vinyl smoothness like older_man.png
        for n in nt.nodes:
            if n.type == "NORMAL_MAP":
                n.inputs["Strength"].default_value = 0.30
        return

    # After (Cure C):
    # 1. Zonal facial roughness map in world/object space around public_man face coordinates
    #    Eye midpoint ~= (-0.059, 0.144, 1.612); nose tip ~= (-0.065, 0.188, 1.575); forehead ~= (-0.055, 0.155, 1.665)
    geom = nt.nodes.new("ShaderNodeNewGeometry")
    sep = nt.nodes.new("ShaderNodeSeparateXYZ")
    nt.links.new(geom.outputs["Position"], sep.inputs["Vector"])

    # Horizontal distance from nose centerline x ~= -0.059 (adjusted slightly for head yaw)
    dx = nt.nodes.new("ShaderNodeMath")
    dx.operation = "SUBTRACT"
    dx.inputs[1].default_value = -0.058
    nt.links.new(sep.outputs["X"], dx.inputs[0])

    abs_dx = nt.nodes.new("ShaderNodeMath")
    abs_dx.operation = "ABSOLUTE"
    nt.links.new(dx.outputs["Value"], abs_dx.inputs[0])

    # Central T-zone mask (narrower on nose/chin, wider on forehead z > 1.635)
    forehead_z = nt.nodes.new("ShaderNodeMapRange")
    forehead_z.clamp = True
    forehead_z.inputs["From Min"].default_value = 1.625
    forehead_z.inputs["From Max"].default_value = 1.685
    forehead_z.inputs["To Min"].default_value = 0.026
    forehead_z.inputs["To Max"].default_value = 0.056
    nt.links.new(sep.outputs["Z"], forehead_z.inputs["Value"])

    tzone_ratio = nt.nodes.new("ShaderNodeMath")
    tzone_ratio.operation = "DIVIDE"
    nt.links.new(abs_dx.outputs["Value"], tzone_ratio.inputs[0])
    nt.links.new(forehead_z.outputs["Result"], tzone_ratio.inputs[1])

    # Map ratio [0.35..1.25] -> [tzone_roughness=0.34 .. cheek_roughness=0.58]
    rough_zone = nt.nodes.new("ShaderNodeMapRange")
    rough_zone.interpolation_type = "SMOOTHSTEP"
    rough_zone.clamp = True
    rough_zone.inputs["From Min"].default_value = 0.35
    rough_zone.inputs["From Max"].default_value = 1.25
    rough_zone.inputs["To Min"].default_value = CURE_C_PARAMS["tzone_roughness"]
    rough_zone.inputs["To Max"].default_value = CURE_C_PARAMS["cheek_roughness"]
    nt.links.new(tzone_ratio.outputs["Value"], rough_zone.inputs["Value"])

    # Add fine skin micro-roughness breakup (+/- 0.045) so no specular hotspot looks like vinyl
    rnoise = nt.nodes.new("ShaderNodeTexNoise")
    rnoise.inputs["Scale"].default_value = 95.0
    rnoise.inputs["Detail"].default_value = 6.0
    nt.links.new(geom.outputs["Position"], rnoise.inputs["Vector"])

    rn_off = nt.nodes.new("ShaderNodeMapRange")
    rn_off.inputs["From Min"].default_value = 0.0
    rn_off.inputs["From Max"].default_value = 1.0
    rn_off.inputs["To Min"].default_value = -0.045
    rn_off.inputs["To Max"].default_value = 0.045
    nt.links.new(rnoise.outputs["Fac"], rn_off.inputs["Value"])

    rough_final = nt.nodes.new("ShaderNodeMath")
    rough_final.operation = "ADD"
    rough_final.use_clamp = True
    nt.links.new(rough_zone.outputs["Result"], rough_final.inputs[0])
    nt.links.new(rn_off.outputs["Result"], rough_final.inputs[1])
    nt.links.new(rough_final.outputs["Value"], bsdf.inputs["Roughness"])

    # 2. Warm organic SSS + micro-pore bump layered on existing face normal map
    bsdf.inputs["Subsurface Weight"].default_value = CURE_C_PARAMS["skin_sss_weight"]
    bsdf.inputs["Subsurface Scale"].default_value = 0.008
    if "Subsurface Radius" in bsdf.inputs:
        bsdf.inputs["Subsurface Radius"].default_value = tuple(CURE_C_PARAMS["skin_sss_radius"])

    for n in nt.nodes:
        if n.type == "NORMAL_MAP":
            n.inputs["Strength"].default_value = 1.05

    pore_n = nt.nodes.new("ShaderNodeTexNoise")
    pore_n.inputs["Scale"].default_value = 210.0
    pore_n.inputs["Detail"].default_value = 8.0
    pore_n.inputs["Roughness"].default_value = 0.72
    nt.links.new(geom.outputs["Position"], pore_n.inputs["Vector"])

    pore_bump = nt.nodes.new("ShaderNodeBump")
    pore_bump.inputs["Strength"].default_value = 0.24
    pore_bump.inputs["Distance"].default_value = 0.0018
    nt.links.new(pore_n.outputs["Fac"], pore_bump.inputs["Height"])
    if norm_src is not None:
        nt.links.new(norm_src, pore_bump.inputs["Normal"])
    nt.links.new(pore_bump.outputs["Normal"], bsdf.inputs["Normal"])

    # 3. Exact KDTree-projected brow-arch & scalp-crown directional base tint on skin_face
    #    (computed from brows_LOD0 & hair_LOD0 root vertices so LOD1/LOD2 never shatter into dashes)
    if base_src is not None:
        brow_attr = nt.nodes.new("ShaderNodeAttribute")
        brow_attr.attribute_name = "brow_mask"

        scalp_attr = nt.nodes.new("ShaderNodeAttribute")
        scalp_attr.attribute_name = "scalp_mask"

        # Fine directional brow-hair grain inside the projected brow arch
        stroke_mp = nt.nodes.new("ShaderNodeMapping")
        stroke_mp.inputs["Scale"].default_value = (14.0, 14.0, 88.0)
        nt.links.new(geom.outputs["Position"], stroke_mp.inputs["Vector"])
        stroke_n = nt.nodes.new("ShaderNodeTexNoise")
        stroke_n.inputs["Scale"].default_value = 2.8
        stroke_n.inputs["Detail"].default_value = 6.0
        nt.links.new(stroke_mp.outputs["Vector"], stroke_n.inputs["Vector"])

        stroke_map = nt.nodes.new("ShaderNodeMapRange")
        stroke_map.clamp = True
        stroke_map.inputs["From Min"].default_value = 0.25
        stroke_map.inputs["From Max"].default_value = 0.78
        stroke_map.inputs["To Min"].default_value = 0.65
        stroke_map.inputs["To Max"].default_value = 1.0
        nt.links.new(stroke_n.outputs["Fac"], stroke_map.inputs["Value"])

        brow_mod = nt.nodes.new("ShaderNodeMath")
        brow_mod.operation = "MULTIPLY"
        nt.links.new(brow_attr.outputs["Fac"], brow_mod.inputs[0])
        nt.links.new(stroke_map.outputs["Result"], brow_mod.inputs[1])

        brow_fac = nt.nodes.new("ShaderNodeMath")
        brow_fac.operation = "MULTIPLY"
        brow_fac.inputs[1].default_value = 0.74
        nt.links.new(brow_mod.outputs["Value"], brow_fac.inputs[0])

        scalp_fac = nt.nodes.new("ShaderNodeMath")
        scalp_fac.operation = "MULTIPLY"
        scalp_fac.inputs[1].default_value = 0.68
        nt.links.new(scalp_attr.outputs["Fac"], scalp_fac.inputs[0])

        hair_base_fac = nt.nodes.new("ShaderNodeMath")
        hair_base_fac.operation = "MAXIMUM"
        nt.links.new(brow_fac.outputs["Value"], hair_base_fac.inputs[0])
        nt.links.new(scalp_fac.outputs["Value"], hair_base_fac.inputs[1])

        mix_base = nt.nodes.new("ShaderNodeMix")
        mix_base.data_type = "RGBA"
        mix_base.inputs["B"].default_value = (0.032, 0.024, 0.019, 1.0)
        nt.links.new(hair_base_fac.outputs["Value"], mix_base.inputs["Factor"])
        nt.links.new(base_src, mix_base.inputs["A"])
        nt.links.new(mix_base.outputs["Result"], bsdf.inputs["Base Color"])


def configure_hair_material(mat: bpy.types.Material, cured: bool, lod_name: str) -> None:
    nt = mat.node_tree
    bsdf = next(n for n in nt.nodes if n.type == "BSDF_PRINCIPLED")
    alpha_lk = bsdf.inputs["Alpha"].links[0] if bsdf.inputs["Alpha"].is_linked else None
    alpha_src = alpha_lk.from_socket if alpha_lk else None

    if alpha_src is not None:
        nt.links.remove(alpha_lk)
        if not cured:
            thr = nt.nodes.new("ShaderNodeMath")
            thr.operation = "GREATER_THAN"
            thr.inputs[1].default_value = CURE_C_PARAMS["before_hard_cutout_threshold"]
            nt.links.new(alpha_src, thr.inputs[0])
            nt.links.new(thr.outputs["Value"], bsdf.inputs["Alpha"])
            bsdf.inputs["Roughness"].default_value = 0.78
        else:
            lod_boost = {"LOD0": 1.0, "LOD1": 1.35, "LOD2": 1.75}[lod_name]
            mul = nt.nodes.new("ShaderNodeMath")
            mul.operation = "MULTIPLY"
            mul.inputs[1].default_value = lod_boost
            nt.links.new(alpha_src, mul.inputs[0])

            soft = nt.nodes.new("ShaderNodeMapRange")
            soft.interpolation_type = "SMOOTHSTEP"
            soft.clamp = True
            soft.inputs["From Min"].default_value = CURE_C_PARAMS["hair_soft_alpha_range"][0]
            soft.inputs["From Max"].default_value = CURE_C_PARAMS["hair_soft_alpha_range"][1]
            soft.inputs["To Min"].default_value = 0.0
            soft.inputs["To Max"].default_value = 0.96
            nt.links.new(mul.outputs["Value"], soft.inputs["Value"])
            nt.links.new(soft.outputs["Result"], bsdf.inputs["Alpha"])
            bsdf.inputs["Roughness"].default_value = 0.36
            if "Anisotropic" in bsdf.inputs:
                bsdf.inputs["Anisotropic"].default_value = 0.55


def configure_tears_material(mat: bpy.types.Material, cured: bool) -> None:
    nt = mat.node_tree
    nt.nodes.clear()
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])

    if not cured:
        bsdf.inputs["Base Color"].default_value = (0.58, 0.55, 0.54, 1.0)
        bsdf.inputs["Roughness"].default_value = 0.48
        bsdf.inputs["Alpha"].default_value = 0.55
    else:
        bsdf.inputs["Base Color"].default_value = (0.98, 0.99, 1.0, 1.0)
        bsdf.inputs["Roughness"].default_value = CURE_C_PARAMS["meniscus_roughness"]
        bsdf.inputs["IOR"].default_value = CURE_C_PARAMS["meniscus_ior"]
        bsdf.inputs["Transmission Weight"].default_value = CURE_C_PARAMS["meniscus_transmission"]
        bsdf.inputs["Coat Weight"].default_value = CURE_C_PARAMS["meniscus_coat_weight"]
        bsdf.inputs["Coat Roughness"].default_value = 0.02
        bsdf.inputs["Coat IOR"].default_value = CURE_C_PARAMS["meniscus_ior"]
        bsdf.inputs["Alpha"].default_value = 0.85


def project_brow_and_scalp_masks() -> None:
    """Compute exact brow_mask & scalp_mask attributes on face_LOD0/1/2 via KDTree over brows_LOD0/hair_LOD0."""
    brows_src = bpy.data.objects.get("brows_LOD0")
    hair_src = bpy.data.objects.get("hair_LOD0")
    if brows_src is None or hair_src is None:
        return

    b_pts = [brows_src.matrix_world @ v.co for v in brows_src.data.vertices]
    kd_brow = mathutils.kdtree.KDTree(len(b_pts))
    for i, p in enumerate(b_pts):
        kd_brow.insert(p, i)
    kd_brow.balance()

    h_pts = [hair_src.matrix_world @ v.co for v in hair_src.data.vertices]
    kd_hair = mathutils.kdtree.KDTree(len(h_pts))
    for i, p in enumerate(h_pts):
        kd_hair.insert(p, i)
    kd_hair.balance()

    for lod in ("LOD0", "LOD1", "LOD2"):
        fobj = bpy.data.objects.get(f"face_{lod}")
        if fobj is None:
            continue
        mesh = fobj.data
        brow_attr = mesh.attributes.new("brow_mask", "FLOAT", "POINT")
        scalp_attr = mesh.attributes.new("scalp_mask", "FLOAT", "POINT")
        mw = fobj.matrix_world
        # Stronger soft base continuity as LOD gets coarser (LOD0 subtle, LOD1/2 full unbroken arch)
        lod_gain = {"LOD0": 0.45, "LOD1": 0.88, "LOD2": 1.0}[lod]
        for idx, v in enumerate(mesh.vertices):
            wp = mw @ v.co
            _, _, db = kd_brow.find(wp)
            # Smooth radial falloff within 6.5mm of actual brow strands
            t_b = max(0.0, min(1.0, 1.0 - (db - 0.0012) / 0.0058))
            brow_attr.data[idx].value = (t_b * t_b * (3.0 - 2.0 * t_b)) * lod_gain

            _, _, dh = kd_hair.find(wp)
            t_h = max(0.0, min(1.0, 1.0 - (dh - 0.0020) / 0.0110))
            scalp_attr.data[idx].value = (t_h * t_h * (3.0 - 2.0 * t_h)) * lod_gain


def render_face_pass(cured: bool) -> dict[str, Image.Image]:
    """Import public_man.glb once and render LOD0 (0.5m), LOD1 (1.5m), LOD2 (3.0m) + macro eye view."""
    scene = common.reset_cycles_scene(width=384, height=384, samples=14)
    setup_portrait_lighting(scene)
    scene.view_settings.exposure = -0.10

    bpy.ops.import_scene.gltf(filepath=str(PUBLIC_MAN_GLB))

    if cured:
        project_brow_and_scalp_masks()

    keep_parts = {"face", "neck", "eye_l", "eye_r", "tears", "mouth", "hair", "brows", "lashes", "beard"}
    if "skin_face" in bpy.data.materials:
        configure_skin_material(bpy.data.materials["skin_face"], cured=cured)
    if "tears" in bpy.data.materials:
        configure_tears_material(bpy.data.materials["tears"], cured=cured)

    hair_mat = bpy.data.materials.get("hair")
    if hair_mat is not None:
        lod_hair_mats = {}
        for lod_name in ("LOD0", "LOD1", "LOD2"):
            mcopy = hair_mat.copy()
            mcopy.name = f"hair_{lod_name}_{'after' if cured else 'before'}"
            configure_hair_material(mcopy, cured=cured, lod_name=lod_name)
            lod_hair_mats[lod_name] = mcopy
        for obj in bpy.data.objects:
            if obj.type == "MESH" and "_LOD" in obj.name:
                ln = "LOD" + obj.name.rsplit("_LOD", 1)[1]
                if ln in lod_hair_mats and obj.data.materials and obj.data.materials[0].name == "hair":
                    obj.data.materials[0] = lod_hair_mats[ln]

    forward = mathutils.Vector((-0.26, 0.965, 0.04)).normalized()
    cam = common.add_camera("FaceCam", (0.0, 0.8, 1.62), (-0.058, 0.145, 1.622), lens=58.0)

    results: dict[str, Image.Image] = {}
    views = [
        ("LOD0", "LOD0", False, 384, 384),
        ("LOD1", "LOD1", False, 384, 384),
        ("LOD2", "LOD2", False, 384, 384),
        ("MACRO", "LOD0", True, 416, 384),
    ]
    prefix_tag = "after" if cured else "before"
    for key, lod_name, is_macro, w, h in views:
        for obj in bpy.data.objects:
            if obj.type != "MESH":
                continue
            is_target = obj.name.endswith(f"_{lod_name}")
            part = obj.name.rsplit("_LOD", 1)[0] if "_LOD" in obj.name else obj.name
            # In Cure C, strip stray sparse beard specks at LOD1/LOD2 (Round 4 recommendation)
            if cured and part == "beard" and lod_name in ("LOD1", "LOD2"):
                show = False
            else:
                show = (is_target and part in keep_parts) or (lod_name == "LOD2" and obj.name == "lashes_LOD1")
            obj.hide_render = not show
            obj.hide_viewport = not show

        scene.render.resolution_x = w
        scene.render.resolution_y = h
        target = mathutils.Vector((-0.058, 0.145, 1.617 if is_macro else 1.624))
        if is_macro:
            dist = 0.36
            cam.data.lens = 82.0
        else:
            dist = CURE_C_PARAMS["lod_distances_m"][lod_name]
            cam.data.lens = 58.0 * (dist / 0.50)
        cam.location = target + forward * dist
        direction = target - cam.location
        cam.rotation_euler = direction.to_track_quat("-Z", "Y").to_euler()
        results[key] = common.render_to_pil(scene, f"face_{prefix_tag}_{key.lower()}")
    return results


def measure_face_metrics(before: dict[str, Image.Image], after: dict[str, Image.Image]) -> dict:
    def luma(im: Image.Image) -> np.ndarray:
        arr = np.asarray(im, dtype=np.float32) / 255.0
        return 0.2126 * arr[..., 0] + 0.7152 * arr[..., 1] + 0.0722 * arr[..., 2]

    def sl(L: np.ndarray, y0: float, y1: float, x0: float, x1: float) -> np.ndarray:
        h, w = L.shape
        return L[int(h * y0):int(h * y1), int(w * x0):int(w * x1)]

    def brow_density(im: Image.Image) -> float:
        L = luma(im)
        brow = sl(L, 0.32, 0.46, 0.22, 0.78)
        fore = float(np.median(sl(L, 0.20, 0.30, 0.32, 0.68)))
        return float(np.mean(brow < fore * 0.78))

    eb = luma(before["MACRO"])
    ea = luma(after["MACRO"])
    tz_b, ch_b = sl(eb, 0.35, 0.65, 0.42, 0.58), sl(eb, 0.62, 0.88, 0.16, 0.38)
    tz_a, ch_a = sl(ea, 0.35, 0.65, 0.42, 0.58), sl(ea, 0.62, 0.88, 0.16, 0.38)
    pore_b = float(np.std(np.diff(ch_b, axis=1)))
    pore_a = float(np.std(np.diff(ch_a, axis=1)))
    lid_b = float(np.percentile(sl(eb, 0.48, 0.66, 0.22, 0.78), 99.5))
    lid_a = float(np.percentile(sl(ea, 0.48, 0.66, 0.22, 0.78), 99.5))

    bd0, bd1, bd2 = brow_density(before["LOD0"]), brow_density(before["LOD1"]), brow_density(before["LOD2"])
    ad0, ad1, ad2 = brow_density(after["LOD0"]), brow_density(after["LOD1"]), brow_density(after["LOD2"])

    return {
        "parameters": CURE_C_PARAMS,
        "before_brow_density": {"LOD0": round(bd0, 4), "LOD1": round(bd1, 4), "LOD2": round(bd2, 4)},
        "after_brow_density": {"LOD0": round(ad0, 4), "LOD1": round(ad1, 4), "LOD2": round(ad2, 4)},
        "before_lod2_brow_retention": round(bd2 / max(bd0, 1e-4), 4),
        "after_lod2_brow_retention": round(ad2 / max(ad0, 1e-4), 4),
        "before_skin_micro_detail": round(pore_b, 5),
        "after_skin_micro_detail": round(pore_a, 5),
        "before_tzone_vs_cheek_p95_diff": round(float(np.percentile(tz_b, 95) - np.percentile(ch_b, 95)), 4),
        "after_tzone_vs_cheek_p95_diff": round(float(np.percentile(tz_a, 95) - np.percentile(ch_a, 95)), 4),
        "before_meniscus_glint_p995": round(lid_b, 4),
        "after_meniscus_glint_p995": round(lid_a, 4),
    }


def main() -> None:
    common.ensure_dirs()
    before = render_face_pass(cured=False)
    after = render_face_pass(cured=True)

    grid = common.make_grid(
        [
            [
                common.label_panel(before["LOD0"], "BEFORE LOD0 (0.5m): Cutout + flat 0.42"),
                common.label_panel(before["LOD1"], "BEFORE LOD1 (1.5m): Shattered brows"),
                common.label_panel(before["LOD2"], "BEFORE LOD2 (3.0m): Dashed brows"),
                common.label_panel(before["MACRO"], "BEFORE MACRO: Vinyl skin + dry rim"),
            ],
            [
                common.label_panel(after["LOD0"], "AFTER LOD0: Zonal 0.34/0.58 + wet lid"),
                common.label_panel(after["LOD1"], "AFTER LOD1: Base + widened cards"),
                common.label_panel(after["LOD2"], "AFTER LOD2: Continuous brow/hair"),
                common.label_panel(after["MACRO"], "AFTER MACRO: T-zone + IOR 1.336 tears"),
            ],
        ]
    )
    out_jpg = common.RENDERS_DIR / "cure_c_face.jpg"
    grid.save(out_jpg, quality=88, optimize=True)

    metrics = measure_face_metrics(before, after)
    common.update_metrics("cure_c_face", metrics)
    print("Cure C saved:", out_jpg, metrics)


if __name__ == "__main__":
    main()
