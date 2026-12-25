"""Where inputs live. Nothing private is ever read from or written to this repo."""
import os
import re
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
HOME = Path.home()


def _dir(var: str, default: Path) -> Path:
    return Path(os.environ.get(var, default))


CACHE = _dir("CHARACTER_CACHE", HOME / ".cache" / "game-engine-characters")
ICT = _dir("ICT_FACEKIT", CACHE / "ict-facekit")
MPFB = _dir("MPFB_DATA", CACHE / "mpfb2/src/mpfb/data")
MODELS = CACHE / "models"


def in_work_tree(path: Path) -> Path | None:
    """The git work tree a path lies in, or would lie in once made. Links are followed."""
    path = Path(path).resolve()
    for p in (path, *path.parents):
        if (p / ".git").exists():
            return p
    return None


def guard(private: bool, *paths) -> None:
    """The one rule for private men: no recipe, photo, result or picture of theirs in any git work tree,
    because a commit there could publish it. Everything that reads or writes a man asks here first."""
    if not private:
        return
    for path in paths:
        tree = in_work_tree(path)
        if tree:
            raise SystemExit(f"refused: this man is private and {Path(path).resolve()} is inside the git checkout {tree}")


def checked_name(name) -> str:
    """Names become file names."""
    if not isinstance(name, str) or not re.fullmatch(r"[a-z0-9_]+", name):
        raise SystemExit(f"refused: the name {name!r} may only have a-z, 0-9 and _")
    return name


def is_private(recipe: dict) -> bool:
    """Private unless it says exactly `private = false`."""
    return recipe.get("private", True) is not False
