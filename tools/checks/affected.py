#!/usr/bin/env python3
"""Works out which checks a change needs, from the files it changes. See README.md here.

  python3 tools/checks/affected.py [--files a b ...]    Without files: everything that differs from origin/main.

When in doubt it says "everything". After merging, `main` checks what changed since its last green round, and once a day
everything. So a wrong answer here is found within a day. Only "Every scenario ends as on main" isn't made up for later: it
compares with `main`.
"""
import argparse
import json
import os
import re
import subprocess
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]

# A name that ends in `/` stands for all that is in the folder. The first list that has a file decides.
EVERYTHING = [
    "Cargo.lock", "Cargo.toml", "rust-toolchain.toml", "rustfmt.toml", ".cargo/", ".gitattributes", ".gitignore", "vendor/",
    ".github/workflows/ci.yml", "tools/checks/", "tools/setup-vm.sh",
    "xtask/Cargo.toml", "xtask/src/main.rs", "xtask/src/check.rs", "xtask/src/check/",
]
# Only these run Windows before merging: what builds differently there, and what runs the checks.
WINDOWS = [
    "vendor/", "rust-toolchain.toml", ".cargo/", ".gitattributes", ".github/workflows/ci.yml", "tools/checks/",
    "xtask/Cargo.toml", "xtask/src/main.rs", "xtask/src/check.rs", "xtask/src/check/",
]
# No check reads these, apart from the quick ones that always run.
NOTES = [
    "docs/", "collab/", "assets/references/", "assets/raw/",
    "tools/characters/", "tools/surface-noise/", "tools/battle.py", "tools/gun_show.py",
    ".github/live-scene.txt", ".github/mac-shot.txt", ".github/mac-test.txt", ".github/speed.txt",
    ".github/workflows/live-scene.yml", ".github/workflows/mac-shot.yml", ".github/workflows/mac-test.yml",
    ".github/workflows/speed-test.yml", ".github/workflows/speed.yml",
]
# Water follows from these, so all of its pictures are drawn again. `eng-light` and `eng-env` light and move it.
WATER_CRATES = ["eng-core", "eng-ocean", "eng-env", "eng-light"]
# Water is cut out of hulls with the first, and its tests play scenes with the second.
WATER_FILES = ["crates/eng-assets/src/lib.rs", "crates/eng-sim/src/fake.rs"]
# The parts of `eng-bevy` that no water depends on. Everything else there counts as water.
NOT_WATER = [
    "crates/eng-bevy/src/character/", "crates/eng-bevy/src/skins.rs", "crates/eng-bevy/src/bench.rs",
    "crates/eng-bevy/src/bench/", "crates/eng-bevy/src/bench_physics.rs", "crates/eng-bevy/src/bin/",
]
# Except these two: water is lit by the lamps in them.
WATER_AFTER_ALL = ["crates/eng-bevy/src/character/common.wesl", "crates/eng-bevy/src/character/mod.rs"]
# The parts that do draw it, and every shader outside `NOT_WATER`. The rest of `eng-bevy` only leads there: its
# slow pictures wait until after merging, and the quick ones run at once.
DRAWS_WATER = [
    "crates/eng-bevy/src/water/", "crates/eng-bevy/src/cinema/", "crates/eng-bevy/src/surface/", "crates/eng-bevy/src/indoors/",
    "crates/eng-bevy/src/shaders.rs", "crates/eng-bevy/src/look.rs", "crates/eng-bevy/Cargo.toml",
]
# Tests that draw the water, and the files they name.
WATER_CODE = "crates/eng-bevy/src/water"
# It names a model that moved away, so no version can play it.
CANT_PLAY = "scenarios/sea.scenario.ron"
BY_HAND = ("To run everything now, Windows too, write `Check everything` on a line of its own in the text of the pull "
           "request, and push.")
LINUX_PARTS, FEW_LINUX_PARTS, WINDOWS_PARTS = 5, 2, 2


def inside(path, names):
    return any(path.startswith(name) if name.endswith("/") else path == name for name in names)


class Repo:
    """What the checked-out files say: the crates, who uses whom, and which file names which."""

    def __init__(self, root=ROOT):
        self.root = root
        top = tomllib.loads((root / "Cargo.toml").read_text())["workspace"]
        folders = sorted(f for member in top["members"] for f in root.glob(member) if (f / "Cargo.toml").is_file())
        files = {f.relative_to(root).as_posix(): tomllib.loads((f / "Cargo.toml").read_text()) for f in folders}
        self.folders = {folder + "/": file["package"]["name"] for folder, file in files.items()}
        # Those that never build Bevy.
        self.fast = {files[folder]["package"]["name"] for folder in top["default-members"]}
        self.users = {name: set() for name in self.folders.values()}
        for file in files.values():
            for used in uses(file) & self.users.keys():
                self.users[used].add(file["package"]["name"])
        self.data = {
            path.relative_to(root).as_posix(): words(path.read_text(errors="replace"))
            for folder in ["scenarios", "sandboxes", "xtask/scenarios"] for path in (root / folder).rglob("*.ron")
        }
        self.code = {
            name: words("".join(path.read_text(errors="replace") for path in (root / folder).rglob("*.rs")))
            for folder, name in self.folders.items()
        }
        self.water_code = "".join(path.read_text(errors="replace") for path in (root / WATER_CODE).rglob("*.rs"))
        self.water = words(self.water_code)

    def crate(self, path):
        return next((name for folder, name in self.folders.items() if path.startswith(folder)), None)

    def built_on(self, names):
        """These crates and all that use them, directly or not."""
        found, queue = set(names), list(names)
        while queue:
            for user in self.users[queue.pop()] - found:
                found.add(user)
                queue.append(user)
        return found

    def named_by(self, path):
        """Every scene or other text file that names this one, or names one that does, and itself."""
        found, queue = set(), [path]
        while queue:
            path = queue.pop()
            if path not in found:
                found.add(path)
                queue += [other for other, text in self.data.items() if names(text, path)]
        return found


def uses(manifest):
    kinds = [manifest, *manifest.get("target", {}).values()]
    return {name for kind in kinds for key in ["dependencies", "dev-dependencies", "build-dependencies"]
            for name in kind.get(key, {})}


def words(text):
    """Everything in a text that may be a file's name, with what follows it: `m1.sea`, `m1"` or `m1/`."""
    return set(re.findall(r'(?<=["/])[\w-]+(?:\.\w+|["/])', text))


def names(found, path, whole=False):
    """Whether these words name this file, with or without its ending. A model goes by its folder's name too.
    `whole`: a bare "storm" isn't enough for `storm.scenario.ron`."""
    path = Path(path)
    stem, _, ending = path.name.partition(".")
    kind = ending.split(".")[0]
    if f"{stem}.{kind}" in found or f'{stem}"' in found and (kind == "model" or not whole):
        return True
    in_a_folder = path.parts[:2] == ("assets", "cooked") and len(path.parts) > 3
    return in_a_folder and any(re.split(r'[."/]', word)[0] == path.parts[2] for word in found)


class Plan:
    def __init__(self):
        self.everything = []  # Why.
        self.water = []
        self.water_later = []  # After merging is soon enough.
        self.crates = {}  # Whose tests run, and the file that asks for it.
        self.windows = False
        self.pictures = self.soak = self.long = self.cooker = self.speakers = False
        self.same_all = False
        self.same = set()  # Only these scenes.

    def run_everything(self, why):
        self.everything.append(why)
        self.windows = True

    def add(self, crates, why):
        for crate in crates:
            self.crates.setdefault(crate, why)


def plan(files, repo):
    result = Plan()
    if not files:
        result.run_everything("no changed file was found")
    for path in files:
        if re.fullmatch(r"[\w./@+-]+", path):
            look_at(path, repo, result)
        else:
            # It could end a line and add another answer, or split a command.
            result.run_everything("a file with an odd name")
    return result


def look_at(path, repo, to):
    crate = repo.crate(path)
    if inside(path, EVERYTHING):
        to.everything.append(path)
        to.windows |= inside(path, WINDOWS)
    elif path == "assets/CREDITS.md":
        to.add(["xtask"], path)
    elif path.endswith(".md") or inside(path, NOTES):
        pass
    elif path.startswith("assets/cooked/"):
        # `eng-assets` loads every model there. The cooker makes some of them again and compares.
        scenes = repo.named_by(path)
        to.add({"eng-assets", "xtask"} | {c for c, text in repo.code.items() if any(names(text, s) for s in scenes)}, path)
        to.cooker = True
        to.same |= {s for s in scenes if s.endswith(".scenario.ron")}
        water(scenes, repo, to, path)
    elif path.startswith("assets/surfaces/"):
        # The detailed ship and the shore are made with these.
        to.add(["xtask"], path)
        to.cooker = to.same_all = True
    elif path.startswith("assets/materials/"):
        # Values that the simulation reckons with, as if they stood in its code. The cooker weighs pieces with them.
        code("eng-sim", path, repo, to)
        to.cooker = True
    elif path.startswith("assets/lines/"):
        # The same for ropes, and `xtask` looks up their materials.
        code("eng-cloth", path, repo, to)
        to.add(["xtask"], path)
    elif path.startswith(("assets/looks/", "assets/skies/")):
        to.add(["eng-bevy", "xtask"], path)
        water(repo.named_by(path), repo, to, path)
    elif path.endswith(".ron") and path.startswith(("scenarios/", "sandboxes/naval/scenarios/", "xtask/scenarios/")):
        # Many tests put the names of scenes together, so everyone who plays scenes is asked.
        scenes = repo.named_by(path)
        to.add(repo.built_on(["eng-ocean", "eng-assets"]), path)
        if any(s.startswith("sandboxes/naval/") or names(repo.code["naval"], s) for s in scenes):
            to.soak = to.long = True
        to.same |= {s for s in scenes if s.endswith(".scenario.ron")}
        water(scenes, repo, to, path)
        if path.endswith(".sea.ron"):
            to.water.append(path)
    elif path.startswith("tools/cooker/") and crate is None:
        to.cooker = to.same_all = True
    elif path.startswith("tools/mac-speed-test/"):
        to.add(["eng-bevy"], path)  # One of its tests loads the ship from there.
    elif path.startswith("tools/external-project/"):
        to.add(["eng-bevy"], path)
    elif path.startswith("xtask/src/visual/") or crate == "shader-check":
        to.add(["xtask", "shader-check"], path)
        to.pictures = True
    elif crate == "xtask":
        to.add([crate], path)
        to.soak = to.same_all = True
    elif crate:
        inner = path.removeprefix(next(f for f in repo.folders if path.startswith(f)))
        if inner.startswith(("tests/", "benches/", "examples/")):
            # Nobody who uses the crate gets these.
            to.add([crate], path)
            to.long |= crate in ["eng-physics", "naval"]
        else:
            code(crate, path, repo, to)
        to.speakers |= crate == "eng-audio" or "eng-audio" in to.crates
    else:
        to.everything.append(f"{path}, which no rule in tools/checks/affected.py knows")


def code(crate, path, repo, to):
    all_users = repo.built_on([crate])
    to.add(all_users, path)
    # `xtask` holds the program that plays every scene.
    to.same_all |= "xtask" in all_users
    to.soak |= "naval" in all_users
    to.long |= "naval" in all_users
    separate = inside(path, NOT_WATER) and not inside(path, WATER_AFTER_ALL)
    if crate in WATER_CRATES or path in WATER_FILES:
        to.water.append(path)
    elif crate == "eng-bevy" and not separate:
        draws = inside(path, DRAWS_WATER) or path.endswith(".wesl")
        (to.water if draws else to.water_later).append(path)


def water(scenes, repo, to, path):
    # The tests there write whole names. A test here watches that it stays so.
    if any(names(repo.water, scene, whole=True) for scene in scenes):
        to.water.append(path)


def slow_water(result, on_main):
    """The files that ask for the slow pictures of water in this round."""
    return result.water + (result.water_later if on_main else [])


def jobs(result, repo, on_main=False):
    """What `ci.yml` reads. Every value is text."""
    everything = bool(result.everything)
    water = slow_water(result, on_main)
    # `repo` is missing if it couldn't be read. Then everything runs.
    slow = [] if everything else sorted(set(result.crates) - repo.fast)
    drawing = everything or bool(slow) or bool(water)
    few = drawing and not everything and not water
    part = lambda number, of, more="": {
        "name": f"part {number} of {of}", "report": str(number), "args": f"--all --part {number}/{of}{more}",
    }
    # Without Bevy, the tests of the affected crates on one machine.
    some = f"--tests-of {','.join(sorted(result.crates))}" if result.crates else ""
    of = FEW_LINUX_PARTS if few else LINUX_PARTS
    linux = [part(n, of, " --few-water" if few else "") for n in range(1, of + 1)] if drawing else []
    # Before merging they only delay. Code that no picture depends on waits for the daily check there.
    other_systems = on_main and drawing
    windows = [part(n, WINDOWS_PARTS) for n in range(1, WINDOWS_PARTS + 1)] if result.windows or other_systems else []
    # The Linux parts run every test, so here the lint without Bevy is enough.
    fast = "--only lint" if drawing else some or "--only rules"
    if everything and on_main:
        fast = ""  # Once a day also without Bevy, as a game without pictures would build them.
    same = everything or result.same_all or bool(result.same)
    only = [] if everything or result.same_all else sorted(s for s in result.same - {CANT_PLAY} if (repo.root / s).is_file())
    if same and not everything and not result.same_all and not only:
        same = False  # Only scenes that are gone.
    yes = lambda value: "true" if value else "false"
    return {
        "fast": fast,
        "soak": yes(everything or result.soak),
        "speakers": yes(not drawing and result.speakers),
        "long": yes(everything or result.long),
        "cooker": yes(everything or result.cooker),
        "linux": json.dumps(linux),
        "windows": json.dumps(windows),
        "mac": yes(other_systems or on_main and result.pictures),  # It compiles the shaders and packs the game.
        "few_water": "--few-water" if few else "",
        "pictures": yes(drawing or result.pictures),
        "same": yes(same),
        "same_scenes": " ".join(only),
    }


def explain(result, chosen, count, on_main=False):
    """For people, in Markdown."""
    lines = ["## What this change can affect", ""]
    if result.everything:
        lines += [f"**Everything runs**, because of {short(result.everything)}. " +
                  ("Nothing is skipped." if on_main else "Only the Mac waits until after merging." if result.windows else
                   f"Only Windows and the Mac wait until after merging. {BY_HAND}")]
        return "\n".join(lines) + "\n"
    drawing = chosen["linux"] != "[]"
    same = chosen["same"] == "true" and not on_main
    water = slow_water(result, on_main)
    no_water = (f"after merging, because of {short(result.water_later)}" if result.water_later else
                "no water, waves, light or shared drawing code changed")
    rows = [
        ("Rules: format, private men, game words, shaders, vendored code, notes for later", True, "always"),
        ("Tests without Bevy", bool(result.crates),
         "part of the full set below" if drawing else ", ".join(sorted(result.crates)) or "no such code changed"),
        ("Tests with Bevy", drawing, "" if drawing else "nothing that draws can be affected"),
        ("Quick water pictures", drawing, "" if drawing else "nothing that draws can be affected"),
        ("Slow water pictures", bool(water), short(water) if water else no_water),
        ("Shaders, pictures and a separate project", chosen["pictures"] == "true", "only when drawing can be affected"),
        ("Every scenario ends as on main", same,
         f"only {len(chosen['same_scenes'].split())} scenes that use what changed" if same and chosen["same_scenes"] else
         "when scenes, models or the simulation change. It never runs on `main`"),
        ("Ten minutes of each physics scene", chosen["soak"] == "true", "when the simulation changes"),
        ("Long physics tests", chosen["long"] == "true", "when the simulation changes"),
        ("Windows", chosen["windows"] != "[]", "after merging, when tests with Bevy run, and once a day"),
        ("Mac", chosen["mac"] == "true", "after merging, when tests with Bevy or pictures run, and once a day"),
        ("Tests of the cooker", chosen["cooker"] == "true", "when models, surfaces or the cooker change"),
    ]
    lines += [f"{count} files changed.", "", "| Check | Runs now | Why |", "|---|---|---|"]
    lines += [f"| {name} | {'yes' if runs else '**skipped**'} | {why} |" for name, runs, why in rows]
    lines += ["", "What is skipped here runs in the check of everything, once a day on `main`. Only \"Every scenario ends as on "
              "main\" doesn't: it compares with `main`." + ("" if on_main else f" {BY_HAND}")]
    return "\n".join(lines) + "\n"


def short(paths):
    more = f" and {len(paths) - 3} more" if len(paths) > 3 else ""
    return ", ".join(f"`{p}`" if " " not in p else p for p in paths[:3]) + more


def changed(before):
    """Old names of moved files count too, so moves are shown as one file gone and one new."""
    command = ["git", "diff", "--name-only", "--no-renames", "-z", before]
    output = subprocess.run(command, cwd=ROOT, check=True, capture_output=True, text=True).stdout
    return [path for path in output.split("\0") if path]


def left_main():
    """Where this branch left it. GitHub's own checkouts don't have `origin/main`."""
    command = ["git", "merge-base", "origin/main", "HEAD"]
    return subprocess.run(command, cwd=ROOT, check=True, capture_output=True, text=True).stdout.strip()


def asked_for_everything(text):
    return any(line.strip(" .*_`\t\r").lower() == "check everything" for line in text.splitlines())


def choose(args):
    why = args.everything
    if not why and asked_for_everything(os.environ.get("PR_TEXT", "")):
        why = "the text of the pull request, which asks for it"
    if why:
        repo, files, result = None, [], Plan()
        result.run_everything(why)
    else:
        repo = Repo()
        if args.before == "":
            raise ValueError("no commit to compare with")  # Not the same as leaving it out.
        files = args.files or changed(args.before or left_main())
        if args.daily:
            result = daily(files, repo)
        else:
            result = plan(files, repo)
    chosen = jobs(result, repo, args.on_main)
    return chosen, explain(result, chosen, len(files), args.on_main)


def daily(files, repo):
    """Everything, unless only text changed since the last time everything was green."""
    if not files or jobs(plan(files, repo), repo) == jobs(Plan(), repo):
        return Plan()
    result = Plan()
    result.run_everything("the check of everything once a day")
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--files", nargs="+", help="pretend that these changed")
    parser.add_argument("--before", help="the commit to compare with. Default: where this branch left origin/main")
    parser.add_argument("--everything", metavar="WHY", help="don't look, run everything")
    parser.add_argument("--on-main", action="store_true", help="after merging: Windows and the Mac too")
    parser.add_argument("--daily", action="store_true", help="everything, unless only text changed")
    args = parser.parse_args()
    try:
        chosen, text = choose(args)
    except Exception as error:  # Whatever it is, the checks must still run.
        print(f"{type(error).__name__}: {error}", file=sys.stderr)
        result = Plan()
        result.run_everything(f"an error here ({type(error).__name__}), see the log of this job")
        chosen = jobs(result, None, args.on_main)
        text = explain(result, chosen, 0, args.on_main)
    print(text)
    print("\n".join(f"{key}={value}" for key, value in chosen.items()))
    for variable, content in [("GITHUB_STEP_SUMMARY", text),
                              ("GITHUB_OUTPUT", "".join(f"{key}={value}\n" for key, value in chosen.items()))]:
        if file := os.environ.get(variable):
            with open(file, "a", encoding="utf-8") as out:
                out.write(content)


if __name__ == "__main__":
    sys.exit(main())
