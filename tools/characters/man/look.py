"""Quick looks with Cycles on the CPU. The real judge is Bevy."""
import numpy as np

from . import ict


def scene(width, height, samples=48):
    import bpy
    bpy.ops.wm.read_factory_settings(use_empty=True)
    s = bpy.context.scene
    s.render.engine = "CYCLES"
    s.cycles.device = "CPU"
    s.cycles.samples = samples
    s.cycles.use_denoising = True
    s.render.resolution_x, s.render.resolution_y = width, height
    s.view_settings.view_transform = "AgX"
    w = bpy.data.worlds.new("w")
    s.world = w
    w.use_nodes = True
    w.node_tree.nodes["Background"].inputs[0].default_value = (0.32, 0.34, 0.37, 1)
    w.node_tree.nodes["Background"].inputs[1].default_value = 0.35
    return s


def material(name, color, rough=0.5, **inputs):
    import bpy
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    b = mat.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = (*color, 1)
    b.inputs["Roughness"].default_value = rough
    for k, v in inputs.items():
        b.inputs[k.replace("_", " ")].default_value = v
    return mat


def mesh(name, v, faces, mat, smooth=True, subdiv=0):
    """v in ICT axes (y up, z front, cm) -> Blender (z up, faces -y, m)."""
    import bpy
    used, inv = np.unique(faces[faces >= 0], return_inverse=True)
    f = np.full(faces.shape, -1)
    f[faces >= 0] = inv
    me = bpy.data.meshes.new(name)
    p = v[used]
    me.from_pydata((np.stack([p[:, 0], -p[:, 2], p[:, 1]], 1) / 100).tolist(), [],
                   [[int(i) for i in q if i >= 0] for q in f])
    if smooth:
        me.polygons.foreach_set("use_smooth", [True] * len(me.polygons))
    ob = bpy.data.objects.new(name, me)
    me.materials.append(mat)
    bpy.context.collection.objects.link(ob)
    if subdiv:
        mod = ob.modifiers.new("s", "SUBSURF")
        mod.levels = mod.render_levels = subdiv
    return ob


def area(loc, target, size, power, color=(1, 1, 1)):
    import bpy
    from mathutils import Vector
    li = bpy.data.lights.new("a", "AREA")
    li.size, li.energy, li.color = size, power, color
    o = bpy.data.objects.new("a", li)
    o.location = loc
    o.rotation_euler = (Vector(target) - Vector(loc)).to_track_quat("-Z", "Y").to_euler()
    bpy.context.collection.objects.link(o)


def camera(yaw_deg, target=(0, 0, 0.0), dist=1.1, lens=85, pitch=0):
    import bpy
    from mathutils import Vector
    a, p = np.radians(yaw_deg), np.radians(pitch)
    loc = Vector(target) + dist * Vector((np.sin(a) * np.cos(p), -np.cos(a) * np.cos(p), np.sin(p)))
    cam = bpy.data.objects.new("c", bpy.data.cameras.new("c"))
    cam.data.lens = lens
    cam.location = loc
    cam.rotation_euler = (Vector(target) - loc).to_track_quat("-Z", "Y").to_euler()
    bpy.context.collection.objects.link(cam)
    bpy.context.scene.camera = cam


def pick(m, *parts):
    f = m["faces"]
    lo = f.max(1)
    keep = np.zeros(len(f), bool)
    for p in parts:
        a, b = ict.VERTS[p]
        keep |= (lo >= a) & (lo < b)
    return f[keep]


def gray_head(v, out, yaws=(0, 40, -90), size=(800, 1000), samples=40):
    """The bare gray shape from several sides, one picture beside the other."""
    import bpy
    import cv2
    m = ict.load()
    tiles = []
    scene(*size, samples)
    gray = material("gray", (0.42, 0.42, 0.42), 0.55)
    mesh("skin", v, pick(m, "face", "neck", "mouth", "socket_l", "socket_r"), gray, subdiv=1)
    mesh("eyes", v, pick(m, "sclera_l", "sclera_r"), material("eye", (0.5, 0.5, 0.5), 0.15), subdiv=1)
    mesh("teeth", v, pick(m, "gums", "teeth"), gray)
    area((-0.7, -0.9, 0.7), (0, 0, 0), 0.5, 14)
    area((1.0, -0.6, 0.1), (0, 0, 0), 0.9, 2.5)
    area((0.5, 1.0, 0.6), (0, 0, 0), 0.5, 10)
    for y in yaws:
        camera(y, (0, -0.02, -0.015))
        bpy.context.scene.render.filepath = str(out) + ".tmp.png"
        bpy.ops.render.render(write_still=True)
        tiles.append(cv2.imread(str(out) + ".tmp.png"))
    cv2.imwrite(str(out), np.hstack(tiles))
