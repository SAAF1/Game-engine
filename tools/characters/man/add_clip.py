"""Adds a movement from moves.py to a man who is built already: python -m man.add_clip <in.glb> <out.glb> <name>."""
import json
import struct
import sys

import numpy as np

from . import moves


def add(data, name):
    n = struct.unpack("<I", data[12:16])[0]
    g, blob = json.loads(data[20 : 20 + n]), bytearray(data[28 + n :])
    parents = {c: i for i, node in enumerate(g["nodes"]) for c in node.get("children", [])}
    joints = g["skins"][0]["joints"]
    bones = {i: g["nodes"][i]["name"] for i in joints}
    at = {}
    for i in joints:  # parents come first
        at[i] = np.array(g["nodes"][i]["translation"], float) + at.get(parents[i], 0)
    # the game's axes and metres -> the workshop's and centimetres
    sk = [(bones[i], bones.get(parents[i]), np.array([-p[2], p[1], p[0]]) * 100) for i, p in at.items()]
    index = {name: i for i, name in bones.items()}

    def accessor(values, kind, **more):
        blob.extend(b"\0" * (-len(blob) % 4))
        raw = np.asarray(values, np.float32).tobytes()
        g["bufferViews"].append(dict(buffer=0, byteOffset=len(blob), byteLength=len(raw)))
        blob.extend(raw)
        g["accessors"].append(dict(bufferView=len(g["bufferViews"]) - 1, componentType=5126, count=len(values), type=kind, **more))
        return len(g["accessors"]) - 1

    clip = moves.clip(sk, name)
    times = clip["channels"][0][2]
    clock = accessor(times, "SCALAR", min=[float(times[0])], max=[float(times[-1])])
    channels, samplers = [], []
    for bone, path, _, values in clip["channels"]:
        samplers.append(dict(input=clock, output=accessor(values, "VEC4" if path == "rotation" else "VEC3"), interpolation="LINEAR"))
        channels.append(dict(sampler=len(samplers) - 1, target=dict(node=index[bone], path=path)))
    g["animations"] = [a for a in g["animations"] if a["name"] != name]
    g["animations"].append(dict(name=name, channels=channels, samplers=samplers, extras=clip["extras"]))
    blob.extend(b"\0" * (-len(blob) % 4))
    g["buffers"][0]["byteLength"] = len(blob)
    text = json.dumps(g, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    head = struct.pack("<4sII", b"glTF", 2, 28 + len(text) + len(blob))
    return head + struct.pack("<I4s", len(text), b"JSON") + text + struct.pack("<I4s", len(blob), b"BIN\0") + bytes(blob)


if __name__ == "__main__":
    source, target, name = sys.argv[1:]
    data = open(source, "rb").read()
    with open(target, "wb") as file:
        file.write(add(data, name))
