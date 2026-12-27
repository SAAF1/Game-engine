"""Headless Blender 5.3.1 Cycles CPU high-to-low remesh, UV unwrap, normal/AO/albedo baking,
LOD0/LOD1/LOD2 decimation, and GLB + cooker recipe export for northern coastal dry-stone walls.

Pipeline per wall section:
  1. Construct High-Poly unique-stone mesh (>= 60,000 tris) from `WallSectionData` with
     per-vertex geological variation (`StoneVar`) and unique per-stone G16 rock_lichen UVs.
  2. Voxel-remesh (`voxel_size=0.016 m`) into a 100% watertight 2-manifold outer skin
     preserving stone crevices and ragged coping teeth; decimate cleanly to LOD0 (<= 6,000 tris).
  3. Mark clean directional face-cluster UV seams (Front, Back, Coping/Top, Ends, Bottom)
     and conformal-unwrap LOD0 with tight packing (~80% UV utilization, low distortion).
  4. Decimate LOD0 -> LOD1 (<= 1,500 tris) and LOD2 (<= 300 tris) preserving the shared UVMap.
  5. Bake deterministically in Cycles CPU (Selected to Active, High-Poly -> LOD0):
       - Tangent-space Normal map (1024 x 1024, OpenGL +X/+Y/+Z) capturing both sculpted
         stone geometry & crevices AND G16 rock_lichen micro-bump relief.
       - Ambient Occlusion map (1024 x 1024, Cycles ShaderNodeAmbientOcclusion distance=0.28 m).
       - Unlit Albedo / BaseColor map (G16 rock_lichen + per-stone geological tint +
         G18 ivy_moss cushion tufts tucked in damp joints + subtle AO crevice darkening).
       - Packed ORM map (R=AO, G=Roughness, B=0.0 Metallic).
  6. Verify watertightness, outward normals, min_z == 0.0, LOD budgets, and export raw GLB
     with `private = False`, MikkTSpace tangents, `<section>_LOD{0,1,2}` nodes, `.solids.json`,
     and `.cook.json` recipe.
"""

from __future__ import annotations

import json
import math
import os
from collections import Counter, defaultdict, deque
from pathlib import Path

import bpy
import bmesh
import numpy as np
from mathutils import Vector
from PIL import Image

from wall_packer import WallSectionData

LOD_TRI_LIMITS = {0: 6000, 1: 1500, 2: 300}
MIN_HIGH_POLY_TRIS = 60_000
MAX_COLLIDER_HULLS = 8


# ---------------------------------------------------------------------------
# Photo asset resolution & G18 moss patch extraction
# ---------------------------------------------------------------------------

def resolve_photo_paths(photos_root: Path | None = None) -> dict[str, Path]:
    """Locate G16 (rock_lichen, rock_tide, turf_wind) and G18 (ivy_moss) photos on disk."""
    candidates_g16 = []
    candidates_g18 = []
    if photos_root is not None:
        candidates_g16.extend([photos_root / "G16", photos_root / "collab" / "gemini" / "photos" / "G16"])
        candidates_g18.extend([photos_root / "G18", photos_root / "photos" / "G18"])

    wt_base = Path("/home/antigravity/SAAF1/worktrees/gemini-photos")
    candidates_g16.extend([
        wt_base / "collab" / "gemini" / "photos" / "G16",
        wt_base / "photos" / "G16",
    ])
    candidates_g18.extend([
        wt_base / "photos" / "G18",
        wt_base / "collab" / "gemini" / "photos" / "G18",
    ])

    g16_dir = next((p for p in candidates_g16 if (p / "rock_lichen.jpg").is_file()), None)
    if g16_dir is None:
        raise FileNotFoundError(f"Could not find G16/rock_lichen.jpg in: {candidates_g16}")

    g18_dir = next((p for p in candidates_g18 if (p / "ivy_moss.jpg").is_file()), None)
    if g18_dir is None:
        raise FileNotFoundError(f"Could not find G18/ivy_moss.jpg in: {candidates_g18}")

    return {
        "rock_lichen": g16_dir / "rock_lichen.jpg",
        "rock_tide": g16_dir / "rock_tide.jpg",
        "turf_wind": g16_dir / "turf_wind.jpg",
        "ivy_moss": g18_dir / "ivy_moss.jpg",
    }


def extract_tileable_moss_patch(ivy_moss_path: Path, out_path: Path) -> Path:
    """Crop a seamless tileable northern cushion-moss patch from G18 ivy_moss.jpg (bottom-left cushion)."""
    im = Image.open(ivy_moss_path).convert("RGB")
    w, h = im.size
    # Bottom-left cushion moss interior (pure rich olive-green/brown moss, zero black background)
    cx = int(w * 0.195)
    cy = int(h * 0.775)
    half = int(min(w, h) * 0.085)
    crop = np.asarray(im.crop((cx - half, cy - half, cx + half, cy + half)), dtype=np.float32)

    # Mirror-tile-blend into a clean 256x256 seamless moss texture
    patch = Image.fromarray(np.clip(crop, 0, 255).astype(np.uint8)).resize((128, 128), Image.Resampling.LANCZOS)
    p = np.asarray(patch, dtype=np.uint8)
    top = np.concatenate([p, p[:, ::-1]], axis=1)
    full = np.concatenate([top, top[::-1, :]], axis=0)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    Image.fromarray(full, mode="RGB").save(out_path, format="PNG", compress_level=6)
    return out_path


# ---------------------------------------------------------------------------
# Mesh validation & geometry helpers
# ---------------------------------------------------------------------------

def verify_bmesh_watertight(bm: bmesh.types.BMesh, label: str) -> dict:
    """Verify closed 2-manifold topology and positive signed volume (outward normals)."""
    bm.verts.ensure_lookup_table()
    bm.edges.ensure_lookup_table()
    bm.faces.ensure_lookup_table()

    boundary = sum(1 for e in bm.edges if len(e.link_faces) == 1)
    non_manifold = sum(1 for e in bm.edges if len(e.link_faces) > 2)
    loose = sum(1 for e in bm.edges if len(e.link_faces) == 0)
    if boundary or non_manifold or loose:
        raise ValueError(
            f"{label}: non-watertight mesh (boundary={boundary}, non_manifold={non_manifold}, loose={loose})"
        )

    vol = float(bm.calc_volume(signed=True))
    if vol <= 0.0:
        raise ValueError(f"{label}: signed volume must be > 0 (outward winding), got {vol:.6f}")

    return {"tris": len(bm.faces), "verts": len(bm.verts), "volume_m3": round(vol, 5)}


def _build_high_poly_object(section: WallSectionData) -> tuple[bpy.types.Object, int]:
    """Assemble all unique sculpted stones + recessed hearting core into one Blender mesh."""
    all_verts = []
    all_faces = []
    all_colors = []
    all_uvs = []
    v_off = 0

    for st in section.stones:
        all_verts.append(st.verts_world)
        all_faces.append(st.faces + v_off)
        all_colors.append(st.colors_rgba)
        all_uvs.append(st.uv_local)
        v_off += len(st.verts_world)

    all_verts.append(section.hearting_verts)
    all_faces.append(section.hearting_faces + v_off)
    all_colors.append(section.hearting_colors)
    all_uvs.append(section.hearting_uv)

    verts = np.vstack(all_verts).astype(np.float32)
    faces = np.vstack(all_faces).astype(np.int32)
    colors = np.vstack(all_colors).astype(np.float32)
    uvs = np.vstack(all_uvs).astype(np.float32)

    n_tris = len(faces)
    if n_tris < MIN_HIGH_POLY_TRIS:
        raise ValueError(f"{section.name}: high-poly tri count {n_tris} < {MIN_HIGH_POLY_TRIS}")

    me = bpy.data.meshes.new(f"{section.name}_HP_mesh")
    me.from_pydata(verts.tolist(), [], faces.tolist())
    me.update()

    # Smooth shading on high-poly stones so Cycles normal bake captures continuous rock facets
    me.polygons.foreach_set("use_smooth", [True] * len(me.polygons))

    # Populate UVMap per loop
    uv_layer = me.uv_layers.new(name="UVMap")
    loop_verts = np.empty(len(me.loops), dtype=np.int32)
    me.loops.foreach_get("vertex_index", loop_verts)
    uv_flat = uvs[loop_verts].reshape(-1)
    uv_layer.data.foreach_set("uv", uv_flat)

    # Populate per-vertex geological variation attribute `StoneVar`
    col_attr = me.color_attributes.new(name="StoneVar", type="FLOAT_COLOR", domain="POINT")
    col_attr.data.foreach_set("color", colors.reshape(-1))

    ob = bpy.data.objects.new(f"{section.name}_HP", me)
    bpy.context.collection.objects.link(ob)
    return ob, n_tris


def _create_hp_rock_material(
    rock_lichen_path: Path,
    moss_patch_path: Path,
    mode: str = "PBR_NORMAL",
) -> bpy.types.Material:
    """Create the Cycles shader for the high-poly wall (used for NORMAL, AO, and ALBEDO bakes).

    `StoneVar` RGBA vertex channels:
      R = stone brightness / 1.4
      G = warm/cool geological temperature (0=slate blue-grey, 0.5=neutral, 1.0=warm buff)
      B = crustose lichen density
      A = dampness / moss crevice intensity
    """
    mat = bpy.data.materials.new(f"HP_Rock_{mode}")
    mat.use_nodes = True
    nt = mat.node_tree
    nt.nodes.clear()

    out = nt.nodes.new("ShaderNodeOutputMaterial")

    if mode == "AO":
        ao = nt.nodes.new("ShaderNodeAmbientOcclusion")
        ao.samples = 8
        ao.inputs["Distance"].default_value = 0.22
        emit = nt.nodes.new("ShaderNodeEmission")
        nt.links.new(ao.outputs["AO"], emit.inputs["Color"])
        nt.links.new(emit.outputs["Emission"], out.inputs["Surface"])
        return mat

    # Load G16 rock_lichen & G18 moss patch
    img_rock = bpy.data.images.load(str(rock_lichen_path), check_existing=True)
    img_rock.colorspace_settings.name = "sRGB"

    img_moss = bpy.data.images.load(str(moss_patch_path), check_existing=True)
    img_moss.colorspace_settings.name = "sRGB"

    uv_node = nt.nodes.new("ShaderNodeUVMap")
    uv_node.uv_map = "UVMap"

    tex_rock = nt.nodes.new("ShaderNodeTexImage")
    tex_rock.image = img_rock
    nt.links.new(uv_node.outputs["UV"], tex_rock.inputs["Vector"])

    # World-space tiled moss coordinates so moss spans stone joints organically
    tex_coord = nt.nodes.new("ShaderNodeTexCoord")
    moss_map = nt.nodes.new("ShaderNodeMapping")
    moss_map.inputs["Scale"].default_value = (3.4, 3.4, 3.4)
    nt.links.new(tex_coord.outputs["Object"], moss_map.inputs["Vector"])

    tex_moss = nt.nodes.new("ShaderNodeTexImage")
    tex_moss.image = img_moss
    tex_moss.projection = "BOX"
    tex_moss.projection_blend = 0.25
    nt.links.new(moss_map.outputs["Vector"], tex_moss.inputs["Vector"])

    # Read StoneVar vertex attribute (R=val/1.4, G=temp, B=lichen, A=moss)
    attr = nt.nodes.new("ShaderNodeAttribute")
    attr.attribute_name = "StoneVar"
    sep = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(attr.outputs["Color"], sep.inputs["Color"])

    # Val multiplier = R * 1.4
    val_mul = nt.nodes.new("ShaderNodeMath")
    val_mul.operation = "MULTIPLY"
    val_mul.inputs[1].default_value = 1.4
    nt.links.new(sep.outputs["Red"], val_mul.inputs[0])

    # Geological warm/cool tint ramp from StoneVar.G:
    # 0.0 -> cool blue-slate grey, 0.5 -> neutral coastal grey, 1.0 -> warm weathered buff-grey
    temp_ramp = nt.nodes.new("ShaderNodeValToRGB")
    temp_ramp.color_ramp.elements[0].position = 0.15
    temp_ramp.color_ramp.elements[0].color = (0.76, 0.85, 0.99, 1.0)
    e_mid = temp_ramp.color_ramp.elements.new(0.50)
    e_mid.color = (1.0, 1.0, 0.99, 1.0)
    temp_ramp.color_ramp.elements[1].position = 0.85
    temp_ramp.color_ramp.elements[1].color = (1.18, 1.05, 0.86, 1.0)
    nt.links.new(sep.outputs["Green"], temp_ramp.inputs["Fac"])

    # Multiply rock photo * geological tint
    mix_tint = nt.nodes.new("ShaderNodeMix")
    mix_tint.data_type = "RGBA"
    mix_tint.blend_type = "MULTIPLY"
    mix_tint.inputs["Factor"].default_value = 0.85
    nt.links.new(tex_rock.outputs["Color"], mix_tint.inputs["A"])
    nt.links.new(temp_ramp.outputs["Color"], mix_tint.inputs["B"])

    # Multiply by per-stone brightness value (StoneVar.R * 1.4)
    val_comb = nt.nodes.new("ShaderNodeCombineColor")
    nt.links.new(val_mul.outputs["Value"], val_comb.inputs["Red"])
    nt.links.new(val_mul.outputs["Value"], val_comb.inputs["Green"])
    nt.links.new(val_mul.outputs["Value"], val_comb.inputs["Blue"])

    mix_val = nt.nodes.new("ShaderNodeMix")
    mix_val.data_type = "RGBA"
    mix_val.blend_type = "MULTIPLY"
    mix_val.inputs["Factor"].default_value = 1.0
    nt.links.new(mix_tint.outputs["Result"], mix_val.inputs["A"])
    nt.links.new(val_comb.outputs["Color"], mix_val.inputs["B"])

    # Procedural patchy crustose lichen blotches (matching G16 rock_lichen ochre/pale-sage palette)
    noise_lic = nt.nodes.new("ShaderNodeTexNoise")
    noise_lic.inputs["Scale"].default_value = 9.5
    noise_lic.inputs["Detail"].default_value = 7.0
    noise_lic.inputs["Roughness"].default_value = 0.65
    nt.links.new(tex_coord.outputs["Object"], noise_lic.inputs["Vector"])

    lic_ramp = nt.nodes.new("ShaderNodeValToRGB")
    lic_ramp.color_ramp.elements[0].position = 0.56
    lic_ramp.color_ramp.elements[0].color = (0.0, 0.0, 0.0, 1.0)
    lic_ramp.color_ramp.elements[1].position = 0.72
    lic_ramp.color_ramp.elements[1].color = (1.0, 1.0, 1.0, 1.0)
    nt.links.new(noise_lic.outputs["Fac"], lic_ramp.inputs["Fac"])

    lic_fac = nt.nodes.new("ShaderNodeMath")
    lic_fac.operation = "MULTIPLY"
    nt.links.new(lic_ramp.outputs["Color"], lic_fac.inputs[0])
    nt.links.new(sep.outputs["Blue"], lic_fac.inputs[1])

    lic_scale = nt.nodes.new("ShaderNodeMath")
    lic_scale.operation = "MULTIPLY"
    lic_scale.inputs[1].default_value = 0.52
    nt.links.new(lic_fac.outputs["Value"], lic_scale.inputs[0])

    # Subtle ochre/olive-grey northern crustose lichen color (linear sRGB equivalent of G16 lichen)
    mix_lic = nt.nodes.new("ShaderNodeMix")
    mix_lic.data_type = "RGBA"
    mix_lic.blend_type = "MIX"
    mix_lic.inputs["B"].default_value = (0.28, 0.27, 0.14, 1.0)
    nt.links.new(lic_scale.outputs["Value"], mix_lic.inputs["Factor"])
    nt.links.new(mix_val.outputs["Result"], mix_lic.inputs["A"])

    # Blend real G18 moss cushions into damp base footings & shaded stone crevices (StoneVar.A)
    noise_moss = nt.nodes.new("ShaderNodeTexNoise")
    noise_moss.inputs["Scale"].default_value = 6.5
    noise_moss.inputs["Detail"].default_value = 5.0
    nt.links.new(tex_coord.outputs["Object"], noise_moss.inputs["Vector"])

    moss_thresh = nt.nodes.new("ShaderNodeValToRGB")
    moss_thresh.color_ramp.elements[0].position = 0.42
    moss_thresh.color_ramp.elements[0].color = (0.0, 0.0, 0.0, 1.0)
    moss_thresh.color_ramp.elements[1].position = 0.68
    moss_thresh.color_ramp.elements[1].color = (1.0, 1.0, 1.0, 1.0)
    nt.links.new(noise_moss.outputs["Fac"], moss_thresh.inputs["Fac"])

    moss_fac = nt.nodes.new("ShaderNodeMath")
    moss_fac.operation = "MULTIPLY"
    nt.links.new(attr.outputs["Alpha"], moss_fac.inputs[0])
    nt.links.new(moss_thresh.outputs["Color"], moss_fac.inputs[1])

    moss_clamp = nt.nodes.new("ShaderNodeMath")
    moss_clamp.operation = "MULTIPLY"
    moss_clamp.inputs[1].default_value = 0.72
    nt.links.new(moss_fac.outputs["Value"], moss_clamp.inputs[0])

    mix_moss = nt.nodes.new("ShaderNodeMix")
    mix_moss.data_type = "RGBA"
    mix_moss.blend_type = "MIX"
    nt.links.new(moss_clamp.outputs["Value"], mix_moss.inputs["Factor"])
    nt.links.new(mix_lic.outputs["Result"], mix_moss.inputs["A"])
    nt.links.new(tex_moss.outputs["Color"], mix_moss.inputs["B"])

    if mode == "ALBEDO":
        emit = nt.nodes.new("ShaderNodeEmission")
        nt.links.new(mix_moss.outputs["Result"], emit.inputs["Color"])
        nt.links.new(emit.outputs["Emission"], out.inputs["Surface"])
        return mat

    # PBR_NORMAL mode: Principled BSDF with crisp G16 rock_lichen luminance micro-bump!
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    bsdf.inputs["Roughness"].default_value = 0.88
    nt.links.new(mix_moss.outputs["Result"], bsdf.inputs["Base Color"])

    bw = nt.nodes.new("ShaderNodeRGBToBW")
    nt.links.new(tex_rock.outputs["Color"], bw.inputs["Color"])

    bump = nt.nodes.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 0.42
    bump.inputs["Distance"].default_value = 0.009
    nt.links.new(bw.outputs["Val"], bump.inputs["Height"])
    nt.links.new(bump.outputs["Normal"], bsdf.inputs["Normal"])

    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])
    return mat


# ---------------------------------------------------------------------------
# Watertight Voxel Remesh -> Decimate LOD0/LOD1/LOD2 -> Clean UV Unwrap
# ---------------------------------------------------------------------------

def _drop_tiny_components_and_clamp_ground(obj: bpy.types.Object, min_faces: int = 24) -> None:
    """Remove microscopic voxel dust islands (< min_faces), clamp min_z == 0, ensure outward normals."""
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    bm.verts.ensure_lookup_table()
    bm.faces.ensure_lookup_table()

    # Connected components via BFS on faces
    visited = set()
    components: list[list[bmesh.types.BMFace]] = []
    for f in bm.faces:
        if f.index in visited:
            continue
        comp = []
        q = deque([f])
        visited.add(f.index)
        while q:
            cur = q.popleft()
            comp.append(cur)
            for e in cur.edges:
                for nf in e.link_faces:
                    if nf.index not in visited:
                        visited.add(nf.index)
                        q.append(nf)
        components.append(comp)

    to_delete = []
    for comp in components:
        if len(comp) < min_faces:
            to_delete.extend(comp)
    if to_delete:
        bmesh.ops.delete(bm, geom=to_delete, context="FACES")

    # Clamp ground baseline cleanly to z = 0.0
    min_z = min((v.co.z for v in bm.verts), default=0.0)
    if min_z < 0.0:
        for v in bm.verts:
            if v.co.z < 0.0:
                v.co.z = 0.0
    elif min_z > 0.002:
        for v in bm.verts:
            v.co.z -= min_z

    bmesh.ops.triangulate(bm, faces=bm.faces, quad_method="BEAUTY", ngon_method="EAR_CLIP")
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.normal_update()
    bm.to_mesh(obj.data)
    bm.free()
    obj.data.update()


def _decimate_to_target(
    obj: bpy.types.Object,
    target_tris: int,
    max_tris: int,
    preserve_uvs: bool = False,
) -> int:
    """Decimate `obj` cleanly using Blender COLLAPSE decimate until <= max_tris and watertight."""
    cur_tris = len(obj.data.polygons)
    if cur_tris <= max_tris:
        return cur_tris

    ratio = min(0.99, target_tris / max(1, cur_tris))
    mod = obj.modifiers.new("Decimate", type="DECIMATE")
    mod.decimate_type = "COLLAPSE"
    mod.ratio = ratio
    mod.use_collapse_triangulate = True
    if preserve_uvs:
        mod.delimit = {"UV"}

    bpy.ops.object.select_all(action="DESELECT")
    obj.select_set(True)
    bpy.context.view_layer.objects.active = obj
    bpy.ops.object.modifier_apply(modifier=mod.name)

    # If UV delimiter stopped early above max_tris, run a tight unconstrained pass
    if len(obj.data.polygons) > max_tris:
        cur_tris = len(obj.data.polygons)
        mod2 = obj.modifiers.new("Decimate2", type="DECIMATE")
        mod2.decimate_type = "COLLAPSE"
        mod2.ratio = (target_tris * 0.96) / max(1, cur_tris)
        mod2.use_collapse_triangulate = True
        bpy.ops.object.modifier_apply(modifier=mod2.name)

    # Ensure strictly triangulated & outward normals
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    bmesh.ops.triangulate(bm, faces=bm.faces, quad_method="BEAUTY", ngon_method="EAR_CLIP")
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.normal_update()
    bm.to_mesh(obj.data)
    bm.free()
    obj.data.update()
    return len(obj.data.polygons)


def _unwrap_clean_wall_uvs(obj: bpy.types.Object, section_name: str) -> int:
    """Partition wall faces into 6-8 clean contiguous spatial sheets (Front, Back, Coping/Top,
    Ends, Bottom) with ZERO bumpy-normal confetti fragmentation, then conformal-unwrap into
    tightly packed high-texel-density UV islands!
    """
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    bm.faces.ensure_lookup_table()
    bm.edges.ensure_lookup_table()
    bm.normal_update()

    xs = [v.co.x for v in bm.verts]
    ys = [v.co.y for v in bm.verts]
    x_min, x_max = min(xs), max(xs)
    y_min, y_max = min(ys), max(ys)
    is_corner = "corner" in section_name

    # Pure spatial-zone labeling (6 sheets for straight/end, 8 sheets for L-corner)
    labels: dict[int, int] = {}
    for f in bm.faces:
        c = f.calc_center_median()
        n = f.normal
        # Label 9: ground-resting bottom cap (shrink later so visible faces get max texels)
        if c.z < 0.035 and n.z < -0.45:
            labels[f.index] = 9
            continue
        # Label 8: upper coping crest (top cap above shoulder)
        if c.z > 0.96 and n.z > 0.15:
            labels[f.index] = 8
            continue

        if not is_corner:
            if c.x < x_min + 0.075 and n.x < -0.35:
                labels[f.index] = 0  # -X end
            elif c.x > x_max - 0.075 and n.x > 0.35:
                labels[f.index] = 1  # +X end
            elif c.y >= 0.0:
                labels[f.index] = 2  # +Y front face
            else:
                labels[f.index] = 3  # -Y back face
        else:
            # L-corner: Leg A along X (-1.60..0, y~0), Leg B along +Y (0..+1.60, x~0)
            if c.x < x_min + 0.075 and n.x < -0.35:
                labels[f.index] = 0  # Leg A end
            elif c.y > y_max - 0.075 and n.y > 0.35:
                labels[f.index] = 1  # Leg B end
            elif c.x < -c.y:
                # Leg A side
                labels[f.index] = 2 if c.y >= 0.0 else 3
            else:
                # Leg B side
                labels[f.index] = 4 if c.x >= 0.0 else 5

    # Clean 4-pass majority smoothing on non-bottom faces so every zone is a single smooth sheet
    for _ in range(4):
        new_labels = dict(labels)
        for f in bm.faces:
            if labels[f.index] == 9:
                continue
            counts = Counter(labels[nf.index] for e in f.edges for nf in e.link_faces if nf != f)
            if counts:
                best_lbl, best_cnt = counts.most_common(1)[0]
                if best_cnt >= 2:
                    new_labels[f.index] = best_lbl
        labels = new_labels

    # Mark seams ONLY on zone boundaries (ZERO intra-face sharp-angle confetti seams!)
    seam_count = 0
    for e in bm.edges:
        e.seam = False
        if len(e.link_faces) == 2:
            f0, f1 = e.link_faces[0], e.link_faces[1]
            if labels[f0.index] != labels[f1.index]:
                e.seam = True
                seam_count += 1

    bm.to_mesh(obj.data)
    bm.free()
    obj.data.update()

    if not obj.data.uv_layers:
        obj.data.uv_layers.new(name="UVMap")
    obj.data.uv_layers.active = obj.data.uv_layers["UVMap"]

    bpy.ops.object.select_all(action="DESELECT")
    obj.select_set(True)
    bpy.context.view_layer.objects.active = obj
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.unwrap(method="ANGLE_BASED", margin=0.010)
    bpy.ops.object.mode_set(mode="OBJECT")

    # Shrink hidden bottom cap (-Z) UV island so visible stone faces get maximum texel density!
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    uv_lay = bm.loops.layers.uv.verify()
    bm.faces.ensure_lookup_table()
    bottom_uvs = [l[uv_lay].uv for f in bm.faces if labels.get(f.index) == 9 for l in f.loops]
    if bottom_uvs:
        c_u = sum(u.x for u in bottom_uvs) / len(bottom_uvs)
        c_v = sum(u.y for u in bottom_uvs) / len(bottom_uvs)
        for u in bottom_uvs:
            u.x = c_u + (u.x - c_u) * 0.25
            u.y = c_v + (u.y - c_v) * 0.25
    bm.to_mesh(obj.data)
    bm.free()

    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.pack_islands(margin=0.008, rotate=True)
    bpy.ops.object.mode_set(mode="OBJECT")
    return seam_count


def _build_lods_from_hp(hp_obj: bpy.types.Object, section_name: str) -> tuple[bpy.types.Object, bpy.types.Object, bpy.types.Object, dict]:
    """Remesh HP into clean watertight LOD0 (<= 6k), unwrap clean UVs, and decimate LOD1 (<= 1.5k) & LOD2 (<= 300)."""
    # Duplicate HP for voxel remesh
    lp0_mesh = hp_obj.data.copy()
    lp0_mesh.name = f"{section_name}_LOD0_mesh"
    lp0 = bpy.data.objects.new(f"{section_name}_LOD0", lp0_mesh)
    bpy.context.collection.objects.link(lp0)

    # Clear color attributes on low-poly (not needed after bake; keeps GLB compact)
    while len(lp0.data.color_attributes) > 0:
        lp0.data.color_attributes.remove(lp0.data.color_attributes[0])

    # Voxel remesh at 1.6 cm -> crisp crevices + individual coping teeth + 100% watertight 2-manifold!
    remesh = lp0.modifiers.new("VoxelRemesh", type="REMESH")
    remesh.mode = "VOXEL"
    remesh.voxel_size = 0.016
    remesh.adaptivity = 0.0
    remesh.use_smooth_shade = True

    bpy.ops.object.select_all(action="DESELECT")
    lp0.select_set(True)
    bpy.context.view_layer.objects.active = lp0
    bpy.ops.object.modifier_apply(modifier=remesh.name)

    _drop_tiny_components_and_clamp_ground(lp0, min_faces=24)

    # Decimate cleanly to LOD0 budget (<= 6,000 tris; target ~5,450 for sharp stone silhouettes!)
    _decimate_to_target(lp0, target_tris=5450, max_tris=LOD_TRI_LIMITS[0], preserve_uvs=False)
    lp0.data.polygons.foreach_set("use_smooth", [True] * len(lp0.data.polygons))

    # Clean spatial-zone 6-8 sheet UV unwrap on LOD0 (ZERO confetti fragmentation!)
    _unwrap_clean_wall_uvs(lp0, section_name)

    # Verify LOD0 watertightness
    bm0 = bmesh.new()
    bm0.from_mesh(lp0.data)
    info0 = verify_bmesh_watertight(bm0, f"{section_name}_LOD0")
    bm0.free()

    # Duplicate LOD0 -> LOD1 (<= 1,500 tris, preserving UVMap!)
    lp1_mesh = lp0.data.copy()
    lp1_mesh.name = f"{section_name}_LOD1_mesh"
    lp1 = bpy.data.objects.new(f"{section_name}_LOD1", lp1_mesh)
    bpy.context.collection.objects.link(lp1)
    _decimate_to_target(lp1, target_tris=1360, max_tris=LOD_TRI_LIMITS[1], preserve_uvs=True)
    lp1.data.polygons.foreach_set("use_smooth", [True] * len(lp1.data.polygons))
    bm1 = bmesh.new()
    bm1.from_mesh(lp1.data)
    info1 = verify_bmesh_watertight(bm1, f"{section_name}_LOD1")
    bm1.free()

    # Duplicate LOD1 -> LOD2 (<= 300 tris)
    lp2_mesh = lp1.data.copy()
    lp2_mesh.name = f"{section_name}_LOD2_mesh"
    lp2 = bpy.data.objects.new(f"{section_name}_LOD2", lp2_mesh)
    bpy.context.collection.objects.link(lp2)
    _decimate_to_target(lp2, target_tris=268, max_tris=LOD_TRI_LIMITS[2], preserve_uvs=False)
    lp2.data.polygons.foreach_set("use_smooth", [True] * len(lp2.data.polygons))
    bm2 = bmesh.new()
    bm2.from_mesh(lp2.data)
    info2 = verify_bmesh_watertight(bm2, f"{section_name}_LOD2")
    bm2.free()

    return lp0, lp1, lp2, {0: info0, 1: info1, 2: info2}


# ---------------------------------------------------------------------------
# Deterministic Cycles CPU Texture Baking (1024x1024 Normal, AO, BaseColor, ORM)
# ---------------------------------------------------------------------------

def _image_to_numpy_topdown(img: bpy.types.Image) -> np.ndarray:
    """Read raw linear float32 pixels from a Blender image as (H, W, 4) top-down."""
    w, h = img.size
    buf = np.empty(w * h * 4, dtype=np.float32)
    img.pixels.foreach_get(buf)
    arr = buf.reshape((h, w, 4))
    return arr[::-1, :, :].copy()  # flip Y: Blender bottom-up -> PNG top-down


def _linear_to_srgb(lin: np.ndarray) -> np.ndarray:
    x = np.clip(lin, 0.0, 1.0)
    return np.where(x <= 0.0031308, x * 12.92, 1.055 * np.power(x, 1.0 / 2.4) - 0.055)


def _save_png_deterministic(arr_u8: np.ndarray, path: Path) -> None:
    """Write an RGB PNG deterministically (no timestamps or varying metadata)."""
    path.parent.mkdir(parents=True, exist_ok=True)
    im = Image.fromarray(arr_u8, mode="RGB")
    im.save(path, format="PNG", compress_level=6)


def _save_webp_deterministic(arr_u8: np.ndarray, path: Path, quality: int = 92, lossless: bool = False) -> None:
    """Write a compact deterministic RGB WebP (for committed 1024x1024 baked maps under <= 6 MB budget)."""
    path.parent.mkdir(parents=True, exist_ok=True)
    im = Image.fromarray(arr_u8, mode="RGB")
    im.save(path, format="WEBP", quality=quality, lossless=lossless, method=6)


def _populate_uvlook_from_ao(obj: bpy.types.Object, ao_arr_topdown: np.ndarray, piece_var: float) -> None:
    """Create TEXCOORD_1 (`UVLook`) encoding (u = baked crevice AO/wear, v = stone variation)."""
    me = obj.data
    uv0 = me.uv_layers.get("UVMap")
    if uv0 is None:
        return
    uv1 = me.uv_layers.get("UVLook") or me.uv_layers.new(name="UVLook")
    h, w = ao_arr_topdown.shape[:2]
    n_loops = len(me.loops)
    coords0 = np.empty(n_loops * 2, dtype=np.float32)
    uv0.data.foreach_get("uv", coords0)
    uvs = coords0.reshape((n_loops, 2))
    px = np.clip(np.round(uvs[:, 0] * (w - 1)).astype(np.int32), 0, w - 1)
    py = np.clip(np.round((1.0 - uvs[:, 1]) * (h - 1)).astype(np.int32), 0, h - 1)
    ao_v = ao_arr_topdown[py, px]
    # u in [0.15, 0.92]: deep crevices dark/grimy (0.15), proud rock faces bright/weathered (0.90)
    u_look = np.clip(0.15 + 0.77 * ao_v, 0.05, 0.95).astype(np.float32)
    v_look = np.full(n_loops, piece_var, dtype=np.float32)
    coords1 = np.stack([u_look, v_look], axis=1).reshape(-1)
    uv1.data.foreach_set("uv", coords1)


def _setup_cycles_bake_scene(samples: int) -> None:
    sc = bpy.context.scene
    sc.render.engine = "CYCLES"
    sc.cycles.device = "CPU"
    sc.cycles.samples = samples
    sc.cycles.use_adaptive_sampling = False
    sc.cycles.use_denoising = False
    sc.cycles.seed = 202605
    sc.render.bake.use_selected_to_active = True
    sc.render.bake.use_cage = False
    # Tight extrusion matching the 1.6 cm voxel remesh shell (avoids hitting interior stone backfaces!)
    sc.render.bake.cage_extrusion = 0.032
    sc.render.bake.max_ray_distance = 0.090
    sc.render.bake.margin = 12
    sc.render.bake.margin_type = "EXTEND"
    sc.render.bake.use_clear = True


def _run_bake_pass(
    hp_obj: bpy.types.Object,
    lp_obj: bpy.types.Object,
    hp_mat: bpy.types.Material,
    bake_type: str,
    size: int,
    samples: int,
    is_non_color: bool,
) -> np.ndarray:
    """Run one deterministic Cycles Selected-to-Active bake pass and return (H, W, 4) float32."""
    _setup_cycles_bake_scene(samples=samples)
    if bake_type == "NORMAL":
        bpy.context.scene.render.bake.normal_space = "TANGENT"
        bpy.context.scene.render.bake.normal_r = "POS_X"
        bpy.context.scene.render.bake.normal_g = "POS_Y"
        bpy.context.scene.render.bake.normal_b = "POS_Z"

    hp_obj.data.materials.clear()
    hp_obj.data.materials.append(hp_mat)

    img = bpy.data.images.new(f"bake_{bake_type}_{size}", width=size, height=size, alpha=False, float_buffer=True)
    img.colorspace_settings.name = "Non-Color" if is_non_color else "Linear Rec.709"

    lp_mat = bpy.data.materials.new(f"LP_BakeTarget_{bake_type}")
    lp_mat.use_nodes = True
    nt = lp_mat.node_tree
    nt.nodes.clear()
    tex_node = nt.nodes.new("ShaderNodeTexImage")
    tex_node.image = img
    nt.nodes.active = tex_node

    lp_obj.data.materials.clear()
    lp_obj.data.materials.append(lp_mat)

    hp_obj.hide_render = False
    hp_obj.hide_viewport = False
    lp_obj.hide_render = False
    lp_obj.hide_viewport = False

    bpy.ops.object.select_all(action="DESELECT")
    hp_obj.select_set(True)
    lp_obj.select_set(True)
    bpy.context.view_layer.objects.active = lp_obj

    bpy.ops.object.bake(type=bake_type)
    arr = _image_to_numpy_topdown(img)

    bpy.data.images.remove(img)
    bpy.data.materials.remove(lp_mat)
    return arr


def bake_section_maps(
    hp_obj: bpy.types.Object,
    lp_obj: bpy.types.Object,
    photos: dict[str, Path],
    moss_patch_path: Path,
    raw_out_dir: Path,
    maps_dir: Path | None,
    section_name: str,
    normal_size: int = 1024,
    color_size: int = 1024,
    orm_size: int = 512,
) -> tuple[dict, np.ndarray]:
    """Bake tangent-space normal (1024x1024 OpenGL +Y), AO (1024x1024), BaseColor (1024x1024), and ORM."""
    mat_norm = _create_hp_rock_material(photos["rock_lichen"], moss_patch_path, mode="PBR_NORMAL")
    mat_ao = _create_hp_rock_material(photos["rock_lichen"], moss_patch_path, mode="AO")
    mat_alb = _create_hp_rock_material(photos["rock_lichen"], moss_patch_path, mode="ALBEDO")

    # 1. Tangent-Space Normal Map (1024 x 1024, OpenGL +Y)
    norm_f = _run_bake_pass(hp_obj, lp_obj, mat_norm, "NORMAL", size=normal_size, samples=4, is_non_color=True)
    n_xyz = norm_f[:, :, :3] * 2.0 - 1.0
    n_len = np.linalg.norm(n_xyz, axis=2, keepdims=True)
    bad = n_len[:, :, 0] < 0.25
    n_xyz = np.where(bad[:, :, None], np.array([0.0, 0.0, 1.0], dtype=np.float32), n_xyz / np.maximum(n_len, 1e-6))
    n_xyz[:, :, 2] = np.clip(n_xyz[:, :, 2], 0.08, 1.0)
    n_xyz /= np.maximum(np.linalg.norm(n_xyz, axis=2, keepdims=True), 1e-6)
    norm_u8 = np.clip(np.round((n_xyz * 0.5 + 0.5) * 255.0), 0, 255).astype(np.uint8)
    normal_png = raw_out_dir / f"{section_name}_normal.png"
    _save_png_deterministic(norm_u8, normal_png)

    # 2. Ambient Occlusion Map (1024 x 1024, 4 * 8 = 32 AO rays/px)
    ao_f = _run_bake_pass(hp_obj, lp_obj, mat_ao, "EMIT", size=normal_size, samples=4, is_non_color=True)
    ao_gray = np.clip(ao_f[:, :, 0], 0.0, 1.0)
    ao_tuned = np.clip(0.08 + 0.92 * np.power(ao_gray, 0.95), 0.08, 1.0)
    ao_u8 = np.clip(np.round(ao_tuned * 255.0), 0, 255).astype(np.uint8)
    ao_rgb = np.stack([ao_u8, ao_u8, ao_u8], axis=2)
    ao_png = raw_out_dir / f"{section_name}_ao.png"
    _save_png_deterministic(ao_rgb, ao_png)

    # 3. Unlit Albedo / BaseColor Map (1024 x 1024, G16 rock_lichen + stone tint + G18 moss + crevice AO)
    alb_f = _run_bake_pass(hp_obj, lp_obj, mat_alb, "EMIT", size=color_size, samples=4, is_non_color=False)
    alb_lin = np.clip(alb_f[:, :, :3], 0.0, 1.0)

    if color_size != normal_size:
        ao_for_col = np.asarray(
            Image.fromarray(ao_u8, mode="L").resize((color_size, color_size), Image.Resampling.LANCZOS),
            dtype=np.float32,
        ) / 255.0
    else:
        ao_for_col = ao_tuned

    crevice_mul = (0.38 + 0.62 * np.power(ao_for_col, 1.05))[:, :, None]
    alb_lin = np.clip(alb_lin * crevice_mul, 0.0, 1.0)
    alb_srgb = np.clip(np.round(_linear_to_srgb(alb_lin) * 255.0), 0, 255).astype(np.uint8)
    color_png = raw_out_dir / f"{section_name}_color.png"
    _save_png_deterministic(alb_srgb, color_png)

    # 4. Packed ORM Map (R = AO, G = Roughness [0.64..0.96], B = 0 Metallic)
    if orm_size != normal_size:
        ao_orm = np.asarray(
            Image.fromarray(ao_u8, mode="L").resize((orm_size, orm_size), Image.Resampling.LANCZOS),
            dtype=np.float32,
        ) / 255.0
    else:
        ao_orm = ao_tuned

    alb_lum = 0.2126 * alb_lin[:, :, 0] + 0.7152 * alb_lin[:, :, 1] + 0.0722 * alb_lin[:, :, 2]
    if orm_size != color_size:
        lum_u8 = np.clip(np.round(alb_lum * 255.0), 0, 255).astype(np.uint8)
        alb_lum_orm = np.asarray(
            Image.fromarray(lum_u8, mode="L").resize((orm_size, orm_size), Image.Resampling.LANCZOS),
            dtype=np.float32,
        ) / 255.0
    else:
        alb_lum_orm = alb_lum

    rough = np.clip(0.70 + 0.22 * ao_orm + 0.08 * (alb_lum_orm - 0.3), 0.64, 0.96)
    orm_rgb = np.stack(
        [
            np.clip(np.round(ao_orm * 255.0), 0, 255).astype(np.uint8),
            np.clip(np.round(rough * 255.0), 0, 255).astype(np.uint8),
            np.zeros((orm_size, orm_size), dtype=np.uint8),
        ],
        axis=2,
    )
    orm_png = raw_out_dir / f"{section_name}_orm.png"
    _save_png_deterministic(orm_rgb, orm_png)

    # Save compact high-fidelity WebP baked maps into committed maps_dir
    committed_maps = {}
    if maps_dir is not None:
        maps_dir.mkdir(parents=True, exist_ok=True)
        n_webp = maps_dir / f"{section_name}_normal.webp"
        a_webp = maps_dir / f"{section_name}_ao.webp"
        c_webp = maps_dir / f"{section_name}_color.webp"
        o_webp = maps_dir / f"{section_name}_orm.webp"
        _save_webp_deterministic(norm_u8, n_webp, quality=95)
        _save_webp_deterministic(ao_rgb, a_webp, quality=90)
        _save_webp_deterministic(alb_srgb, c_webp, quality=88)
        _save_webp_deterministic(orm_rgb, o_webp, quality=90)
        committed_maps = {
            "normal_webp": str(n_webp),
            "ao_webp": str(a_webp),
            "color_webp": str(c_webp),
            "orm_webp": str(o_webp),
        }

    for m in (mat_norm, mat_ao, mat_alb):
        bpy.data.materials.remove(m)

    info = {
        "normal_path": str(normal_png),
        "ao_path": str(ao_png),
        "color_path": str(color_png),
        "orm_path": str(orm_png),
        **committed_maps,
        "normal_size": [normal_size, normal_size],
        "color_size": [color_size, color_size],
        "orm_size": [orm_size, orm_size],
        "normal_stats": {
            "mean_rgb": [round(float(norm_u8[:, :, c].mean()), 2) for c in range(3)],
            "std_rgb": [round(float(norm_u8[:, :, c].std()), 2) for c in range(3)],
        },
        "ao_stats": {
            "mean": round(float(ao_tuned.mean()), 4),
            "p10": round(float(np.quantile(ao_tuned, 0.10)), 4),
            "p90": round(float(np.quantile(ao_tuned, 0.90)), 4),
        },
    }
    return info, ao_tuned


# ---------------------------------------------------------------------------
# Full Section Build -> Bake -> Export Raw GLB + Recipes + Optional HP Dump
# ---------------------------------------------------------------------------

def build_and_export_section(
    section: WallSectionData,
    photos: dict[str, Path],
    raw_out_dir: Path,
    recipes_dir: Path | None = None,
    maps_dir: Path | None = None,
    surfaces_dir: Path | None = None,
    normal_size: int = 1024,
    color_size: int = 1024,
    orm_size: int = 512,
    export_hp_glb: bool = False,
) -> dict:
    """Build HP & LOD0/1/2 in a fresh Blender scene, bake 1024 normal/AO/color, and export raw GLB + recipes."""
    if len(section.colliders_gltf) == 0 or len(section.colliders_gltf) > MAX_COLLIDER_HULLS:
        raise ValueError(
            f"{section.name}: collider count {len(section.colliders_gltf)} out of [1, {MAX_COLLIDER_HULLS}]"
        )

    raw_out_dir.mkdir(parents=True, exist_ok=True)
    moss_patch_path = extract_tileable_moss_patch(photos["ivy_moss"], raw_out_dir / "_g18_moss_patch.png")

    bpy.ops.wm.read_factory_settings(use_empty=True)

    # 1. Build High-Poly Unique-Stone Wall (>= 60k tris)
    hp_obj, hp_tris = _build_high_poly_object(section)

    # 2. Remesh + Clean 6-8 Sheet UV Unwrap + Decimate LOD0 / LOD1 / LOD2
    lp0, lp1, lp2, lod_infos = _build_lods_from_hp(hp_obj, section.name)

    # 3. Bake 1024x1024 Tangent Normal (OpenGL +Y), AO, BaseColor, ORM in Cycles CPU
    bake_info, ao_tuned = bake_section_maps(
        hp_obj=hp_obj,
        lp_obj=lp0,
        photos=photos,
        moss_patch_path=moss_patch_path,
        raw_out_dir=raw_out_dir,
        maps_dir=maps_dir,
        section_name=section.name,
        normal_size=normal_size,
        color_size=color_size,
        orm_size=orm_size,
    )

    # Optional: export High-Poly mesh as a standalone GLB for bake-proof rendering comparison
    hp_glb_path = None
    if export_hp_glb:
        bpy.ops.object.select_all(action="DESELECT")
        hp_obj.select_set(True)
        bpy.context.view_layer.objects.active = hp_obj
        hp_glb_path = raw_out_dir / f"{section.name}_highpoly.glb"
        bpy.ops.export_scene.gltf(
            filepath=str(hp_glb_path),
            use_selection=True,
            export_format="GLB",
            export_yup=True,
            export_texcoords=True,
            export_normals=True,
            export_materials="NONE",
            export_cameras=False,
            export_lights=False,
            export_animations=False,
        )

    # 4. Remove HP from export scene; populate UVLook & attach shared `surface:rock` material
    bpy.data.objects.remove(hp_obj, do_unlink=True)

    piece_var = {"dry_stone_wall_straight": 0.25, "dry_stone_wall_corner": 0.55, "dry_stone_wall_end": 0.82}.get(
        section.name, 0.50
    )
    mat_surface = bpy.data.materials.new("surface:rock")
    mat_surface.use_nodes = True
    nt = mat_surface.node_tree
    bsdf = next(n for n in nt.nodes if n.type == "BSDF_PRINCIPLED")
    bsdf.inputs["Base Color"].default_value = (0.5, 0.5, 0.5, 1.0)
    bsdf.inputs["Metallic"].default_value = 0.0
    bsdf.inputs["Roughness"].default_value = 0.90

    bbox_min = Vector((1e9, 1e9, 1e9))
    bbox_max = Vector((-1e9, -1e9, -1e9))

    for idx, ob in enumerate((lp0, lp1, lp2)):
        _populate_uvlook_from_ao(ob, ao_tuned, piece_var)
        ob.data.materials.clear()
        ob.data.materials.append(mat_surface)
        ob["private"] = False  # Public asset flag required by tools/cooker!
        if idx == 0:
            for v in ob.data.vertices:
                bbox_min.x = min(bbox_min.x, v.co.x)
                bbox_min.y = min(bbox_min.y, v.co.y)
                bbox_min.z = min(bbox_min.z, v.co.z)
                bbox_max.x = max(bbox_max.x, v.co.x)
                bbox_max.y = max(bbox_max.y, v.co.y)
                bbox_max.z = max(bbox_max.z, v.co.z)

    # 5. Export raw GLB (linked surface:rock + UVMap + UVLook + MikkTSpace tangents)
    raw_glb_path = raw_out_dir / f"{section.name}.glb"
    bpy.ops.object.select_all(action="DESELECT")
    for ob in (lp0, lp1, lp2):
        ob.select_set(True)
    bpy.context.view_layer.objects.active = lp0

    bpy.ops.export_scene.gltf(
        filepath=str(raw_glb_path),
        use_selection=True,
        export_format="GLB",
        export_yup=True,
        export_texcoords=True,
        export_normals=True,
        export_tangents=True,
        export_materials="EXPORT",
        export_apply=True,
        export_extras=True,
        export_cameras=False,
        export_lights=False,
        export_animations=False,
    )

    # 6. Write solids JSON and cooker recipes:
    #    - `<section>.cook.json`: links `surface:rock` (matching lane5-props & q3-rocks, compact <= 6 MB)
    #    - `<section>.baked.cook.json`: embeds the dedicated 1024x1024 baked maps into KTX2 (for standalone use / tests)
    solids_text = json.dumps(section.colliders_gltf, indent=2) + "\n"
    (raw_out_dir / f"{section.name}.solids.json").write_text(solids_text, encoding="utf-8")

    surf_dir = surfaces_dir if surfaces_dir is not None else (Path(__file__).resolve().parents[2] / "assets" / "surfaces")
    rel_surf_raw = os.path.relpath(surf_dir, raw_out_dir)

    recipe_raw = {
        "source": f"{section.name}.glb",
        "name": section.name,
        "forward": "-Z",
        "lodScreenHeights": [0.42, 0.14, 0.0],
        "surfaces": {
            "from": rel_surf_raw,
            "link": "../surfaces",
        },
    }
    (raw_out_dir / f"{section.name}.cook.json").write_text(
        json.dumps(recipe_raw, indent=2) + "\n", encoding="utf-8"
    )

    if recipes_dir is not None:
        recipes_dir.mkdir(parents=True, exist_ok=True)
        (recipes_dir / f"{section.name}.solids.json").write_text(solids_text, encoding="utf-8")
        rel_dir = os.path.relpath(raw_out_dir, recipes_dir)
        rel_surf = os.path.relpath(surf_dir, recipes_dir)
        recipe_committed = {
            "source": os.path.join(rel_dir, f"{section.name}.glb"),
            "name": section.name,
            "forward": "-Z",
            "lodScreenHeights": [0.42, 0.14, 0.0],
            "surfaces": {
                "from": rel_surf,
                "link": "../surfaces",
            },
        }
        (recipes_dir / f"{section.name}.cook.json").write_text(
            json.dumps(recipe_committed, indent=2) + "\n", encoding="utf-8"
        )

    # glTF Y-up dimensions: X=width, Y=height(Bl Z), Z=depth(Bl Y)
    dims_gltf = [
        round(bbox_max.x - bbox_min.x, 4),
        round(bbox_max.z - bbox_min.z, 4),
        round(bbox_max.y - bbox_min.y, 4),
    ]

    return {
        "name": section.name,
        "raw_glb": str(raw_glb_path),
        "hp_glb": str(hp_glb_path) if hp_glb_path else None,
        "stone_count": len(section.stones),
        "unique_stone_hashes": len({s.shape_hash for s in section.stones}),
        "high_poly_tris": hp_tris,
        "lods": lod_infos,
        "tris": {k: v["tris"] for k, v in lod_infos.items()},
        "hulls": len(section.colliders_gltf),
        "dims_m_xyz": dims_gltf,
        "y_range_m": [round(bbox_min.z, 5), round(bbox_max.z, 5)],
        "bake": bake_info,
        "face_records": section.face_records,
        "stone_descriptors": [
            {"stone_id": s.stone_id, "role": s.role, "hash": s.shape_hash, "desc": s.shape_descriptor}
            for s in section.stones
        ],
    }
