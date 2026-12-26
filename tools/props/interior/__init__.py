"""Circa-1800 cottage/workshop interior & architectural prop generators."""

from .architecture import build_door_plank, build_hearth_surround, build_window_shutter
from .furniture import (
    build_plank_table,
    build_shelving_rack,
    build_stool,
    build_timber_bench,
    build_workbench,
)

INTERIOR_ORDER = [
    "workbench",
    "plank_table",
    "timber_bench",
    "stool",
    "shelving_rack",
    "door_plank",
    "window_shutter",
    "hearth_surround",
]

INTERIOR_PROPS = {
    "workbench": build_workbench,
    "plank_table": build_plank_table,
    "timber_bench": build_timber_bench,
    "stool": build_stool,
    "shelving_rack": build_shelving_rack,
    "door_plank": build_door_plank,
    "window_shutter": build_window_shutter,
    "hearth_surround": build_hearth_surround,
}
