"""python3 -m unittest discover tools/checks"""
import json
import os
import re
import subprocess
import sys
import tempfile
import unittest

import affected
from affected import NOT_WATER, NOTES, ROOT, WATER_AFTER_ALL, Repo, explain, jobs, names, plan, words

REPO = Repo()


# Written out, not taken from the lists in `affected.py`: a wrong change of a list has to fail here.
ALL_WATER = """
crates/eng-core/src/lib.rs crates/eng-env/src/lib.rs crates/eng-light/src/lib.rs crates/eng-ocean/src/lib.rs
crates/eng-assets/src/lib.rs crates/eng-sim/src/fake.rs
crates/eng-bevy/Cargo.toml crates/eng-bevy/src/water/water.wesl crates/eng-bevy/src/cinema/mod.rs
crates/eng-bevy/src/surface/new.wesl crates/eng-bevy/src/indoors/new.rs crates/eng-bevy/src/look.rs
crates/eng-bevy/src/shaders.rs crates/eng-bevy/src/new.wesl crates/eng-bevy/src/character/common.wesl
scenarios/calm.sea.ron scenarios/fake.scenario.ron scenarios/fake-hull.model.ron assets/cooked/test_surface/plank.glb
""".split()
FEW_WATER = """
crates/eng-assets/src/check.rs crates/eng-physics/src/lib.rs crates/eng-sim/src/sim.rs crates/eng-input/src/lib.rs
crates/eng-bevy/src/character/person.rs crates/eng-bevy/src/skins.rs crates/eng-bevy/src/bench.rs
crates/eng-bevy/src/bench/bigger.rs crates/eng-bevy/src/bench_physics.rs crates/eng-bevy/src/bin/eng-shot.rs
crates/eng-bevy/tests/loading.rs sandboxes/portrait/src/main.rs assets/looks/fog.look.ron
assets/cooked/public_man/public_man.glb tools/external-project/src/main.rs tools/mac-speed-test/new.glb
""".split()
# Quick water pictures before merging, all of them after.
WATER_LATER = """
crates/eng-bevy/src/scene.rs crates/eng-bevy/src/lamps.rs crates/eng-bevy/src/capture.rs crates/eng-bevy/src/lib.rs
crates/eng-bevy/src/models.rs crates/eng-bevy/src/new.rs crates/eng-bevy/src/character/mod.rs
""".split()
TEXT = """
docs/a.py collab/a.json assets/references/a.png assets/raw/a.png tools/characters/man/paths.py tools/surface-noise/a.py
tools/battle.py tools/gun_show.py crates/eng-ocean/README.md .github/speed-test.md
.github/live-scene.txt .github/mac-shot.txt .github/mac-test.txt .github/speed.txt
.github/workflows/live-scene.yml .github/workflows/mac-shot.yml .github/workflows/mac-test.yml
.github/workflows/speed-test.yml .github/workflows/speed.yml
""".split()
ALL = """
Cargo.lock Cargo.toml rustfmt.toml .gitignore tools/setup-vm.sh
.github/workflows/new.yml .github/new.txt brand_new/thing.rs tools/new.sh scenarios/odd.bin
""".split()
ALL_AND_WINDOWS = """
vendor/README.md vendor/oxijolt-sys/build.rs rust-toolchain.toml .cargo/config.toml .gitattributes
.github/workflows/ci.yml tools/checks/affected.py xtask/Cargo.toml xtask/src/main.rs xtask/src/check.rs
xtask/src/check/parts.rs
""".split()


def chosen(*files):
    return jobs(plan(list(files), REPO), REPO)


def level(*files):
    got = chosen(*files)
    parts = len(json.loads(got["linux"]))
    return {0: "without Bevy" if "--tests-of" in got["fast"] else "text", 2: "few water", 5: "all water"}[parts]


class Levels(unittest.TestCase):
    def test_text_needs_only_the_rules(self):
        got = chosen("docs/LATER.md", "crates/eng-ocean/README.md", "collab/tasks/README.md", "tools/characters/man/paths.py")
        self.assertEqual(got.pop("fast"), "--only rules")
        self.assertEqual(set(got.values()), {"false", "[]", ""})

    def test_sound_needs_its_own_tests_and_those_of_its_users(self):
        # Videos have sound, so a change to it also runs the parts with Bevy, and those build the code for speakers too.
        self.assertEqual(set(plan(["crates/eng-audio/src/player.rs"], REPO).crates), {"eng-audio", "eng-bevy", "land", "portrait"})
        got = chosen("crates/eng-audio/src/player.rs")
        self.assertEqual((got["fast"], level("crates/eng-audio/src/player.rs")), ("--only lint", "few water"))
        self.assertEqual((got["same"], got["soak"]), ("false", "false"))
        got = chosen("crates/eng-audio/tests/heard.rs")
        self.assertEqual(got["fast"], "--tests-of eng-audio")
        self.assertEqual((got["linux"], got["speakers"], got["same"], got["soak"]), ("[]", "true", "false", "false"))

    def test_a_new_model_is_loaded_and_its_scenes_played(self):
        new = chosen("assets/cooked/chair/chair.glb", "assets/cooked/chair/chair.model.ron")
        self.assertEqual((new["fast"], new["cooker"], new["linux"]), ("--tests-of eng-assets,xtask", "true", "[]"))
        self.assertEqual(new["same"], "false", "no scene has it yet")
        man = chosen("assets/cooked/public_man/public_man.glb")
        self.assertIn("scenarios/m1.scenario.ron", man["same_scenes"].split())
        self.assertNotIn(affected.CANT_PLAY, man["same_scenes"].split())
        self.assertEqual(level("assets/cooked/public_man/public_man.glb"), "few water")

    def test_levels(self):
        for expected, files in {"all water": ALL_WATER, "few water": FEW_WATER + WATER_LATER, "text": TEXT}.items():
            for file in files:
                got = chosen(file)
                self.assertEqual(level(file), expected, file)
                self.assertEqual(got["windows"], "[]", file)
                self.assertEqual("few-water" in json.dumps(got), expected == "few water", file)
                self.assertFalse(plan([file], REPO).everything, file)

    def test_slow_water_waits_for_the_merge_unless_the_change_draws_water(self):
        for files, before, after in [(WATER_LATER, 2, 5), (FEW_WATER, 2, 2), (ALL_WATER, 5, 5)]:
            for file in files:
                result = plan([file], REPO)
                for on_main, parts in [(False, before), (True, after)]:
                    got = jobs(result, REPO, on_main)
                    self.assertEqual((len(json.loads(got["linux"])), got["few_water"] == ""), (parts, parts == 5), (file, on_main))
        text = explain(plan(["crates/eng-bevy/src/models.rs"], REPO), chosen("crates/eng-bevy/src/models.rs"), 1)
        self.assertIn("| Slow water pictures | **skipped** | after merging, because of", text)
        self.assertEqual(level("crates/eng-bevy/src/models.rs", "crates/eng-bevy/src/water/water.wesl"), "all water")

    def test_the_simulation_plays_every_scene_and_runs_long(self):
        for crate in ["eng-core", "eng-ocean", "eng-physics", "eng-sim", "eng-assets"]:
            got = chosen(f"crates/{crate}/src/lib.rs")
            self.assertEqual((got["soak"], got["long"], got["same"], got["same_scenes"]), ("true", "true", "true", ""), crate)
            self.assertEqual(got["pictures"], "true")

    def test_scenes_of_the_ships_run_long(self):
        for file in ["sandboxes/naval/scenarios/new.scenario.ron", "scenarios/broadside.scenario.ron"]:
            got = chosen(file)
            self.assertEqual((got["soak"], got["long"]), ("true", "true"), file)
        got = chosen("sandboxes/naval/tests/gates.rs")
        self.assertEqual(got["long"], "true")

    def test_the_makers_of_models_are_tested(self):
        for file in ["tools/cooker/src/new.mjs", "assets/surfaces/oak/new.png"]:
            got = chosen(file)
            self.assertEqual((got["cooker"], got["same"], got["same_scenes"]), ("true", "true", ""), file)

    def test_the_player_of_scenes_and_the_pictures(self):
        got = chosen("xtask/src/sim/new.rs")
        self.assertEqual((got["fast"], got["soak"], got["same"]), ("--tests-of xtask", "true", "true"))
        self.assertEqual(chosen("xtask/src/visual/shot.rs")["pictures"], "true")
        self.assertIn(level("assets/skies/new.sky.ron"), ["few water", "all water"])
        self.assertEqual(chosen("assets/CREDITS.md")["fast"], "--tests-of xtask")
        # And the cooker weighs pieces with them.
        self.assertEqual(chosen("assets/materials/new.material.ron"), {**chosen("crates/eng-sim/src/blows.rs"), "cooker": "true"})
        self.assertEqual(level("assets/lines/new.line.ron"), level("crates/eng-cloth/src/line.rs"))
        tested = affected.plan(["assets/lines/new.line.ron"], REPO).crates
        self.assertLessEqual({"eng-cloth", "xtask"}, tested.keys())

    def test_the_most_careful_file_decides(self):
        self.assertEqual(level("docs/a.md", "crates/eng-audio/tests/heard.rs"), "without Bevy")
        self.assertEqual(level("docs/a.md", "crates/eng-audio/src/lib.rs"), "few water")
        self.assertEqual(level("docs/a.md", "crates/eng-audio/src/lib.rs", "crates/eng-ocean/src/lib.rs"), "all water")

    def runs_everything(self, got, windows, why):
        self.assertEqual({got[k] for k in ["soak", "long", "cooker", "pictures", "same"]}, {"true"}, why)
        self.assertEqual((len(json.loads(got["linux"])), got["few_water"], got["same_scenes"]), (5, "", ""), why)
        self.assertEqual(len(json.loads(got["windows"])), 2 if windows else 0, why)

    def test_central_or_unknown_files_run_everything(self):
        for windows, files in {False: ALL, True: ALL_AND_WINDOWS}.items():
            for file in files:
                self.runs_everything(chosen("docs/a.md", file), windows, file)
        self.runs_everything(chosen(), True, "no file")

    def test_a_name_that_could_add_an_answer_runs_everything(self):
        for name in ["docs/a\nlinux=[]", "docs/a\r.md", "scenarios/a b.scenario.ron", "scenarios/$(x).scenario.ron", "docs/`a`.md"]:
            got = plan([name], REPO)
            self.runs_everything(jobs(got, REPO), True, name)
            self.assertNotIn(name, explain(got, jobs(got, REPO), 1))

    def answers(self, *arguments, text="", script=ROOT / "tools/checks/affected.py"):
        """What GitHub gets."""
        with tempfile.TemporaryDirectory() as folder:
            file = os.path.join(folder, "answers")
            subprocess.run([sys.executable, script, *arguments], check=True, capture_output=True,
                           env={"PATH": os.environ["PATH"], "GITHUB_OUTPUT": file, "PR_TEXT": text})
            with open(file, encoding="utf-8") as lines:
                return dict(line.rstrip("\n").split("=", 1) for line in lines)

    def test_any_error_runs_everything(self):
        self.runs_everything(self.answers("--before", "no-such-commit"), True, "a comparison that fails")
        self.runs_everything(self.answers("--everything", "a merge"), True, "a merge")
        self.runs_everything(self.answers("--files", "docs/a.md", text="Check everything"), True, "asked for")
        self.runs_everything(self.answers("--on-main", "--daily", "--before", ""), True, "nothing to compare with")
        self.assertEqual(self.answers("--files", "docs/a.md")["linux"], "[]")
        with tempfile.TemporaryDirectory() as folder:
            # A repository that can't be read: no `Cargo.toml` at all.
            script = os.path.join(folder, "tools/checks/affected.py")
            os.makedirs(os.path.dirname(script))
            with open(script, "w", encoding="utf-8") as copy:
                copy.write((ROOT / "tools/checks/affected.py").read_text())
            self.runs_everything(self.answers("--files", "docs/a.md", script=script), True, "nothing to read")

    def test_own_tests_of_a_crate_concern_nobody_else(self):
        self.assertEqual(chosen("crates/eng-sim/tests/coming.rs")["fast"], "--tests-of eng-sim")

    def test_after_merging_the_other_systems_check_what_builds_with_bevy(self):
        after = lambda *files: jobs(plan(list(files), REPO), REPO, on_main=True)
        engine = after("crates/eng-physics/src/lib.rs")
        self.assertEqual((engine["mac"], len(json.loads(engine["windows"])), len(json.loads(engine["linux"]))), ("true", 2, 2))
        self.assertNotIn("few-water", engine["windows"])  # The proof for Windows counts every test there.
        for file in ["crates/eng-sim/tests/joints.rs", "docs/a.md"]:
            self.assertEqual((after(file)["mac"], after(file)["windows"]), ("false", "[]"), file)
            self.assertEqual(after(file)["fast"], chosen(file)["fast"])
        self.assertEqual((after("Cargo.lock")["mac"], after("Cargo.lock")["fast"]), ("true", ""))
        self.assertEqual(len(json.loads(after("Cargo.lock")["windows"])), 2)
        # The Mac also packs the game and compiles the shaders.
        self.assertEqual(after("xtask/src/visual/package.rs")["mac"], "true")
        self.assertEqual({chosen(f)["mac"] for f in ["Cargo.lock", "vendor/README.md", "docs/a.md"]}, {"false"})

    def test_once_a_day_everything_unless_only_text_changed(self):
        for files in [["crates/eng-sim/tests/joints.rs"], ["tools/cooker/new.mjs", "docs/a.md"], ["odd name\nx=1"]]:
            self.assertTrue(affected.daily(files, REPO).everything, files)
        for files in [[], ["docs/a.md"], ["docs/a.md", "tools/battle.py"]]:
            self.assertEqual(jobs(affected.daily(files, REPO), REPO, on_main=True)["fast"], "--only rules", files)

    def test_asking_for_everything(self):
        self.assertTrue(affected.asked_for_everything("Some text\n\nCheck everything.\n"))
        self.assertFalse(affected.asked_for_everything("We don't check everything here"))


class UpToDate(unittest.TestCase):
    """These fail when the repository changes in a way the rules don't know yet."""

    def test_every_folder_and_file_in_the_rules_exists(self):
        for path in [
                *affected.EVERYTHING, *affected.WINDOWS, *NOTES, *NOT_WATER, *WATER_AFTER_ALL, *affected.WATER_FILES, *affected.DRAWS_WATER,
                affected.WATER_CODE, affected.CANT_PLAY]:
            self.assertTrue((ROOT / path).exists(), path)

    def test_every_file_that_water_reads_is_known_as_water(self):
        found = set(re.findall(r'(?:scenarios|assets|sandboxes)/[\w./-]+\.\w+', REPO.water_code))
        self.assertGreater(len(found), 5)
        for path in found:
            self.assertTrue((ROOT / path).is_file(), path)
            self.assertEqual(level(path), "all water", path)
        # A name that is put together can't be found by looking for it.
        self.assertEqual(re.findall(r'[^"\n]*\}\.(?:scenario|sea|model)\.ron|"(?:scenarios|assets)"|read_dir', REPO.water_code), [])

    def test_nothing_else_of_the_graphics_reaches_into_water_from_a_separate_part(self):
        folder = ROOT / "crates/eng-bevy/src"
        shared = [f for part in ["water", "cinema", "surface", "indoors"] for f in (folder / part).rglob("*.wesl")]
        used = {name for f in shared for name in re.findall(r"import .*character::(\w+)", f.read_text())}
        self.assertEqual(used, {"common"}, "add it to WATER_AFTER_ALL")

    def test_every_file_in_the_repository_has_a_rule(self):
        files = subprocess.run(["git", "ls-files"], cwd=ROOT, capture_output=True, text=True, check=True).stdout.split("\n")
        unknown = [why for file in files if file for why in plan([file], REPO).everything if "no rule" in why]
        self.assertEqual(unknown, [])

    def test_notes_that_code_reads_count_as_code(self):
        # `vendor/` reads those of its own project, and only there.
        files = subprocess.run(["git", "ls-files", *(f"{folder}*.rs" for folder in REPO.folders), ":!vendor"], cwd=ROOT, capture_output=True, text=True, check=True)
        found = []
        for file in files.stdout.split():
            for name in re.findall(r'include_(?:str|bytes)!\(\s*"([^"]+)"', (ROOT / file).read_text()):
                read = os.path.relpath(((ROOT / file).parent / name).resolve(), ROOT)
                if read.endswith(".md") or affected.inside(read, NOTES):
                    found.append(read)
        self.assertIn("assets/CREDITS.md", found)
        for file in found:
            self.assertNotEqual(level(file), "text", file)

    def test_the_workflow_uses_every_answer(self):
        text = (ROOT / ".github/workflows/ci.yml").read_text()
        for key in chosen("docs/a.md"):
            self.assertIn(f"plan.outputs.{key}", text)


def names_in(text, path, **more):
    return names(words(text), path, **more)


class Names(unittest.TestCase):
    def test_names(self):
        self.assertTrue(names_in('sea: "m1.sea.ron"', "scenarios/m1.sea.ron"))
        self.assertFalse(names_in('sea: "m1.sea.ron"', "scenarios/m1.scenario.ron"))
        self.assertTrue(names_in('scene("m1")', "scenarios/m1.scenario.ron"))
        self.assertFalse(names_in('scene("m1")', "scenarios/m1.scenario.ron", whole=True))
        self.assertTrue(names_in('model: "../assets/cooked/test_ship/test_ship"', "assets/cooked/test_ship/test_ship.glb"))
        self.assertFalse(names_in('model: "../assets/cooked/test_ship/test_ship"', "assets/cooked/ship/ship.glb"))

    def test_the_list_says_what_is_skipped(self):
        result = plan(["crates/eng-audio/src/lib.rs"], REPO)
        text = explain(result, jobs(result, REPO), 1)
        self.assertIn("| Slow water pictures | **skipped** |", text)
        self.assertIn("Check everything", text)


if __name__ == "__main__":
    unittest.main()
