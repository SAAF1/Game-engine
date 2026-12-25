"""Plain test poses for any man, made here: turns of a few joints, in degrees about x (his left), y (up), z (ahead).
They are not animation. They ask the same of cloth and skin as reaching, stepping and sitting do."""
import numpy as np

from .raster import rodrigues

# joint: (x, y, z). For the right side sideways turns mirror. Arms rest 45 degrees out from the body.
POSES = {
    "arms_down": {"upperarm": (0, 0, -34)},
    "arms_up": {"clavicle": (0, 0, 22), "upperarm": (0, 0, 88), "spine_03": (-6, 0, 0)},
    "reach": {"clavicle": (0, -14, 6), "upperarm": (-62, 0, 0), "lowerarm": (-18, 0, 0), "spine_02": (12, 0, 0)},
    "stride": {"thigh_l": (-32, 0, 0), "calf_l": (14, 0, 0), "thigh_r": (24, 0, 0), "calf_r": (34, 0, 0), "upperarm": (0, 0, -30)},
    "sit": {"thigh": (-84, 0, 0), "calf": (84, 0, 0), "upperarm": (-14, 0, -30), "lowerarm": (-46, 0, 0)},
}


def pose(sk, name):
    """World rotation and position of every joint, as preview.pose gives for clips."""
    turns = {}
    for joint, t in POSES[name].items():
        if joint[-2:] in ("_l", "_r") or joint.startswith("spine"):
            turns[joint] = t
        else:
            turns[f"{joint}_l"], turns[f"{joint}_r"] = t, (t[0], -t[1], -t[2])
    for s in "lr":  # the game gives most of the upper arm's roll back near the shoulder; without roll the twist joint follows
        if f"upperarm_{s}" in turns:
            turns[f"upperarm_tw_{s}"] = turns[f"upperarm_{s}"]
    rest = {n: p for n, _, p in sk}
    out = {}
    for n, p, x in sk:
        R = np.eye(3)
        for a in range(3):
            v = np.zeros(3)
            v[a] = np.radians(turns.get(n, (0, 0, 0))[a])
            R = rodrigues(v) @ R
        out[n] = (out[p][0] @ R, out[p][0] @ (x - rest[p]) + out[p][1]) if p else (R, x)
    return out
