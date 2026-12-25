"""Where inputs live. Nothing private is ever read from or written to this repo."""
import os
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
HOME = Path.home()


def _dir(var: str, default: Path) -> Path:
    return Path(os.environ.get(var, default))


CACHE = _dir("CHARACTER_CACHE", HOME / ".cache" / "game-engine-characters")
ICT = _dir("ICT_FACEKIT", CACHE / "ict-facekit")
MPFB = _dir("MPFB_DATA", CACHE / "mpfb2/src/mpfb/data")
MODELS = CACHE / "models"


def ensure_outside_repo(path: Path) -> Path:
    """Private results must never land in this public checkout."""
    path = Path(path).resolve()
    if path.is_relative_to(REPO):
        raise SystemExit(f"{path} is inside the public repo; private men are built outside it")
    return path
