"""Adds the very last detail level to a man, for wide shadow maps and for men a few pixels tall:
python -m man.add_speck <in.glb> <out.glb> <in.model.ron> <out.model.ron>, after `add_far`.

A few hundred triangles in one part instead of 2,800 in 11, so a map draws all men of a crowd at once. It has no pictures:
each part of him has the average colour that he shows there."""
import sys

import numpy as np

from .add_far import Model, add_to_manifest, as_share, simplify

LEVEL = "_LOD5"
# Share of the picture's height below which it is drawn: about 14 pixels from head to foot in a picture of 1440 lines.
FROM = 0.012
# Of each part: the level it is made from, and its triangles. Hair and beard are left out.
PARTS = dict(face=(2, 90), neck=(4, 16), body=(2, 110), kerchief=(4, 24), shirt=(3, 130), trousers=(1, 90))


def add(data):
    model = Model(data)
    g = model.g
    nodes = {node.get("name"): i for i, node in enumerate(g["nodes"])}
    assert LEVEL not in "".join(name or "" for name in nodes), "he has this level already"
    whole, corners, count = {}, 0, 0
    for name, (level, wanted) in PARTS.items():
        part = g["meshes"][g["nodes"][nodes[f"{name}_LOD{level}"]]["mesh"]]["primitives"][0]
        values = {k: model.read(i) for k, i in part["attributes"].items()}
        tri = model.read(part["indices"]).reshape(-1, 3).astype(np.int64)
        uv = as_share(values.pop("TEXCOORD_0"))
        picture = model.picture(g["materials"][part["material"]]["pbrMetallicRoughness"]["baseColorTexture"]["index"])
        seen = np.asarray(picture, np.float32) / 255
        at = (np.clip(uv % 1, 0, 0.9999) * [picture.width, picture.height]).astype(int)
        light = np.where(seen <= 0.04045, seen / 12.92, ((seen + 0.055) / 1.055) ** 2.4)[at[:, 1], at[:, 0]]
        before = len(tri)
        tri, off = simplify(tri, values["POSITION"], values["NORMAL"], uv * 0, wanted)
        use, inverse = np.unique(tri, return_inverse=True)
        color = np.round(np.r_[light.mean(0), 1] * 65535).astype(np.uint16)
        made = {k: v[use] for k, v in values.items() if k != "COLOR_0"}
        made |= dict(COLOR_0=np.tile(color, (len(use), 1)), indices=inverse.reshape(-1, 1).astype(np.uint16) + corners)
        for k, v in made.items():
            whole.setdefault(k, []).append(v)
        corners, count = corners + len(use), count + len(tri)
        print(f"{name}: {before} -> {len(tri)} triangles, off by {off:.4f}, {light.mean(0).round(3)}")
    print(f"{count} triangles, {corners} corners")
    kinds = {k: g["accessors"][i] for k, i in part["attributes"].items()}
    kinds["COLOR_0"] = dict(componentType=5123, type="VEC4", normalized=True)
    whole = {k: np.concatenate(v) for k, v in whole.items()}
    indices = model.store(whole.pop("indices"), dict(componentType=5123, type="SCALAR"), 34963)
    g["materials"].append(dict(name="speck", pbrMetallicRoughness=dict(metallicFactor=0.0, roughnessFactor=0.9), doubleSided=True))
    made = dict(attributes={k: model.store(v, kinds[k], 34962) for k, v in whole.items()}, indices=indices, material=len(g["materials"]) - 1)
    model.add_part("man" + LEVEL, made, nodes[f"{name}_LOD{level}"])
    return model.bytes(), ["man" + LEVEL]


if __name__ == "__main__":
    source, target, manifest, new_manifest = sys.argv[1:]
    data, names = add(open(source, "rb").read())
    text = add_to_manifest(open(manifest).read(), names, FROM)
    with open(target, "wb") as file:
        file.write(data)
    with open(new_manifest, "w") as file:
        file.write(text)
