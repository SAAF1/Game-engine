"""Adds the levels for men who are small in the picture, each in one part with one material:
python -m man.add_small <in.glb> <out.glb> <in.model.ron> <out.model.ron>, on a man as the build leaves him.

The levels before have 17 parts with hair cut out of flat cards. A graphics card has to draw each part of each man by
itself, and cut-outs twice. Here his pictures are laid side by side in one small sheet, brows and stubble are painted on
his skin, and longer hair is a solid shape. Eyes are a few triangles that go with the head."""
import io
import sys

import numpy as np
from PIL import Image
from scipy import ndimage
from scipy.spatial import cKDTree

from .levels import Model, add_to_manifest, as_share, simplify, write

# Widest side of each part's place in the sheet. A man is at most about 300 pixels tall when he is drawn from it.
SHEET = 1024, 512
PLACES = dict(shirt=(0, 0, 512, 512), face=(512, 0, 256, 256), trousers=(768, 0, 256, 256), kerchief=(512, 256, 256, 128), neck=(512, 384, 128, 128), body=(768, 256, 192, 192), eye_r=(960, 256, 64, 64), eye_l=(960, 320, 64, 64), hair=(640, 384, 128, 128))
MARGIN = 3
# From which share of the picture's height up the level before is drawn, and of each part the level it is made from and
# its triangles. `hair` is the solid shape.
LEVELS = {
    "_LOD4": (0.2, dict(face=(2, 380), neck=(2, 60), eye_r=(3, 12), eye_l=(3, 12), body=(2, 420), kerchief=(2, 120), shirt=(3, 720), trousers=(1, 360), hair=(3, 330))),
    "_LOD5": (0.08, dict(face=(2, 110), neck=(2, 20), eye_r=(3, 4), eye_l=(3, 4), body=(2, 160), kerchief=(2, 40), shirt=(3, 230), trousers=(1, 130), hair=(3, 90))),
}
# What each corner is made of, as the engine's `small.wesl` reads it from its alpha: 0 hair, 1/3 skin or eye.
CLOTH, THIN_CLOTH = 2 / 3, 1
# Hair that stands further off the skin than this, in metres, becomes a shape. Shorter hair is painted on.
PAINTED = 0.005
CELL = 0.005


def light(seen):
    return np.where(seen <= 0.04045, seen / 12.92, ((seen + 0.055) / 1.055) ** 2.4)


def seen(light):
    return np.where(light <= 0.0031308, light * 12.92, 1.055 * np.maximum(light, 1e-9) ** (1 / 2.4) - 0.055)


class Part:
    """One part of one level, read from the file."""

    def __init__(self, model, name, level):
        g = model.g
        self.node = next(i for i, node in enumerate(g["nodes"]) if node.get("name") == f"{name}_LOD{level}")
        part = g["meshes"][g["nodes"][self.node]["mesh"]]["primitives"][0]
        self.kinds = {k: g["accessors"][i] for k, i in part["attributes"].items()}
        v = {k: model.read(i) for k, i in part["attributes"].items()}
        self.tri = model.read(part["indices"]).reshape(-1, 3).astype(np.int64)
        self.pos, self.normal, self.joints, self.weights = (v[k] for k in ("POSITION", "NORMAL", "JOINTS_0", "WEIGHTS_0"))
        self.uv = as_share(v["TEXCOORD_0"])
        self.color = v["COLOR_0"][:, :3] / 65535 if "COLOR_0" in v else np.ones((len(self.pos), 3))
        self.material = g["materials"][part["material"]]

    def points(self, count, seed=1):
        """Places spread evenly over it: which triangle, and the share of each of its corners."""
        a, b, c = (self.pos[self.tri[:, k]] for k in range(3))
        area = np.linalg.norm(np.cross(b - a, c - a), axis=1) / 2
        random = np.random.default_rng(seed)
        at = random.choice(len(area), count, p=area / area.sum())
        share = random.random((count, 2))
        share = np.where(share.sum(1, keepdims=True) > 1, 1 - share, share)
        return at, np.c_[1 - share.sum(1), share], area.sum()

    def at(self, values, points):
        return (values[self.tri[points[0]]] * points[1][..., None]).sum(1)


def picture(model, reference):
    """Red, green, blue and alpha, 0 to 1."""
    image = model.g["images"][model.g["textures"][reference["index"]]["source"]]
    view = model.g["bufferViews"][image["bufferView"]]
    start = view.get("byteOffset", 0)
    return np.asarray(Image.open(io.BytesIO(model.blob[start : start + view["byteLength"]])).convert("RGBA"), np.float32) / 255


def look_up(values, uv):
    high, wide = values.shape[:2]
    return values[np.clip((uv[:, 1] % 1 * high).astype(int), 0, high - 1), np.clip((uv[:, 0] % 1 * wide).astype(int), 0, wide - 1)]


def hairs(model, part):
    """Points on the drawn part of his cards: where, how much skin each covers, and its colour."""
    points = part.points(400_000)
    sheet = picture(model, part.material["pbrMetallicRoughness"]["baseColorTexture"])
    texel = look_up(sheet, part.at(part.uv, points))
    drawn = texel[:, 3] > part.material.get("alphaCutoff", 0.5)
    return part.at(part.pos, points)[drawn], points[2] / len(drawn), (light(texel[:, :3]) * part.at(part.color, points))[drawn]


class Sheet:
    """All his pictures side by side: colour, and how open, rough and metallic he is there."""

    def __init__(self, model):
        wide, high = SHEET
        # Hair brings its colour in the corners of the shape, so its place is white.
        self.color, self.surface = np.ones((high, wide, 3)), np.tile([1, 0.7, 0], (high, wide, 1))
        self.boxes = {}
        for name, (x, y, w, h) in PLACES.items():
            if name == "hair":
                continue
            part = Part(model, name, 3)
            low, top = part.uv.min(0), part.uv.max(0)
            room = (top - low) * MARGIN / (np.array([w, h]) - 2 * MARGIN)
            low, top = low - room, top + room
            self.boxes[name] = low, top
            pbr = part.material["pbrMetallicRoughness"]
            used = np.zeros((h, w), bool)
            points = part.points(200_000)
            spot = ((part.at(part.uv, points) - low) / (top - low) * [w, h]).astype(int)
            used[spot[:, 1], spot[:, 0]] = True
            nearest = ndimage.distance_transform_edt(~used, return_indices=True, return_distances=False)
            color = self.shrink(light(picture(model, pbr["baseColorTexture"])[..., :3]), low, top, w, h)
            if "metallicRoughnessTexture" in pbr:
                surface = self.shrink(picture(model, pbr["metallicRoughnessTexture"])[..., :3], low, top, w, h)
                # In a skin's sheet, blue says how thin he is there.
                surface = surface * [1, pbr["roughnessFactor"], part.material["extras"]["kind"] == "cloth" and pbr["metallicFactor"]]
            else:
                surface = np.tile([1, max(pbr["roughnessFactor"], 0.3), 0], (h, w, 1))
            self.color[y : y + h, x : x + w] = color[nearest[0], nearest[1]]
            self.surface[y : y + h, x : x + w] = surface[nearest[0], nearest[1]]

    @staticmethod
    def shrink(values, low, top, w, h):
        """The part between two corners, each texel the mean of what it covers."""
        many = 8
        x = low[0] + (np.arange(w * many) + 0.5) / (w * many) * (top[0] - low[0])
        y = low[1] + (np.arange(h * many) + 0.5) / (h * many) * (top[1] - low[1])
        big = values[np.clip((y * values.shape[0]).astype(int), 0, values.shape[0] - 1)][:, np.clip((x * values.shape[1]).astype(int), 0, values.shape[1] - 1)]
        return big.reshape(h, many, w, many, -1).mean((1, 3))

    def place(self, name, uv):
        """Where a part's own coordinates lie in the sheet, 0 to 1."""
        x, y, w, h = PLACES[name]
        if name == "hair":
            return np.tile([(x + w / 2) / SHEET[0], (y + h / 2) / SHEET[1]], (len(uv), 1))
        low, top = self.boxes[name]
        return ((uv - low) / (top - low) * [w, h] + [x, y]) / SHEET

    def paint(self, skins, pos, area, color):
        """Paints hair on the skin that lies under it."""
        spots = {name: part.points(300_000) for name, part in skins.items()}
        where = np.concatenate([skins[name].at(skins[name].pos, points) for name, points in spots.items()])
        texel = np.concatenate([self.place(name, skins[name].at(skins[name].uv, points)) for name, points in spots.items()])
        size = np.concatenate([np.full(len(points[0]), points[2] / len(points[0])) for points in spots.values()])
        texel = (texel * SHEET).astype(int)
        texel = texel[:, 1] * SHEET[0] + texel[:, 0]
        count = SHEET[0] * SHEET[1]
        under = texel[cKDTree(where).query(pos)[1]]
        shape = SHEET[1], SHEET[0]
        blur = lambda values: ndimage.gaussian_filter(values.reshape(shape), 0.7)
        skin = blur(np.bincount(texel, size, count))
        hair = blur(np.bincount(under, minlength=count) * area)
        mean = np.stack([blur(np.bincount(under, color[:, k], count) * area) for k in range(3)], -1) / np.maximum(hair, 1e-12)[..., None]
        covered = (1 - np.exp(-hair / np.maximum(skin, 1e-9)))[..., None] * (skin > 0)[..., None]
        self.color = self.color * (1 - covered) + mean * covered


def surface_of(inside, low):
    """Triangles between cells above and below a half, with corners where the values cross it (naive surface nets)."""
    solid = inside > 0.5
    corner = np.stack(np.meshgrid([0, 1], [0, 1], [0, 1], indexing="ij"), -1).reshape(-1, 3)
    size = np.array(solid.shape) - 1
    cut = lambda grid, c: grid[c[0] : c[0] + size[0], c[1] : c[1] + size[1], c[2] : c[2] + size[2]]
    total = sum(cut(solid, c).astype(int) for c in corner)
    mixed = (total > 0) & (total < 8)
    number = np.full(size, -1)
    number[mixed] = np.arange(mixed.sum())
    place, count = np.zeros((*size, 3)), np.zeros(size)
    for i, a in enumerate(corner):
        for b in corner[i + 1 :]:
            if np.abs(a - b).sum() == 1:
                va, vb = cut(inside, a), cut(inside, b)
                cross = (va > 0.5) != (vb > 0.5)
                t = np.where(cross, (0.5 - va) / np.where(cross, vb - va, 1), 0)
                place += cross[..., None] * (a + t[..., None] * (b - a))
                count += cross
    pos = (np.argwhere(mixed) + place[mixed] / count[mixed][:, None] + 0.5) * CELL + low
    faces = []
    for axis in range(3):
        u, v = (axis + 1) % 3, (axis + 2) % 3
        step = np.eye(3, dtype=int)
        first, second = np.moveaxis(solid, axis, 0)[:-1], np.moveaxis(solid, axis, 0)[1:]
        for flip, change in ((False, first & ~second), (True, ~first & second)):
            at = np.argwhere(np.moveaxis(change, 0, axis))
            at = at[(at[:, u] > 0) & (at[:, v] > 0)]
            quad = [number[tuple((at - k).T)] for k in (step[u] * 0, step[u], step[u] + step[v], step[v])]
            quad = quad[::-1] if flip else quad
            faces += [np.stack(quad[:3], 1), np.stack([quad[0], quad[2], quad[3]], 1)]
    faces = np.concatenate(faces)
    return pos, faces[(faces >= 0).all(1)]


def normals(pos, tri):
    a, b, c = (pos[tri[:, k]] for k in range(3))
    out = np.zeros_like(pos)
    for k in range(3):
        np.add.at(out, tri[:, k], np.cross(b - a, c - a))
    return out / np.maximum(np.linalg.norm(out, axis=1, keepdims=True), 1e-12)


def turned(normal, pos, tri):
    """Corners left over from a fold or an inner layer can point away from the few triangles that are left, which then
    shade black. Those take the direction of the triangles that meet there."""
    own = (normals(pos, tri) * normal).sum(1)
    _, place = np.unique(pos, axis=0, return_inverse=True)
    place = place.reshape(-1)
    welded = normals(pos[np.unique(place, return_index=True)[1]], place[tri])[place]
    return np.where((own < 0.4)[:, None] & (np.linalg.norm(welded, axis=1) > 0.5)[:, None], welded, normal)


def solid_hair(pos, area, color, skins):
    """One smooth shape round the hair, without the side that lies on the skin."""
    low, top = pos.min(0) - 6 * CELL, pos.max(0) + 6 * CELL
    size = np.ceil((top - low) / CELL).astype(int)
    cell = np.floor((pos - low) / CELL).astype(int)
    covers = np.bincount(np.ravel_multi_index(cell.T, size), minlength=size.prod()).reshape(size) * area / CELL**2
    skin = np.concatenate([part.at(part.pos, part.points(200_000)) for part in skins.values()])
    outward = np.concatenate([part.at(part.normal, part.points(200_000)) for part in skins.values()])
    middle = np.stack(np.meshgrid(*(np.arange(n) for n in size), indexing="ij"), -1).reshape(-1, 3) * CELL + low + CELL / 2
    near, which = cKDTree(skin).query(middle)
    height = (((middle - skin[which]) * outward[which]).sum(1)).reshape(size)
    near = near.reshape(size)
    # A cell that hair covers by about a half looks full. What lies between hair and skin is full too.
    full = ndimage.gaussian_filter(np.minimum(covers, 1.0), 0.8) > 0.3
    full = ndimage.binary_closing(full, iterations=3) | full
    lies_on = ndimage.binary_dilation(full, iterations=3) & (height < 0) & (near < 4 * CELL)
    inside = ndimage.gaussian_filter((full | lies_on).astype(float), 1.0)
    shape, tri = surface_of(inside, low)
    near, which = cKDTree(skin).query(shape)
    buried = ((shape - skin[which]) * outward[which]).sum(1) < -0.002
    tri = tri[~buried[tri].all(1)]
    near, which = cKDTree(pos).query(shape, 40)
    return shape, tri, color[which].mean(1)


def add_level(model, sheet, level, budgets, solid, material):
    parents = {c: i for i, node in enumerate(model.g["nodes"]) for c in node.get("children", [])}
    joints = model.g["skins"][0]["joints"]
    # Eyes stay where they are in his head, so nobody has to turn them.
    still = np.arange(len(joints))
    for i, node in enumerate(joints):
        if model.g["nodes"][node]["name"].startswith("eye"):
            still[i] = joints.index(parents[node])
    whole, corners, count = {}, 0, 0
    for name, (source, wanted) in budgets.items():
        if name == "hair":
            if solid is None:
                continue
            pos, tri, color, head = solid
            near = cKDTree(head.pos).query(pos)[1]
            made_of = 0
            values = dict(pos=pos, normal=normals(pos, tri), uv=np.zeros((len(pos), 2)), joints=head.joints[near], weights=head.weights[near], color=color)
        else:
            part = Part(model, name, source)
            tri, said = part.tri, part.material["extras"]
            made_of = 1 / 3 if said["kind"] != "cloth" else THIN_CLOTH if said.get("thin") else CLOTH
            values = {k: getattr(part, k) for k in ("pos", "normal", "uv", "joints", "weights", "color")}
        before = len(tri)
        tri, off = simplify(tri, values["pos"], values["normal"], values["uv"], wanted)
        use, inverse = np.unique(tri, return_inverse=True)
        made = {k: v[use] for k, v in values.items()}
        made = dict(
            POSITION=np.float32(made["pos"]),
            NORMAL=np.float32(turned(made["normal"], made["pos"], inverse.reshape(-1, 3))),
            TEXCOORD_0=np.round(np.clip(sheet.place(name, made["uv"]), 0, 1) * 65535).astype(np.uint16),
            JOINTS_0=still[made["joints"]].astype(np.uint8),
            WEIGHTS_0=made["weights"],
            COLOR_0=np.round(np.c_[made["color"], np.full(len(use), made_of)] * 65535).astype(np.uint16),
            indices=inverse.reshape(-1, 1).astype(np.uint16) + np.uint16(corners),
        )
        for k, v in made.items():
            whole.setdefault(k, []).append(v)
        corners, count = corners + len(use), count + len(tri)
        print(f"  {name}: {before} -> {len(tri)} triangles, off by {off:.4f}")
    print(f"{level}: {count} triangles, {corners} corners")
    kinds = dict(part.kinds, TEXCOORD_0=dict(componentType=5123, type="VEC2", normalized=True), COLOR_0=dict(componentType=5123, type="VEC4", normalized=True))
    whole = {k: np.concatenate(v) for k, v in whole.items()}
    indices = model.store(whole.pop("indices"), dict(componentType=5123, type="SCALAR"), 34963)
    made = dict(attributes={k: model.store(v, kinds[k], 34962) for k, v in whole.items()}, indices=indices, material=material)
    model.add_part("man" + level, made, part.node)


def add_picture(model, values, name):
    file = io.BytesIO()
    Image.fromarray(np.round(np.clip(values, 0, 1) * 255).astype(np.uint8)).save(file, "JPEG", quality=92, subsampling=0)
    model.blob.extend(b"\0" * (-len(model.blob) % 4))
    g = model.g
    g["bufferViews"].append(dict(buffer=0, byteOffset=len(model.blob), byteLength=len(file.getvalue())))
    model.blob.extend(file.getvalue())
    g["images"].append(dict(name=name, bufferView=len(g["bufferViews"]) - 1, mimeType="image/jpeg"))
    g["textures"].append(dict({k: v for k, v in g["textures"][0].items() if k == "sampler"}, source=len(g["images"]) - 1))
    return dict(index=len(g["textures"]) - 1)


def add(data):
    model = Model(data)
    names = {node.get("name") for node in model.g["nodes"]}
    assert not any(f"man{level}" in names for level in LEVELS), "he has these levels already"
    sheet = Sheet(model)
    skins = {name: Part(model, name, 2) for name in ("face", "neck")}
    points = np.concatenate([part.at(part.pos, part.points(200_000)) for part in skins.values()])
    long = []
    for name in ("brows", "beard", "hair"):
        if f"{name}_LOD3" not in names:
            continue
        hair = hairs(model, Part(model, name, 3))
        off = np.quantile(cKDTree(points).query(hair[0])[0], 0.9)
        print(f"{name} stands {off * 1000:.1f} mm off the skin: {'painted on' if off < PAINTED else 'a solid shape'}")
        if off < PAINTED:
            sheet.paint(skins, *hair)
        else:
            long.append(hair)
    solid = None
    if long:
        area = long[0][1]
        pos, color = (np.concatenate([hair[k] for hair in long]) for k in (0, 2))
        head = Part(model, "face", 2)
        neck = Part(model, "neck", 2)
        for k in ("pos", "joints", "weights"):
            setattr(head, k, np.concatenate([getattr(head, k), getattr(neck, k)]))
        solid = (*solid_hair(pos, area, color, skins), head)
    color, surface = add_picture(model, seen(sheet.color), "small_color"), add_picture(model, sheet.surface, "small_surface")
    cloths = [said for said in (material.get("extras", {}) for material in model.g["materials"]) if said.get("kind") == "cloth"]
    worn = dict(kind="small", sheen=round(float(np.mean([said["sheen"] for said in cloths])), 2), thin=max(said.get("thin", 0) for said in cloths))
    model.g["materials"].append(dict(name="small", pbrMetallicRoughness=dict(metallicFactor=1.0, roughnessFactor=1.0, baseColorTexture=color, metallicRoughnessTexture=surface), occlusionTexture=surface, doubleSided=True, extras=worn))
    for level, (_, budgets) in LEVELS.items():
        add_level(model, sheet, level, budgets, solid, len(model.g["materials"]) - 1)
    return model.bytes(), ["man" + level for level in LEVELS]


def add_all_to_manifest(text, names):
    for name, (height, _) in zip(names, LEVELS.values()):
        text = add_to_manifest(text, [name], height)
    return text


if __name__ == "__main__":
    write(add, add_all_to_manifest, sys.argv[1:])
