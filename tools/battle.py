"""Writes scenarios/battle.scenario.ron and scenarios/battle_four_ships.scenario.ron out of crowd.scenario.ron: men who
walk, crates on deck, more ships. For measuring speed: `python3 tools/battle.py`."""
import math
import re
from pathlib import Path

folder = Path(__file__).parent.parent / "scenarios"
crowd = (folder / "crowd.scenario.ron").read_text()
lines = crowd.splitlines()
ships = [line for line in lines if "detailed_ship" in line]
men = [line for line in lines if '(name: "man' in line and "height" in line]
cameras = crowd[crowd.index("    cameras: [") :]
SIN, COS = 0.8660254037844386, -0.5  # All ships are turned by 120 degrees.


def place(line):
    return [float(v) for v in re.search(r"position: \(([^)]*)\)", line).group(1).split(",")]


def moved(line, x, z):
    px, py, pz = place(line)
    return re.sub(r"position: \([^)]*\)", f"position: ({px + x:.3f}, {py}, {pz + z:.3f})", line, count=1)


def renamed(line, name):
    return re.sub(r'name: "[^"]*"', f'name: "{name}"', line, count=1)


def crate(name, ship, x, z):
    at = place(ship)
    px, pz = at[0] + COS * x + SIN * z, at[2] - SIN * x + COS * z
    return (
        f'        (name: "{name}", body: (kind: Dynamic, layer: Prop, shape: Box(half: (0.25, 0.25, 0.25)), pose: '
        f"(position: ({px:.3f}, 2.7, {pz:.3f}), rotation: (0.0, {SIN}, 0.0, 0.5)), motion: (linear: (-4.76, 0.0, 2.75), "
        "angular: (0.0, 0.0, 0.0)), mass: 20.0, center_of_mass: None, friction: 0.8, restitution: 0.0, "
        "continuous: false), float: None, model: None),"
    )


def scenario(name, about, objects, people, events, sea="storm"):
    text = "#![enable(implicit_some)]\n" + about + "// Made by tools/battle.py.\n(\n    seed: 1,\n    duration: 420.0,\n"
    text += f'    sea: "{sea}.sea.ron",\n    objects: [\n' + "\n".join(objects) + "\n    ],\n    characters: [\n"
    text += "\n".join(people) + "\n    ],\n    events: [\n" + "\n".join(events) + "\n    ],\n" + cameras
    if not text.endswith("\n"):
        text += "\n"
    (folder / name).write_text(text)


rows = [-7.7, -5.8, -3.9, -2.0, 0.0, 1.9, 3.7, 5.6, 7.6, 9.4]
crates = [
    crate(f"crate {i * 20 + j * 2 + k + 1}", ship, x, z)
    for i, ship in enumerate(ships)
    for j, z in enumerate(rows)
    for k, x in enumerate((-1.75, 1.85))
]
keep = [line.rstrip() for line in lines if "Walk(" in line]
# Along the ship and back again. All turn at the same moment, so that nobody runs into the next one, but each has a pace
# of his own: up to 14 % slower than `speed`, spread evenly by the golden ratio. So their feet drift apart.
turn, speed = 15.0, 0.3
walks = []
for step in range(int(420 / turn)):
    for i in range(2, 101):
        way = (speed if step % 2 else -speed) * (1 - 0.14 * (i * 0.6180339887 % 1))
        walks.append(f'        Walk(at: {step * turn}, character: "man {i}", input: (walk: ({SIN * way:.3f}, 0.0, {COS * way:.3f}), jump: false)),')
scenario(
    "battle.scenario.ron",
    "// Two ships side by side in a storm, a hundred men walking about on them, forty loose crates. For measuring speed, on a\n"
    "// computer with a real graphics card.\n",
    ships + crates,
    men,
    keep + walks,
)

ahead = (-0.8660254, 0.5)
first, second = place(ships[0]), place(ships[1])
objects, people = list(ships), list(men)
for i, (metres, ship) in enumerate(((70.0, 0), (60.0, 1))):
    x, z = ahead[0] * metres, ahead[1] * metres
    objects.append(renamed(moved(ships[ship], x, z), f"ship {i + 3}"))
    for j, man in enumerate(men[50:] + men[50:]):
        # The second fifty stand between the first.
        x2, z2 = (second[0], second[2])
        to = place(ships[ship])
        dx, dz = to[0] - x2 + x, to[2] - z2 + z
        if j >= 50:
            dx, dz = dx + SIN * 0.95, dz + COS * 0.95
        people.append(renamed(moved(man, dx, dz), f"man {100 + i * 100 + j + 1}"))
more = []
for j, man in enumerate(men[50:] + men[50:]):
    # A hundred on each of the four: fifty more on the first two.
    to = place(ships[0]) if j < 50 else (second[0], 0.0, second[2])
    dx, dz = to[0] - second[0] + SIN * 0.95, to[2] - second[2] + COS * 0.95
    more.append(renamed(moved(man, dx, dz), f"man {300 + j + 1}"))
scenario(
    "battle_four_ships.scenario.ron",
    "// Four ships in a storm with a hundred men on each, to find out how much fits into the picture.\n",
    objects,
    people + more,
    keep,
)

# The same with guns, which six ports on each side of every ship have. Every gun fires again after 30 seconds, one after
# the other along a side, and no two ships at the same moment. For measuring what smoke costs.
ports = [(3.55, 1.94, -8.57), (3.96, 1.91, -5.51), (3.97, 1.91, -2.5), (3.97, 1.91, 1.5), (3.95, 1.93, 4.51), (3.79, 1.95, 7.53)]
shots = []
for turn in range(8):
    for i, ship in enumerate(re.search(r'name: "([^"]*)"', line).group(1) for line in objects):
        for side in (-1.0, 1.0):
            for j, (x, y, z) in enumerate(ports):
                at = 2.0 + turn * 30.0 + i * 7.0 + (side + 1.0) * 1.7 + j * 0.45
                shots.append((at, ship, (side * x, y, z), side))
fired = [
    f'        Smoke(at: {at:.2f}, from: "{ship}", offset: {offset}, direction: ({side}, 0.0, 0.0), '
    "smoke: (amount: 60.0, speed: 90.0, width: 0.3, heat: 1.0)),"
    for at, ship, offset, side in sorted(shots)
]
scenario(
    "battle_guns.scenario.ron",
    "// Four ships in a breeze with a hundred men on each and twelve guns that fire twice a minute, to measure smoke. A storm\n// would blow it away at once.\n",
    objects,
    people + more,
    keep + fired,
    "seas_breeze",
)
