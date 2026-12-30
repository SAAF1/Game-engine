"""Adds what men who share this model may look like: python -m man.add_dyes <in.glb> <out.glb> <recipe.toml>, last.

The engine picks for each man from the lists in `[many]` and colours the same pictures for him (`dyes.wesl`), so a
hundred of them cost no more to draw than one repeated a hundred times. The lists go into the materials' extras."""
import sys
import tomllib

import numpy as np

from .add_small import CODES, Part, light, look_up, picture
from .levels import Model

# Parts with the same choice go together: `man` is skin and hair, `clothes` are shirt and trousers.
CHOICES = ["man", "clothes", "kerchief", "hat", "cap"]
WORN = dict(shirt="clothes", trousers="clothes", kerchief="kerchief")
# Made by `add_hats`. A man wears one of them or none, and none if he is as the file has him.
ON_HEADS = ["hat", "cap"]
# As the engine takes them.
MOST = 8


def brightness(values):
    return values @ [0.2126, 0.7152, 0.0722]


def mean(model, name, level):
    """Average colour of a part, as light."""
    part = Part(model, name, level)
    points = part.points(200_000)
    color = part.at(part.color, points)
    if "baseColorTexture" in part.material["pbrMetallicRoughness"]:
        texel = look_up(picture(model, part.material["pbrMetallicRoughness"]["baseColorTexture"]), part.at(part.uv, points))
        drawn = texel[:, 3] > part.material.get("alphaCutoff", 0)
        color = (light(texel[:, :3]) * color)[drawn]
    return color.mean(0)


def as_light(color):
    return light(np.array(color) / 255)


def dyes(model, many):
    """For skin, hair and each of the clothes: what the engine has to know."""
    row = lambda choice, bright, colors: dict(choice=CHOICES.index(choice), mean=round(float(bright), 4), shade=many["shade"][choice], colors=[[round(float(c), 4) for c in color] for color in colors])
    # As the file has him.
    own = [1, 1, 1, 0]
    assert all(len(many[name]) < MOST for name in ("men", *CHOICES[1:3])) and all(len(many[name]) <= MOST for name in ON_HEADS), f"at most {MOST - 1} of each"
    assert sum(many["share"].values()) <= 1
    face = mean(model, "face", 2)
    # Skin keeps the red and the brown of its own picture and is only tinted.
    made = dict(skin=row("man", brightness(face), [own] + [[*as_light(one["skin"]) / face, 0] for one in many["men"]]))
    made["hair"] = row("man", brightness(mean(model, "hair", 3)), [own] + [[*as_light(one["hair"]), 1] for one in many["men"]])
    for name, choice in WORN.items():
        colors = [one[name] if isinstance(one, dict) else one for one in many[choice]]
        made[name] = row(choice, brightness(mean(model, name, 2)), [own] + [[*as_light(color), 1] for color in colors])
    for name in ON_HEADS:
        made[name] = row(name, brightness(mean(model, name, 2)), [[*as_light(color), 1] for color in many[name]])
    return made


def add(data, recipe):
    model = Model(data)
    made = dyes(model, recipe["many"])
    for name, one in made.items():
        print(f"{name}: average brightness {one['mean']}, {len(one['colors'])} to choose from")
    parts = dict(strands="hair", hair="hair", skin_face="skin", skin_neck="skin", skin_body="skin")
    parts |= {name + side: name for name in WORN for side in ("", "_back")} | {name: name for name in ON_HEADS}
    # In the levels in one part, by what the alpha of a corner says.
    whole = [None] * 7
    for name, code in CODES.items():
        whole[code] = made.get({"face": "skin", "neck": "skin", "body": "skin"}.get(name, name))
    for material in model.g["materials"]:
        name = material["name"]
        if name in parts:
            material["extras"]["dyes"] = made[parts[name]]
            if name in ON_HEADS:
                # Of the men in a row from 0 to 1, those from here to there wear it.
                start = sum(recipe["many"]["share"][other] for other in ON_HEADS[: ON_HEADS.index(name)])
                material["extras"]["worn"] = [start, start + recipe["many"]["share"][name]]
            if name in ("skin_face", "skin_neck"):
                # The scalp is painted dark under his hair.
                material["extras"]["scalp"] = made["hair"]
        elif name in ("small", "speck"):
            material["extras"]["dyes"] = whole
    return model.bytes()


if __name__ == "__main__":
    source, target, recipe = sys.argv[1:]
    data = add(open(source, "rb").read(), tomllib.load(open(recipe, "rb")))
    with open(target, "wb") as file:
        file.write(data)
