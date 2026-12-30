"""Adds things to wear on the head, for some of the men who share this model:
python -m man.add_hats <in.glb> <out.glb> <in.model.ron> <out.model.ron>, after `add_middle` and before `add_dyes`.

Each is a part of its own in every level, cut from the canvas of his trousers, so it needs no picture. The engine leaves
it out for men who go without. It is shaped round his head and hair as they are, so neither shows through."""
import json
import re
import sys

import numpy as np

from .add_small import Part
from .levels import Model, write

# How many corners it has round the head in each level, and how many of the rows of its outline are drawn.
LEVELS = {"0": (72, 1), "1": (56, 1), "2": (40, 1), "2B": (32, 1), "3": (22, 2), "4": (14, 2), "5": (9, 3), "6": (6, 3)}
# Where its edge sits: metres above his brows, and how much lower it gets towards the back.
OVER_BROWS, SLOPE = 0.021, 0.2
# Clear of head and hair, in metres.
ROOM = 0.004
# The part of the trousers' picture that is plain cloth: middle and size.
CLOTH = (0.25, 0.42), 0.16


def outline(name):
    """Strips of rows. A row is: metres out from the head's own width, height above the edge it sits on, share of the
    head's width, how much light gets there, and the coarsest group of levels that has it."""
    if name == "hat":
        wide, top = 0.062, 0.086
        return [
            # Under the brim, its edge, and over it.
            [(-0.006, 0.004, 1, 0.35, 3), (0.012, 0.001, 1, 0.6, 1), (wide * 0.6, -0.003, 1, 0.8, 1), (wide, -0.004, 1, 0.9, 3)],
            [(wide, -0.004, 1, 0.9, 1), (wide + 0.0015, -0.002, 1, 1, 1), (wide, 0.0005, 1, 1, 1)],
            [(wide, 0.0005, 1, 1, 3), (wide * 0.6, 0.0015, 1, 1, 1), (0.014, 0.004, 1, 0.85, 2), (0.003, 0.008, 1, 0.6, 3)],
            # The ribbon.
            [(0.003, 0.008, 1, 0.12, 2), (0.0035, 0.018, 1, 0.12, 1), (0.003, 0.028, 1, 0.12, 2)],
            [(0.003, 0.028, 1, 0.5, 3), (0.0, 0.031, 1, 0.9, 1), (-0.001, 0.05, 1, 1, 1), (-0.004, top - 0.02, 1, 1, 2), (-0.009, top - 0.008, 1, 1, 3), (-0.019, top - 0.001, 1, 1, 1), (0, top + 0.001, 0.72, 1, 2), (0, top + 0.002, 0.35, 1, 1), (0, top + 0.002, 0, 1, 3)],
        ]
    top = 0.079
    # A knitted cap with its edge rolled up. It follows the head, so its rows get narrower by the shape of a skull.
    dome = [(0, 0.022 + (top - 0.022) * np.sin(a), np.cos(a) ** 0.8, 1, level) for a, level in zip(np.radians([0, 14, 28, 42, 55, 67, 78, 90]), (3, 1, 2, 1, 3, 1, 2, 3))]
    return [
        [(-0.004, -0.006, 1, 0.4, 3), (0.000, -0.009, 1, 0.7, 1), (0.0035, -0.004, 1, 0.95, 2), (0.0045, 0.006, 1, 1, 3), (0.004, 0.018, 1, 1, 1), (0.002, 0.0245, 1, 0.8, 2), (0.0, 0.0235, 1, 0.5, 3)],
        [(0, z, share, light, level) if i else (0, z, share, 0.5, level) for i, (_, z, share, light, level) in enumerate(dome)],
    ]


class Head:
    """How far head and hair reach round the place where a hat sits."""

    def __init__(self, model):
        hair, skin, neck = (Part(model, name, 3) for name in ("hair", "face", "neck"))
        brows = Part(model, "brows", 3).pos
        # The file has him facing +X.
        edge = brows[:, 1].max() + OVER_BROWS
        self.pos = np.concatenate([hair.pos, skin.pos, neck.pos])
        above = self.pos[self.pos[:, 1] > edge - 0.03]
        self.middle = (above.min(0) + above.max(0)) / 2
        self.middle[1] = edge - (brows[:, 0].max() - self.middle[0]) * SLOPE
        self.up = np.array([-SLOPE, 1, 0]) / np.hypot(SLOPE, 1)
        self.ahead = np.array([1, SLOPE, 0]) / np.hypot(SLOPE, 1)
        off = self.pos - self.middle
        height = off @ self.up
        off = np.c_[off @ self.ahead, off[:, 2]][(height > -0.004) & (height < 0.05)]
        ways = np.linspace(0, 2 * np.pi, 73)[:-1]
        way = np.c_[np.cos(ways), np.sin(ways)]
        # The outline that a ribbon round it would have, and then as round as cloth makes it.
        reach = (way @ off.T).max(1)
        steps = np.arange(-12, 13)
        soft = np.exp(-((steps / 4) ** 2))
        reach = np.stack([np.roll(reach, k) for k in steps], -1) @ soft / soft.sum()
        points = way * reach[:, None] + np.c_[-way[:, 1], way[:, 0]] * ((np.roll(reach, -1) - np.roll(reach, 1)) / (2 * np.radians(5)))[:, None]
        angle = np.unwrap(np.arctan2(points[:, 1], points[:, 0]))
        order = np.argsort(angle % (2 * np.pi))
        self.angle, self.wide = (angle % (2 * np.pi))[order], np.hypot(*points.T)[order] + ROOM
        self.high = (self.pos - self.middle) @ self.up
        self.high = self.high.max()

    def width(self, angle):
        return np.interp(angle % (2 * np.pi), self.angle, self.wide, period=2 * np.pi)


def shape(name, head, around, group):
    """Corners, directions, picture coordinates, light and triangles."""
    angle = np.linspace(0, 2 * np.pi, around + 1)
    wide = head.width(angle)
    corners, light, uv, tri, strip = [], [], [], [], []
    for number, rows in enumerate(outline(name)):
        rows = [row for row in rows if row[4] >= group]
        if len(rows) < 2:
            continue
        along = 0
        for i, (out, high, share, bright, _) in enumerate(rows):
            # No hat is quite even: the brim dips ahead and behind, and a cap has been pulled on by hand.
            if name == "hat":
                dip = max(out, 0) / 0.062
                uneven = dip * (-0.011 * np.cos(2 * angle) + 0.005 * np.sin(3 * angle + 1) + 0.004 * np.sin(angle + 2) - 0.004)
            else:
                uneven = 0.0025 * np.sin(3 * angle + 0.5) * share + 0.004 * np.cos(angle - 2.5) * (share < 0.6)
            radius = wide * share + out
            place = head.middle + np.outer(radius * np.cos(angle), head.ahead) + np.outer(high + uneven, head.up) + np.outer(radius * np.sin(angle), [0, 0, 1])
            if i:
                along += np.linalg.norm(place - corners[-1], axis=1).mean()
                first = len(corners) * (around + 1)
                a = np.arange(around)
                before, here = first - (around + 1) + a, first + a
                tri += [np.c_[before, here, here + 1], np.c_[before, here + 1, before + 1]]
            corners.append(place)
            light.append(np.full(around + 1, bright))
            # Out and back again, so that it closes without a seam.
            uv.append(np.c_[np.abs(angle / np.pi - 1), np.full(around + 1, along)])
            strip.append(np.full(around + 1, number))
    pos, tri = np.concatenate(corners), np.concatenate(tri)
    area = np.linalg.norm(np.cross(pos[tri[:, 1]] - pos[tri[:, 0]], pos[tri[:, 2]] - pos[tri[:, 0]]), axis=1)
    tri = tri[area > 1e-9]
    # Directions run on across the seam and the top, but not over an edge from one strip to the next.
    _, same = np.unique(np.c_[np.round(pos, 6), np.concatenate(strip)], axis=0, return_inverse=True)
    face = np.cross(pos[tri[:, 1]] - pos[tri[:, 0]], pos[tri[:, 2]] - pos[tri[:, 0]])
    normal = np.zeros_like(pos)
    for k in range(3):
        np.add.at(normal, same.reshape(-1)[tri[:, k]], face)
    normal = normal[same.reshape(-1)]
    return pos, normal / np.linalg.norm(normal, axis=1, keepdims=True), np.concatenate(uv), np.concatenate(light), tri


def add(data):
    model = Model(data)
    g = model.g
    nodes = {node.get("name"): i for i, node in enumerate(g["nodes"])}
    assert "hat_LOD0" not in nodes, "he has hats already"
    head = Head(model)
    print(f"round the head {np.ptp(head.angle * 0 + head.wide) * 100:.1f} cm uneven, {head.wide.mean() * 200:.1f} cm wide, hair reaches {head.high * 100:.1f} cm up")
    trousers = next(m for m in g["materials"] if m["name"] == "trousers")
    joint = next(i for i, node in enumerate(g["skins"][0]["joints"]) if g["nodes"][node]["name"] == "head")
    size = trousers["extras"]["sheet_cm"] / 100
    names = {level: [] for level in LEVELS}
    for name in ("hat", "cap"):
        g["materials"].append(dict(trousers, name=name, extras=dict(trousers["extras"], sheen=0.2 if name == "hat" else 0.8)))
        for level, (around, group) in LEVELS.items():
            pos, normal, uv, light, tri = shape(name, head, around, group)
            beside = nodes[f"face_LOD{level}"] if f"face_LOD{level}" in nodes else nodes[f"man_LOD{level}"]
            like = g["accessors"], g["meshes"][g["nodes"][beside]["mesh"]]["primitives"][0]["attributes"]
            around_cm = 0.32 / size
            uv = np.c_[CLOTH[0][0] + (uv[:, 0] - 0.5) * around_cm, CLOTH[0][1] - CLOTH[1] / 2 + uv[:, 1] / size]
            many = len(pos)
            joints, weights = np.zeros((many, 4), np.uint8), np.zeros((many, 4))
            joints[:, 0], weights[:, 0] = joint, 1
            kinds = {k: like[0][like[1][k]] for k in ("POSITION", "NORMAL", "JOINTS_0", "WEIGHTS_0")}
            whole = kinds["WEIGHTS_0"]["componentType"]
            weights = np.float32(weights) if whole == 5126 else (weights * (255 if whole == 5121 else 65535)).astype(np.uint8 if whole == 5121 else np.uint16)
            attributes = dict(
                POSITION=model.store(np.float32(pos), kinds["POSITION"], 34962),
                NORMAL=model.store(np.float32(normal), kinds["NORMAL"], 34962),
                TEXCOORD_0=model.store(np.float32(uv), dict(componentType=5126, type="VEC2"), 34962),
                JOINTS_0=model.store(joints.astype(np.uint8 if kinds["JOINTS_0"]["componentType"] == 5121 else np.uint16), kinds["JOINTS_0"], 34962),
                WEIGHTS_0=model.store(weights, kinds["WEIGHTS_0"], 34962),
                COLOR_0=model.store(np.round(np.c_[light, light, light, light * 0 + 1] * 65535).astype(np.uint16), dict(componentType=5123, type="VEC4", normalized=True), 34962),
            )
            indices = model.store(tri.reshape(-1, 1).astype(np.uint16), dict(componentType=5123, type="SCALAR"), 34963)
            model.add_part(f"{name}_LOD{level}", dict(attributes=attributes, indices=indices, material=len(g["materials"]) - 1), beside)
            names[level].append(f"{name}_LOD{level}")
            print(f"{name}_LOD{level}: {len(tri)} triangles, {many} corners")
    return model.bytes(), names


def add_to_manifest(text, names):
    """Each level gets the parts made for it."""
    for level, own in names.items():
        text, n = re.subn(rf'(\(nodes: \["(?:face|man)_LOD{level}"[^\]]*)\]', lambda found: found[1] + ", " + json.dumps(own)[1:], text)
        assert n == 1, level
    return text


if __name__ == "__main__":
    write(add, add_to_manifest, sys.argv[1:])
