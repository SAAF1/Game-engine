"""Adds a detail level between `_LOD2` and `_LOD3`, for the men who stand round you on deck:
python -m man.add_middle <in.glb> <out.glb> <in.model.ron> <out.model.ron>.

The shirt of `_LOD3` has gaps and its hair is flat cards. Both show from 300 pixels up, so this one is made from
`_LOD2`: half the triangles of all but the clothes, and half its single hairs at twice the width."""
import json
import re
import sys

import numpy as np

from .add_far import Model, as_share, simplify

LEVEL = "_LOD2B"
# From which share of the picture's height up the finest three levels are drawn: a ball around him, so a man who fills
# the height has 1.2. Compared in pairs at 1440 lines: closer than this, the next level's hair looks spiky.
FROM = (1.5, 0.85, 0.45)
# Triangles of each part that is made simpler. `USED` comes from other levels as it is: a simpler shirt or simpler
# trousers get dark spots at the collar and in the folds.
PARTS = dict(face=1900, neck=260, eye_r=160, eye_l=160, body=1300, kerchief=900, kerchief_back=100, shirt_back=160, trousers_back=140)
# Clothes keep their edges, or gaps open where two pieces meet.
BARE = ["face", "neck", "eye_r", "eye_l", "body"]
USED = ["shirt_LOD2", "trousers_LOD2", "tears_LOD3", "mouth_LOD3", "beard_LOD2", "buttons_LOD3"]
# Of the single hairs: how many stay, and how much wider they get.
HAIRS = dict(hair_strands=(0.5, 1.9), brows_strands=(0.5, 1.8))


def fewer_hairs(lines, uv, share, wider):
    """Keeps some of the hairs, each a row of points joined by lines. `uv` holds the radius."""
    starts = np.r_[True, lines[1:, 0] != lines[:-1, 1]]
    hair = np.cumsum(starts) - 1
    keep = np.random.default_rng(3).permutation(hair[-1] + 1)[: round((hair[-1] + 1) * share)]
    uv = np.float32(as_share(uv) * [1, wider])
    return lines[np.isin(hair, keep)], uv


def add(data):
    model = Model(data)
    g = model.g
    nodes = {node.get("name"): i for i, node in enumerate(g["nodes"])}
    assert not any(name and name.endswith(LEVEL) for name in nodes), "he has this level already"
    names, total = [], 0
    for name in [*PARTS, *HAIRS]:
        source = nodes[f"{name}_LOD2"]
        part = g["meshes"][g["nodes"][source]["mesh"]]["primitives"][0]
        like = {k: g["accessors"][i] for k, i in part["attributes"].items()}
        values = {k: model.read(i) for k, i in part["attributes"].items()}
        made = {k: v for k, v in part.items() if k in ("material", "mode")}
        corners = model.read(part["indices"]).astype(np.int64)
        if name in PARTS:
            shape, off = simplify(corners.reshape(-1, 3), values["POSITION"], values["NORMAL"], as_share(values["TEXCOORD_0"]), PARTS[name], name not in BARE)
            print(f"{name}: {len(corners) // 3} -> {len(shape)} triangles, off by {off:.4f}")
            total += len(shape)
        else:
            like["TEXCOORD_0"] = dict(componentType=5126, type="VEC2")
            shape, values["TEXCOORD_0"] = fewer_hairs(corners.reshape(-1, 2), values["TEXCOORD_0"], *HAIRS[name])
            print(f"{name}: {len(corners) // 2} -> {len(shape)} pieces of hair")
            total += 2 * len(shape)
        use, inverse = np.unique(shape, return_inverse=True)
        made["attributes"] = {k: model.store(v[use], like[k], 34962) for k, v in values.items()}
        made["indices"] = model.store(inverse.reshape(-1, 1).astype(np.uint16), dict(componentType=5123, type="SCALAR"), 34963)
        model.add_part(name + LEVEL, made, source)
        names.append(name + LEVEL)
    print(f"{total} triangles, and what it shares with other levels")
    return model.bytes(), names + USED


def add_to_manifest(text, names):
    """Puts the level behind the third, and moves the limits of the first three."""
    rows = list(re.finditer(r" *\(nodes: (\[.*?\]), min_screen_height: ([\d.]+)\),\n", text))
    assert "face_LOD2" in rows[2][1]
    row = "        (nodes: {}, min_screen_height: {}),\n"
    new = [row.format(old[1], height) for old, height in zip(rows, FROM)] + [row.format(json.dumps(names), rows[2][2])]
    return text[: rows[0].start()] + "".join(new) + text[rows[2].end() :]


if __name__ == "__main__":
    source, target, manifest, new_manifest = sys.argv[1:]
    data, names = add(open(source, "rb").read())
    text = add_to_manifest(open(manifest).read(), names)
    with open(target, "wb") as file:
        file.write(data)
    with open(new_manifest, "w") as file:
        file.write(text)
