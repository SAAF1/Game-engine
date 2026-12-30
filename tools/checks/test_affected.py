"""python3 -m unittest discover tools/checks"""
import json
import re
import unittest

import affected
from affected import NOT_WATER, NOTES, ROOT, WATER_AFTER_ALL, WATER_CRATES, Repo, explain, jobs, names, plan, words

REPO = Repo()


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
        got = chosen("crates/eng-audio/src/player.rs")
        self.assertEqual(got["fast"], "--tests-of eng-audio,land")
        self.assertEqual((got["linux"], got["speakers"], got["same"], got["soak"]), ("[]", "true", "false", "false"))

    def test_a_new_model_is_loaded_and_its_scenes_played(self):
        new = chosen("assets/cooked/chair/chair.glb", "assets/cooked/chair/chair.model.ron")
        self.assertEqual((new["fast"], new["cooker"], new["linux"]), ("--tests-of eng-assets,xtask", "true", "[]"))
        self.assertEqual(new["same"], "false", "no scene has it yet")
        man = chosen("assets/cooked/public_man/public_man.glb")
        self.assertIn("scenarios/m1.scenario.ron", man["same_scenes"].split())
        self.assertNotIn(affected.CANT_PLAY, man["same_scenes"].split())
        self.assertEqual(level("assets/cooked/public_man/public_man.glb"), "few water")

    def test_physics_needs_few_water(self):
        for crate in ["eng-physics", "eng-sim", "eng-assets"]:
            got = chosen(f"crates/{crate}/src/lib.rs")
            self.assertEqual(level(f"crates/{crate}/src/lib.rs"), "few water")
            self.assertEqual((got["soak"], got["long"], got["same"], got["same_scenes"]), ("true", "true", "true", ""))
            self.assertIn("--few-water", got["linux"])
            self.assertEqual(got["few_water"], "--few-water")

    def test_water_and_what_lights_or_moves_it_needs_all_water(self):
        files = [f"crates/{crate}/src/lib.rs" for crate in WATER_CRATES] + WATER_AFTER_ALL + [
            "crates/eng-bevy/src/water/water.wesl", "crates/eng-bevy/src/cinema/mod.rs", "crates/eng-bevy/src/new.rs",
            "crates/eng-bevy/Cargo.toml", "scenarios/calm.sea.ron", "scenarios/fake.scenario.ron",
            "scenarios/fake-hull.model.ron", "assets/cooked/test_surface/plank.glb"]
        for file in files:
            self.assertEqual(level(file), "all water", file)
            self.assertNotIn("few-water", json.dumps(chosen(file)), file)

    def test_the_rest_of_the_graphics_needs_few(self):
        for file in ["crates/eng-bevy/src/character/person.rs", "sandboxes/portrait/src/main.rs", "assets/looks/fog.look.ron"]:
            self.assertEqual(level(file), "few water", file)

    def test_the_most_careful_file_decides(self):
        self.assertEqual(level("docs/a.md", "crates/eng-audio/src/lib.rs"), "without Bevy")
        self.assertEqual(level("docs/a.md", "crates/eng-audio/src/lib.rs", "crates/eng-ocean/src/lib.rs"), "all water")

    def test_central_or_unknown_files_run_everything(self):
        for file in ["Cargo.lock", "Cargo.toml", "vendor/README.md", ".github/workflows/ci.yml", "xtask/src/check/parts.rs",
                     "tools/checks/affected.py", "brand_new/thing.rs", "tools/new.sh", "scenarios/odd.bin"]:
            got = chosen("docs/a.md", file)
            self.assertEqual({got[k] for k in ["soak", "long", "cooker", "pictures", "same"]}, {"true"}, file)
            self.assertEqual((len(json.loads(got["linux"])), got["few_water"], got["same_scenes"]), (5, "", ""), file)
        self.assertTrue(plan([], REPO).everything)

    def test_windows_waits_unless_it_builds_differently_there(self):
        for file in ["docs/a.md", "Cargo.lock", "crates/eng-physics/src/lib.rs", "crates/eng-ocean/src/lib.rs", "brand_new/a.rs"]:
            self.assertEqual(chosen(file)["windows"], "[]", file)
        for file in affected.WINDOWS:
            got = chosen("docs/a.md", file + "a" if file.endswith("/") else file)
            self.assertEqual(len(json.loads(got["windows"])), 2, file)
        self.assertTrue(plan([], REPO).windows)
        by_hand = affected.Plan()
        by_hand.run_everything("asked for")
        self.assertEqual(len(json.loads(jobs(by_hand, REPO)["windows"])), 2)

    def test_own_tests_of_a_crate_concern_nobody_else(self):
        self.assertEqual(chosen("crates/eng-sim/tests/coming.rs")["fast"], "--tests-of eng-sim")

    def test_asking_for_everything(self):
        self.assertTrue(affected.asked_for_everything("Some text\n\nCheck everything.\n"))
        self.assertFalse(affected.asked_for_everything("We don't check everything here"))


class UpToDate(unittest.TestCase):
    """These fail when the repository changes in a way the rules don't know yet."""

    def test_every_folder_and_file_in_the_rules_exists(self):
        for path in affected.EVERYTHING + affected.WINDOWS + NOTES + NOT_WATER + WATER_AFTER_ALL + [affected.WATER_CODE, affected.CANT_PLAY]:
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
        import subprocess
        files = subprocess.run(["git", "ls-files"], cwd=ROOT, capture_output=True, text=True, check=True).stdout.split("\n")
        unknown = [why for file in files if file for why in plan([file], REPO).everything if "no rule" in why]
        self.assertEqual(unknown, [])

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
