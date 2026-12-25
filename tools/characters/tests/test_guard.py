"""The privacy guard. Needs nothing but Python: python3 -m unittest discover tools/characters/tests"""
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from man.paths import REPO, checked_name, guard, is_private  # noqa: E402


class Guard(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.root = Path(self.dir.name)

    def refused(self, *paths):
        with self.assertRaises(SystemExit):
            guard(True, *paths)

    def test_this_checkout(self):
        self.refused(REPO / "out/characters/someone")
        self.refused(REPO / "tools/characters/recipes/someone.toml")

    def test_any_other_checkout(self):
        subprocess.run(["git", "init", "-q", self.root / "clone"], check=True)
        self.refused(self.root / "clone/photos/front.jpg")

    def test_a_linked_worktree_has_a_file_for_git(self):
        (self.root / "tree").mkdir()
        (self.root / "tree/.git").write_text("gitdir: /elsewhere\n")
        self.refused(self.root / "tree/built")

    def test_through_a_link_and_dots(self):
        (self.root / "link").symlink_to(REPO)
        self.refused(self.root / "link/out")
        self.refused(REPO.parent / "nowhere" / ".." / REPO.name / "out")

    def test_one_bad_path_among_good_ones(self):
        self.refused(self.root / "recipe.toml", self.root / "photo.jpg", REPO / "out")

    def test_outside_is_fine(self):
        guard(True, self.root / "built/someone")

    def test_public_men_may_live_here(self):
        guard(False, REPO / "out/characters/public_man")

    def test_private_unless_it_says_no(self):
        self.assertTrue(is_private({}))
        self.assertTrue(is_private({"private": "false"}))
        self.assertTrue(is_private({"private": 0}))
        self.assertFalse(is_private({"private": False}))

    def test_names(self):
        self.assertEqual(checked_name("public_man2"), "public_man2")
        for bad in ("../../esc", "a/b", "", "A", "a b", "a\n", ".", None, 3):
            with self.assertRaises(SystemExit):
                checked_name(bad)


if __name__ == "__main__":
    unittest.main()
