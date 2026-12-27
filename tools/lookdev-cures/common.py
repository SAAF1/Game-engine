"""Shared Blender Cycles setup, lighting rigs, and strip compositing for lookdev cures."""
from __future__ import annotations

import json
import math
import os
from pathlib import Path
from typing import Iterable

import bpy
import mathutils
from PIL import Image, ImageDraw, ImageFont

REPO_ROOT = Path(__file__).resolve().parents[2]
CURES_DIR = Path(__file__).resolve().parent
RENDERS_DIR = CURES_DIR / "renders"
TMP_DIR = Path("/tmp/lookdev-cures-tmp")

# External photo worktree locations (read-only)
PHOTOS_WORKTREE = Path("/home/antigravity/SAAF1/worktrees/gemini-photos")
G16_DIR = PHOTOS_WORKTREE / "collab/gemini/photos/G16"
G17_DIR = PHOTOS_WORKTREE / "collab/gemini/photos/G17"
G18_DIR = PHOTOS_WORKTREE / "photos/G18"
PLATES_DIR = REPO_ROOT / "assets/references/brig-lookdev"


def ensure_dirs() -> None:
    RENDERS_DIR.mkdir(parents=True, exist_ok=True)
    TMP_DIR.mkdir(parents=True, exist_ok=True)


def reset_cycles_scene(width: int = 512, height: int = 320, samples: int = 14) -> bpy.types.Scene:
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = samples
    scene.cycles.use_adaptive_sampling = True
    scene.cycles.adaptive_threshold = 0.05
    scene.cycles.use_denoising = True
    try:
        scene.cycles.denoiser = "OPENIMAGEDENOISE"
        scene.cycles.denoising_input_passes = "RGB_ALBEDO_NORMAL"
    except Exception:
        pass
    scene.cycles.seed = 42
    scene.cycles.max_bounces = 4
    scene.cycles.diffuse_bounces = 2
    scene.cycles.glossy_bounces = 2
    scene.cycles.transmission_bounces = 3
    scene.cycles.transparent_max_bounces = 6
    scene.render.resolution_x = width
    scene.render.resolution_y = height
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_mode = "RGB"

    scene.view_settings.view_transform = "AgX"
    try:
        scene.view_settings.look = "AgX - Medium High Contrast"
    except Exception:
        scene.view_settings.look = "None"
    scene.view_settings.exposure = 0.0
    return scene


def setup_world_sky(
    scene: bpy.types.Scene,
    mode: str = "golden",
    sun_elevation_deg: float = 12.0,
    sun_rotation_deg: float = 125.0,
    strength: float = 1.25,
) -> None:
    """Configure bright golden-hour coastal sky (matching G17/Plate 1) or overcast dome."""
    world = bpy.data.worlds.new(f"World_{mode}")
    scene.world = world
    world.use_nodes = True
    nt = world.node_tree
    nt.nodes.clear()

    out = nt.nodes.new("ShaderNodeOutputWorld")
    bg = nt.nodes.new("ShaderNodeBackground")
    nt.links.new(bg.outputs["Background"], out.inputs["Surface"])

    if mode == "golden":
        tc = nt.nodes.new("ShaderNodeTexCoord")
        sep = nt.nodes.new("ShaderNodeSeparateXYZ")
        nt.links.new(tc.outputs["Generated"], sep.inputs["Vector"])

        # Crisp golden-hour coastal sky: luminous warm peach horizon -> pale sky -> clear blue zenith
        ramp = nt.nodes.new("ShaderNodeValToRGB")
        ramp.color_ramp.elements[0].position = 0.00
        ramp.color_ramp.elements[0].color = (0.98, 0.72, 0.44, 1.0)
        e_mid = ramp.color_ramp.elements.new(0.11)
        e_mid.color = (0.76, 0.74, 0.72, 1.0)
        ramp.color_ramp.elements[1].position = 0.36
        ramp.color_ramp.elements[1].color = (0.24, 0.44, 0.74, 1.0)
        nt.links.new(sep.outputs["Z"], ramp.inputs["Fac"])

        # Soft sunlit cumulus wisps
        cnoise = nt.nodes.new("ShaderNodeTexNoise")
        cnoise.inputs["Scale"].default_value = 3.8
        cnoise.inputs["Detail"].default_value = 5.0
        cnoise.inputs["Roughness"].default_value = 0.58
        nt.links.new(tc.outputs["Generated"], cnoise.inputs["Vector"])

        cramp = nt.nodes.new("ShaderNodeValToRGB")
        cramp.color_ramp.elements[0].position = 0.52
        cramp.color_ramp.elements[0].color = (0.0, 0.0, 0.0, 1.0)
        cramp.color_ramp.elements[1].position = 0.74
        cramp.color_ramp.elements[1].color = (0.75, 0.75, 0.75, 1.0)
        nt.links.new(cnoise.outputs["Fac"], cramp.inputs["Fac"])

        cmix = nt.nodes.new("ShaderNodeMix")
        cmix.data_type = "RGBA"
        cmix.inputs["B"].default_value = (1.0, 0.89, 0.76, 1.0)
        nt.links.new(cramp.outputs["Color"], cmix.inputs["Factor"])
        nt.links.new(ramp.outputs["Color"], cmix.inputs["A"])
        nt.links.new(cmix.outputs["Result"], bg.inputs["Color"])
        bg.inputs["Strength"].default_value = strength
    elif mode == "overcast":
        tex_coord = nt.nodes.new("ShaderNodeTexCoord")
        sep = nt.nodes.new("ShaderNodeSeparateXYZ")
        ramp = nt.nodes.new("ShaderNodeValToRGB")
        ramp.color_ramp.elements[0].position = 0.0
        ramp.color_ramp.elements[0].color = (0.38, 0.42, 0.44, 1.0)
        ramp.color_ramp.elements[1].position = 0.45
        ramp.color_ramp.elements[1].color = (0.58, 0.61, 0.63, 1.0)
        e2 = ramp.color_ramp.elements.new(0.95)
        e2.color = (0.72, 0.74, 0.76, 1.0)

        noise = nt.nodes.new("ShaderNodeTexNoise")
        noise.inputs["Scale"].default_value = 3.2
        noise.inputs["Detail"].default_value = 6.0
        noise.inputs["Roughness"].default_value = 0.62

        mix = nt.nodes.new("ShaderNodeMix")
        mix.data_type = "RGBA"
        mix.blend_type = "MULTIPLY"
        mix.inputs["Factor"].default_value = 0.35

        cloud_ramp = nt.nodes.new("ShaderNodeValToRGB")
        cloud_ramp.color_ramp.elements[0].position = 0.32
        cloud_ramp.color_ramp.elements[0].color = (0.68, 0.71, 0.73, 1.0)
        cloud_ramp.color_ramp.elements[1].position = 0.74
        cloud_ramp.color_ramp.elements[1].color = (1.0, 1.0, 1.0, 1.0)

        nt.links.new(tex_coord.outputs["Generated"], sep.inputs["Vector"])
        nt.links.new(sep.outputs["Z"], ramp.inputs["Fac"])
        nt.links.new(tex_coord.outputs["Generated"], noise.inputs["Vector"])
        nt.links.new(noise.outputs["Fac"], cloud_ramp.inputs["Fac"])
        nt.links.new(ramp.outputs["Color"], mix.inputs["A"])
        nt.links.new(cloud_ramp.outputs["Color"], mix.inputs["B"])
        nt.links.new(mix.outputs["Result"], bg.inputs["Color"])
        bg.inputs["Strength"].default_value = 1.15
    else:
        bg.inputs["Color"].default_value = (0.28, 0.28, 0.29, 1.0)
        bg.inputs["Strength"].default_value = 0.85


def add_sun_lamp(
    name: str,
    rotation_deg: tuple[float, float, float],
    energy: float,
    color: tuple[float, float, float],
    angle_deg: float = 1.5,
) -> bpy.types.Object:
    ldata = bpy.data.lights.new(name, type="SUN")
    ldata.energy = energy
    ldata.color = color
    ldata.angle = math.radians(angle_deg)
    obj = bpy.data.objects.new(name, ldata)
    bpy.context.scene.collection.objects.link(obj)
    obj.rotation_euler = tuple(math.radians(a) for a in rotation_deg)
    return obj


def add_camera(
    name: str,
    location: tuple[float, float, float],
    target: tuple[float, float, float],
    lens: float = 42.0,
) -> bpy.types.Object:
    cdata = bpy.data.cameras.new(name)
    cdata.lens = lens
    cdata.clip_start = 0.02
    cdata.clip_end = 500.0
    cam = bpy.data.objects.new(name, cdata)
    bpy.context.scene.collection.objects.link(cam)
    cam.location = mathutils.Vector(location)
    direction = mathutils.Vector(target) - cam.location
    cam.rotation_euler = direction.to_track_quat("-Z", "Y").to_euler()
    bpy.context.scene.camera = cam
    return cam


def load_image_cached(path: Path, colorspace: str = "sRGB") -> bpy.types.Image:
    img = bpy.data.images.load(str(path), check_existing=True)
    try:
        img.colorspace_settings.name = colorspace
    except Exception:
        pass
    return img


def render_to_pil(scene: bpy.types.Scene, name: str) -> Image.Image:
    ensure_dirs()
    out_path = TMP_DIR / f"{name}.png"
    scene.render.filepath = str(out_path)
    bpy.ops.render.render(write_still=True)
    return Image.open(out_path).convert("RGB")


def _load_font(size: int = 16) -> ImageFont.ImageFont:
    for candidate in (
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
    ):
        if os.path.exists(candidate):
            return ImageFont.truetype(candidate, size)
    return ImageFont.load_default()


def label_panel(img: Image.Image, text: str, bar_height: int = 28) -> Image.Image:
    w, h = img.size
    out = Image.new("RGB", (w, h + bar_height), (20, 22, 26))
    out.paste(img, (0, bar_height))
    draw = ImageDraw.Draw(out)
    font = _load_font(15)
    draw.text((10, 5), text, fill=(242, 242, 240), font=font)
    return out


def make_grid(rows: Iterable[Iterable[Image.Image]], gap: int = 6, bg=(14, 16, 20)) -> Image.Image:
    row_imgs = []
    for row in rows:
        imgs = list(row)
        max_h = max(im.height for im in imgs)
        resized = []
        for im in imgs:
            if im.height != max_h:
                nw = int(round(im.width * (max_h / im.height)))
                resized.append(im.resize((nw, max_h), Image.Resampling.LANCZOS))
            else:
                resized.append(im)
        row_w = sum(im.width for im in resized) + gap * (len(resized) - 1)
        r_im = Image.new("RGB", (row_w, max_h), bg)
        x = 0
        for im in resized:
            r_im.paste(im, (x, 0))
            x += im.width + gap
        row_imgs.append(r_im)

    total_w = max(r.width for r in row_imgs)
    total_h = sum(r.height for r in row_imgs) + gap * (len(row_imgs) - 1)
    canvas = Image.new("RGB", (total_w, total_h), bg)
    y = 0
    for r in row_imgs:
        x_off = (total_w - r.width) // 2
        canvas.paste(r, (x_off, y))
        y += r.height + gap
    return canvas


def update_metrics(section: str, payload: dict) -> None:
    metrics_path = CURES_DIR / "metrics.json"
    data = {}
    if metrics_path.exists():
        try:
            data = json.loads(metrics_path.read_text())
        except Exception:
            data = {}
    data[section] = payload
    metrics_path.write_text(json.dumps(data, indent=2, sort_keys=True) + "\n")
