#!/usr/bin/env python3
"""Headless Blender Cycles CPU renderer for interior_lineup.jpg and interior_closeups.jpg.

Loads the exported prop GLBs, binds the real shared scans from assets/surfaces/scans/
(matching surface.json grading) for visual inspection, renders both sheets, and saves JPGs.
"""

from __future__ import annotations

import argparse
import json
import math
import sys
import tempfile
from pathlib import Path

import bpy
import bmesh
import cv2
import numpy as np
from mathutils import Euler, Matrix, Vector

HERE = Path(__file__).resolve().parent
REPO_ROOT = HERE.parents[1]
SURFACES_DIR = REPO_ROOT / "assets" / "surfaces"
if str(HERE) not in sys.path:
    sys.path.insert(0, str(HERE))

from interior import INTERIOR_ORDER  # noqa: E402
from interior.common import MATERIAL_TINTS, read_surface  # noqa: E402


def _setup_cycles(width: int, height: int, samples: int) -> bpy.types.Scene:
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = samples
    scene.cycles.use_denoising = True
    scene.cycles.max_bounces = 6
    scene.cycles.diffuse_bounces = 3
    scene.cycles.glossy_bounces = 3
    scene.render.resolution_x = width
    scene.render.resolution_y = height
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = "PNG"
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.exposure = 0.15

    world = bpy.data.worlds.new("StudioWorld")
    scene.world = world
    if world.node_tree is None:
        world.use_nodes = True
    bg = world.node_tree.nodes.get("Background")
    if bg:
        bg.inputs[0].default_value = (0.34, 0.39, 0.46, 1.0)
        bg.inputs[1].default_value = 0.55
    return scene


def _add_area_light(
    name: str,
    loc: tuple[float, float, float],
    target: tuple[float, float, float],
    size: float,
    energy: float,
    color: tuple[float, float, float] = (1.0, 1.0, 1.0),
) -> bpy.types.Object:
    li = bpy.data.lights.new(name, type="AREA")
    li.size = size
    li.energy = energy
    li.color = color
    ob = bpy.data.objects.new(name, li)
    ob.location = Vector(loc)
    direction = Vector(target) - Vector(loc)
    ob.rotation_euler = direction.to_track_quat("-Z", "Y").to_euler()
    bpy.context.collection.objects.link(ob)
    return ob


def _set_camera(
    loc: tuple[float, float, float],
    target: tuple[float, float, float],
    lens: float = 50.0,
) -> bpy.types.Object:
    cam_data = bpy.data.cameras.new("Cam")
    cam_data.lens = lens
    cam_data.clip_start = 0.01
    cam_data.clip_end = 100.0
    cam = bpy.data.objects.new("Cam", cam_data)
    cam.location = Vector(loc)
    direction = Vector(target) - Vector(loc)
    cam.rotation_euler = direction.to_track_quat("-Z", "Y").to_euler()
    bpy.context.collection.objects.link(cam)
    bpy.context.scene.camera = cam
    return cam


def _load_image_cached(path: Path, non_color: bool = False) -> bpy.types.Image:
    key = f"{path.name}:{'nc' if non_color else 'srgb'}"
    if key in bpy.data.images:
        return bpy.data.images[key]
    img = bpy.data.images.load(str(path), check_existing=False)
    img.name = key
    if non_color:
        img.colorspace_settings.name = "Non-Color"
    return img


def _bind_surface_material(mat: bpy.types.Material) -> None:
    """Attach the real assets/surfaces/scans/*.webp PBR maps + tint onto a surface:<name> material."""
    name = mat.name
    if not name.startswith("surface:"):
        return
    clean = name.split(".", 1)[0]
    surf = read_surface(clean)
    scan = surf["scan"]
    scans_dir = SURFACES_DIR / "scans"

    if mat.node_tree is None:
        mat.use_nodes = True
    nt = mat.node_tree
    nt.nodes.clear()

    out = nt.nodes.new("ShaderNodeOutputMaterial")
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])

    uv_node = nt.nodes.new("ShaderNodeUVMap")
    uv_node.uv_map = "UVMap"

    diff_p = scans_dir / f"{scan}_diff.webp"
    nor_p = scans_dir / f"{scan}_nor.webp"
    arm_p = scans_dir / f"{scan}_arm.webp"

    mat_tint = MATERIAL_TINTS.get(clean, (1.0, 1.0, 1.0))
    surf_tint = surf.get("color", {}).get("tint", [1.0, 1.0, 1.0])
    sat = float(surf.get("color", {}).get("saturation", 1.0))

    if diff_p.exists():
        tex_c = nt.nodes.new("ShaderNodeTexImage")
        tex_c.image = _load_image_cached(diff_p, non_color=False)
        nt.links.new(uv_node.outputs["UV"], tex_c.inputs["Vector"])

        hsv = nt.nodes.new("ShaderNodeHueSaturation")
        hsv.inputs["Saturation"].default_value = sat
        nt.links.new(tex_c.outputs["Color"], hsv.inputs["Color"])

        mult = nt.nodes.new("ShaderNodeMix")
        mult.data_type = "RGBA"
        mult.blend_type = "MULTIPLY"
        mult.inputs["Factor"].default_value = 1.0
        combined = [min(1.0, surf_tint[i] * mat_tint[i] * 0.55) for i in range(3)]
        mult.inputs[7].default_value = (*combined, 1.0)
        nt.links.new(hsv.outputs["Color"], mult.inputs[6])
        nt.links.new(mult.outputs[2], bsdf.inputs["Base Color"])

    if arm_p.exists():
        tex_arm = nt.nodes.new("ShaderNodeTexImage")
        tex_arm.image = _load_image_cached(arm_p, non_color=True)
        nt.links.new(uv_node.outputs["UV"], tex_arm.inputs["Vector"])
        sep = nt.nodes.new("ShaderNodeSeparateColor")
        nt.links.new(tex_arm.outputs["Color"], sep.inputs["Color"])
        mr = nt.nodes.new("ShaderNodeMapRange")
        r_lo, r_hi = surf.get("roughness", [0.4, 0.9])
        mr.inputs["To Min"].default_value = float(r_lo)
        mr.inputs["To Max"].default_value = float(r_hi)
        nt.links.new(sep.outputs["Green"], mr.inputs["Value"])
        nt.links.new(mr.outputs["Result"], bsdf.inputs["Roughness"])

    bsdf.inputs["Metallic"].default_value = float(surf.get("metal", 0.0))
    if clean == "surface:iron/glass":
        bsdf.inputs["Base Color"].default_value = (0.28, 0.38, 0.40, 1.0)
        bsdf.inputs["Roughness"].default_value = 0.14
        bsdf.inputs["Metallic"].default_value = 0.05
        if "Transmission Weight" in bsdf.inputs:
            bsdf.inputs["Transmission Weight"].default_value = 0.35

    if nor_p.exists() and clean != "surface:iron/glass":
        tex_n = nt.nodes.new("ShaderNodeTexImage")
        tex_n.image = _load_image_cached(nor_p, non_color=True)
        nt.links.new(uv_node.outputs["UV"], tex_n.inputs["Vector"])
        nmap = nt.nodes.new("ShaderNodeNormalMap")
        nmap.inputs["Strength"].default_value = 0.75
        nt.links.new(tex_n.outputs["Color"], nmap.inputs["Color"])
        nt.links.new(nmap.outputs["Normal"], bsdf.inputs["Normal"])


def _import_lod0_from_glb(
    glb_path: Path,
    loc: tuple[float, float, float] = (0.0, 0.0, 0.0),
    rot_z: float = 0.0,
) -> list[bpy.types.Object]:
    """Import GLB, keep only _LOD0 objects, bind surface PBR shaders, place at (loc, rot_z)."""
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=str(glb_path))
    added = [o for o in bpy.data.objects if o not in before]

    kept: list[bpy.types.Object] = []
    for o in added:
        base_name = o.name.split(".", 1)[0]
        if o.type == "MESH" and base_name.endswith("_LOD0"):
            o.parent = None
            o.matrix_world = Matrix.Translation(loc) @ Matrix.Rotation(rot_z, 4, "Z") @ o.matrix_world
            for m in o.data.materials:
                if m is not None:
                    _bind_surface_material(m)
            kept.append(o)
        else:
            bpy.data.objects.remove(o, do_unlink=True)
    return kept


def _add_ground_plane(size_x: float = 24.0, size_y: float = 12.0, z: float = 0.0) -> None:
    bm = bmesh.new()
    bmesh.ops.create_grid(bm, x_segments=1, y_segments=1, size=0.5)
    for v in bm.verts:
        v.co.x *= size_x
        v.co.y *= size_y
        v.co.z = z
    me = bpy.data.meshes.new("StudioGround")
    bm.to_mesh(me)
    bm.free()
    mat = bpy.data.materials.new("GroundMat")
    if mat.node_tree is None:
        mat.use_nodes = True
    bsdf = mat.node_tree.nodes.get("Principled BSDF")
    if bsdf:
        bsdf.inputs["Base Color"].default_value = (0.38, 0.36, 0.33, 1.0)
        bsdf.inputs["Roughness"].default_value = 0.88
    me.materials.append(mat)
    ob = bpy.data.objects.new("StudioGround", me)
    bpy.context.collection.objects.link(ob)


def _add_human_scale_silhouette(x_pos: float) -> None:
    """Clean neutral 1.80 m sailor reference figure + 1.80 m tick pole."""
    bm = bmesh.new()

    def add_capsule(z0: float, z1: float, rx: float, ry: float, cx: float = 0.0, cy: float = 0.0) -> None:
        sub = bmesh.new()
        segs = 18
        rings = 10
        for i in range(rings + 1):
            t = i / rings
            z = z0 + (z1 - z0) * t
            s = math.sin(t * math.pi)
            r_mult = 0.35 + 0.65 * (s ** 0.38)
            for k in range(segs):
                a = 2 * math.pi * k / segs
                sub.verts.new((cx + math.cos(a) * rx * r_mult, cy + math.sin(a) * ry * r_mult, z))
        sub.verts.ensure_lookup_table()
        for i in range(rings):
            for k in range(segs):
                kn = (k + 1) % segs
                sub.faces.new([
                    sub.verts[i * segs + k],
                    sub.verts[i * segs + kn],
                    sub.verts[(i + 1) * segs + kn],
                    sub.verts[(i + 1) * segs + k],
                ])
        p0 = sub.verts.new((cx, cy, z0))
        p1 = sub.verts.new((cx, cy, z1))
        sub.verts.ensure_lookup_table()
        for k in range(segs):
            kn = (k + 1) % segs
            sub.faces.new([p0, sub.verts[kn], sub.verts[k]])
            sub.faces.new([p1, sub.verts[rings * segs + k], sub.verts[rings * segs + kn]])
        bmesh.ops.recalc_face_normals(sub, faces=sub.faces)
        for f in sub.faces:
            f.smooth = True
        vmap = {v.index: bm.verts.new(v.co) for v in sub.verts}
        for f in sub.faces:
            nf = bm.faces.new([vmap[v.index] for v in f.verts])
            nf.smooth = True
        sub.free()

    add_capsule(0.00, 0.86, 0.072, 0.078, cx=-0.095)
    add_capsule(0.00, 0.86, 0.072, 0.078, cx=0.095)
    add_capsule(0.80, 1.00, 0.165, 0.115)
    add_capsule(0.96, 1.47, 0.195, 0.125)
    add_capsule(1.45, 1.56, 0.062, 0.062)
    add_capsule(1.55, 1.80, 0.092, 0.108)
    add_capsule(0.80, 1.44, 0.052, 0.052, cx=-0.245)
    add_capsule(0.80, 1.44, 0.052, 0.052, cx=0.245)

    bmesh.ops.translate(bm, vec=Vector((x_pos, 0.0, 0.0)), verts=bm.verts)
    me = bpy.data.meshes.new("HumanScale180")
    bm.to_mesh(me)
    bm.free()

    mat = bpy.data.materials.new("ScaleFigureMat")
    if mat.node_tree is None:
        mat.use_nodes = True
    bsdf = mat.node_tree.nodes.get("Principled BSDF")
    if bsdf:
        bsdf.inputs["Base Color"].default_value = (0.55, 0.58, 0.62, 1.0)
        bsdf.inputs["Roughness"].default_value = 0.65
    me.materials.append(mat)
    bpy.context.collection.objects.link(bpy.data.objects.new("HumanScale180", me))

    bm_p = bmesh.new()
    bmesh.ops.create_cube(bm_p, size=1.0)
    for v in bm_p.verts:
        v.co.x = v.co.x * 0.014 + (x_pos - 0.38)
        v.co.y = v.co.y * 0.014
        v.co.z = (v.co.z + 0.5) * 1.80
    for tick_z in (0.50, 1.00, 1.50, 1.80):
        sub = bmesh.new()
        bmesh.ops.create_cube(sub, size=1.0)
        for v in sub.verts:
            v.co.x = v.co.x * 0.11 + (x_pos - 0.38)
            v.co.y = v.co.y * 0.014
            v.co.z = v.co.z * 0.010 + tick_z
        vmap = {v.index: bm_p.verts.new(v.co) for v in sub.verts}
        for f in sub.faces:
            bm_p.faces.new([vmap[v.index] for v in f.verts])
        sub.free()
    me_p = bpy.data.meshes.new("ScalePole180")
    bm_p.to_mesh(me_p)
    bm_p.free()
    me_p.materials.append(mat)
    bpy.context.collection.objects.link(bpy.data.objects.new("ScalePole180", me_p))


def render_lineup(raw_dir: Path, out_jpg: Path, samples: int = 24) -> None:
    """Render all 8 circa-1800 interior/architectural props at 1:1 scale beside a 1.80 m figure."""
    w, h = 1920, 760
    _setup_cycles(w, h, samples)
    _add_ground_plane(size_x=28.0, size_y=14.0, z=0.0)

    _add_human_scale_silhouette(x_pos=-6.35)

    # Front faces (+Y in Blender) rotated 180 deg (+ slight 3/4 turn) to face camera at -Y
    placements = [
        ("workbench",       (-4.75, 0.0, 0.0), 164.0),
        ("plank_table",     (-2.80, 0.0, 0.0), 166.0),
        ("timber_bench",    (-1.05, 0.10, 0.0), 164.0),
        ("stool",           ( 0.02, 0.15, 0.0), 180.0),
        ("shelving_rack",   ( 1.05, 0.0, 0.0), 165.0),
        ("door_plank",      ( 2.38, 0.0, 0.0), 170.0),
        ("window_shutter",  ( 4.02, 0.0, 0.52), 172.0),  # Mounted at window-sill height (~0.52 m)
        ("hearth_surround", ( 6.02, 0.0, 0.0), 168.0),
    ]

    for name, loc, rot_deg in placements:
        _import_lod0_from_glb(raw_dir / f"{name}.glb", loc=loc, rot_z=math.radians(rot_deg))

    _add_area_light("SunKey", (-7.0, -11.0, 7.5), (0.0, 0.0, 0.9), size=4.5, energy=5200, color=(1.0, 0.96, 0.89))
    _add_area_light("SkyFill", (8.0, -7.5, 5.2), (0.0, 0.0, 0.9), size=6.0, energy=1600, color=(0.82, 0.90, 1.0))
    _add_area_light("Rim", (0.0, 8.0, 5.0), (0.0, 0.0, 0.9), size=6.0, energy=1800, color=(0.95, 0.97, 1.0))

    _set_camera(loc=(-0.05, -18.2, 1.85), target=(-0.05, 0.0, 0.96), lens=40.0)

    with tempfile.NamedTemporaryFile(suffix=".png", delete=False) as tf:
        tmp_png = Path(tf.name)
    bpy.context.scene.render.filepath = str(tmp_png)
    bpy.ops.render.render(write_still=True)

    img = cv2.imread(str(tmp_png))
    tmp_png.unlink(missing_ok=True)

    cv2.rectangle(img, (0, 0), (w, 46), (22, 26, 32), -1)
    cv2.putText(
        img,
        "INTERIOR & TIMBERWORK PROPS — 1:1 REAL-METER SCALE LINEUP (vs 1.80 m FIGURE) | HEADLESS CYCLES CPU",
        (24, 30),
        cv2.FONT_HERSHEY_SIMPLEX,
        0.66,
        (235, 238, 242),
        2,
        cv2.LINE_AA,
    )
    cv2.rectangle(img, (0, h - 40), (w, h), (22, 26, 32), -1)
    footer = "Left to right:  1.80m Scale | workbench | plank_table | timber_bench | stool | shelving_rack | door_plank | window_shutter | hearth_surround"
    cv2.putText(img, footer, (24, h - 14), cv2.FONT_HERSHEY_SIMPLEX, 0.50, (220, 224, 230), 1, cv2.LINE_AA)

    out_jpg.parent.mkdir(parents=True, exist_ok=True)
    cv2.imwrite(str(out_jpg), img, [int(cv2.IMWRITE_JPEG_QUALITY), 84])


def render_closeups(raw_dir: Path, out_jpg: Path, summary_map: dict[str, dict], samples: int = 24) -> None:
    """Render 4x2 contact sheet of heroic close-ups (front +Y side) for all 8 interior props."""
    tile_w, tile_h = 460, 420
    tiles = []

    # Camera positioned on front (+Y) side with 3/4 yaw so vises, strap hinges, shutters, and hearth crane shine
    # (yaw_deg from +Y, pitch_deg, dist_m, target_offset_xyz)
    view_cfg = {
        "workbench":       (-28, 18, 1.95, (-0.18, 0.05, 0.02)),
        "plank_table":     (-30, 20, 2.15, (0.0, 0.0, 0.0)),
        "timber_bench":    (-32, 20, 1.60, (0.0, 0.0, 0.0)),
        "stool":           (-28, 22, 0.85, (0.0, 0.0, 0.02)),
        "shelving_rack":   (-26, 12, 2.30, (0.0, 0.0, 0.0)),
        "door_plank":      (-22,  8, 2.35, (0.0, 0.0, 0.0)),
        "window_shutter":  (-20, 10, 2.15, (0.0, 0.08, 0.0)),
        "hearth_surround": (-22, 12, 2.25, (0.0, 0.05, 0.0)),
    }

    with tempfile.TemporaryDirectory(prefix="props-int-cu-") as td:
        tmp_png = Path(td) / "tile.png"
        for name in INTERIOR_ORDER:
            _setup_cycles(tile_w, tile_h, samples)
            kept = _import_lod0_from_glb(raw_dir / f"{name}.glb")

            bmin = Vector((1e9, 1e9, 1e9))
            bmax = Vector((-1e9, -1e9, -1e9))
            for o in kept:
                for corner in o.bound_box:
                    wc = o.matrix_world @ Vector(corner)
                    bmin.x, bmin.y, bmin.z = min(bmin.x, wc.x), min(bmin.y, wc.y), min(bmin.z, wc.z)
                    bmax.x, bmax.y, bmax.z = max(bmax.x, wc.x), max(bmax.y, wc.y), max(bmax.z, wc.z)

            center = (bmin + bmax) * 0.5
            _add_ground_plane(size_x=8.0, size_y=8.0, z=0.0)

            yaw_deg, pitch_deg, dist, off = view_cfg[name]
            target = center + Vector(off)
            yaw = math.radians(yaw_deg)
            pitch = math.radians(pitch_deg)
            # Camera on front (+Y) side looking toward target
            cam_loc = target + Vector((
                math.sin(yaw) * math.cos(pitch) * dist,
                math.cos(yaw) * math.cos(pitch) * dist,
                math.sin(pitch) * dist,
            ))

            _add_area_light("Key", (target.x - dist * 1.0, target.y + dist * 1.4, target.z + dist * 1.2), target, size=dist * 0.85, energy=55 * dist * dist + 25, color=(1.0, 0.96, 0.89))
            _add_area_light("Fill", (target.x + dist * 1.4, target.y + dist * 0.9, target.z + dist * 0.4), target, size=dist * 1.3, energy=20 * dist * dist + 10, color=(0.82, 0.90, 1.0))
            _add_area_light("Rim", (target.x + dist * 0.4, target.y - dist * 1.5, target.z + dist * 1.1), target, size=dist * 1.0, energy=28 * dist * dist + 12, color=(0.98, 0.99, 1.0))
            _set_camera(cam_loc, target, lens=46.0)

            bpy.context.scene.render.filepath = str(tmp_png)
            bpy.ops.render.render(write_still=True)
            tile = cv2.imread(str(tmp_png))

            info = summary_map.get(name, {})
            tris = info.get("tris", {})
            dims = info.get("dims_m_xyz", [0, 0, 0])
            hulls = info.get("hulls", 0)
            cv2.rectangle(tile, (0, tile_h - 54), (tile_w, tile_h), (20, 24, 30), -1)
            cv2.putText(
                tile,
                f"{name}   ({dims[0]*100:.0f}x{dims[1]*100:.0f}x{dims[2]*100:.0f} cm)",
                (12, tile_h - 30),
                cv2.FONT_HERSHEY_SIMPLEX,
                0.56,
                (240, 242, 246),
                1,
                cv2.LINE_AA,
            )
            cv2.putText(
                tile,
                f"LOD0/1/2: {tris.get('0', tris.get(0, 0))}/{tris.get('1', tris.get(1, 0))}/{tris.get('2', tris.get(2, 0))} tris | {hulls} hull(s)",
                (12, tile_h - 10),
                cv2.FONT_HERSHEY_SIMPLEX,
                0.44,
                (180, 195, 210),
                1,
                cv2.LINE_AA,
            )
            cv2.rectangle(tile, (0, 0), (tile_w - 1, tile_h - 1), (48, 54, 64), 1)
            tiles.append(tile)

    row1 = np.hstack(tiles[:4])
    row2 = np.hstack(tiles[4:])
    sheet = np.vstack([row1, row2])
    out_jpg.parent.mkdir(parents=True, exist_ok=True)
    cv2.imwrite(str(out_jpg), sheet, [int(cv2.IMWRITE_JPEG_QUALITY), 84])


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--raw-dir", type=Path, required=True, help="Directory with generated interior prop GLBs.")
    parser.add_argument("--summary", type=Path, default=None, help="JSON build summary from make.py --json.")
    parser.add_argument("--lineup", type=Path, default=HERE / "interior_lineup.jpg")
    parser.add_argument("--closeups", type=Path, default=HERE / "interior_closeups.jpg")
    parser.add_argument("--samples", type=int, default=28)
    args = parser.parse_args()

    summary_map = {}
    if args.summary and args.summary.exists():
        for entry in json.loads(args.summary.read_text(encoding="utf-8")):
            summary_map[entry["name"]] = entry

    render_lineup(args.raw_dir, args.lineup, samples=args.samples)
    render_closeups(args.raw_dir, args.closeups, summary_map, samples=args.samples)
    print(
        f"Rendered {args.lineup} ({args.lineup.stat().st_size/1024:.1f} KB) and "
        f"{args.closeups} ({args.closeups.stat().st_size/1024:.1f} KB)"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
