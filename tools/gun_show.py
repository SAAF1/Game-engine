#!/usr/bin/env python3
"""Writes the two scenarios that show guns from all around: single shots, a broadside gun after gun, and all of a side at once.

`gun_show` is in a breeze, `gun_show_storm` in a storm with loose water aboard. The ships are those of `broadside` and
`storm_loose`. Run it again after changing those: python3 tools/gun_show.py
"""

import math
import re
from pathlib import Path

SCENARIOS = Path(__file__).parent.parent / "scenarios"
# Where the barrels of the detailed ship end, from bow to stern. Port is -x.
GUNS = [(3.55, 1.94, -8.57), (3.96, 1.91, -5.51), (3.97, 1.91, -2.5), (3.97, 1.91, 1.5), (3.95, 1.93, 4.51), (3.79, 1.95, 7.53)]
ROLLING = [0.0, 0.3, 0.5, 0.95, 1.2, 1.65]
TOGETHER = [0.02, 0.0, 0.05, 0.03, 0.08, 0.04]


def shot(at, gun, side):
    x, y, z = GUNS[gun]
    return (
        f'        Smoke(at: {at:.2f}, from: "ship", offset: ({side * x}, {y}, {z}), direction: ({side}.0, 0.0, 0.0), '
        "smoke: (amount: 60.0, speed: 90.0, width: 0.3, heat: 1.0)),"
    )


def show(first, side):
    """Two single guns, a rolling broadside and one all at once."""
    shots = [shot(first, 1, side), shot(first + 2.0, 4, side)]
    shots += [shot(first + 4.0 + late, gun, side) for gun, late in enumerate(ROLLING)]
    shots += [shot(first + 9.0 + late, gun, side) for gun, late in enumerate(TOGETHER)]
    return shots


def camera(name, place, look_at, fov, turned):
    """`place` and `look_at` as seen from the ship, which is turned this far. The camera goes with her but doesn't roll."""
    cos, sin = math.cos(turned), math.sin(turned)
    x, y = [f"({p[0] * cos + p[2] * sin:.2f}, {p[1]:.2f}, {p[2] * cos - p[0] * sin:.2f})" for p in (place, look_at)]
    return f'        (name: "{name}", follow: FollowPosition("ship"), position: {x}, look_at: {y}, fov_deg: {fov}),'


def around(turned, side):
    return [
        camera("side", (side * 42, 4, 6), (side * 4, 6, 0), 50.0, turned),
        camera("bow", (side * 17, 3, -36), (side * 6, 4.5, 0), 50.0, turned),
        camera("quarter", (side * 11, 3.6, 19), (side * 6.5, 3, -4), 60.0, turned),
        camera("above", (side * 40, 38, 22), (side * 9, 0, -1), 50.0, turned),
        camera("wide", (side * 105, 9, 30), (side * 8, 10, 4), 45.0, turned),
    ]


def write(name, about, ship, sea, duration, first, side, light, look, more):
    turn = re.search(r"rotation: \(0\.0, ([-\d.]+), 0\.0, ([-\d.]+)\)", ship)
    turned = 2 * math.atan2(float(turn[1]), float(turn[2]))
    lines = [
        "#![enable(implicit_some)]", *[f"// {line}" for line in about], "// Written by tools/gun_show.py.", "(",
        "    seed: 1,", f"    duration: {duration},", f'    sea: "{sea}",', "    objects: [", ship, "    ],",
        "    characters: [],", "    events: [", *show(first, side), "    ],", "    cameras: [", *around(turned, side), *more,
        "    ],", "    shots: [", f'        (at: {first + 0.3}, camera: "side"),', f'        (at: {first + 10}, camera: "above"),',
        "    ],", f"    light: {light},", f'    look: "../assets/looks/{look}.look.ron",', ")", "",
    ]
    (SCENARIOS / f"{name}.scenario.ron").write_text("\n".join(lines))


def ship_of(scenario):
    text = (SCENARIOS / f"{scenario}.scenario.ron").read_text()
    ship = next(line for line in text.splitlines() if '(name: "ship"' in line)
    return ship if "loose: ()" in ship else re.sub(r"\)\),$", "), loose: ()),", ship)


write("gun_show", ["Guns of one ship in a breeze: two single ones, a broadside gun after gun, and one all at once."],
      ship_of("broadside"), "seas_breeze.sea.ron", 75.0, 5.0, -1, "Morning", "golden-left", [])
write("gun_show_storm", ["The same in a storm, with loose water aboard. `--loose` draws it."],
      ship_of("storm_loose"), "storm.sea.ron", 60.0, 18.0, -1, "Overcast", "golden", [
          '        (name: "rail", follow: FollowPose("ship"), position: (1.8, 3.4, 3.6), look_at: (-2.6, 2.0, -3.5), fov_deg: 65.0),',
      ])
