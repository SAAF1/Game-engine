"""Batch 3 Ship Hero Fittings prop generators."""

from .boat import build_boat_on_chocks
from .fittings import build_binnacle, build_ships_bell, build_wheel
from .machinery import build_boat_hook, build_capstan, build_pump

SHIP_ORDER = [
    "ships_bell",
    "wheel",
    "binnacle",
    "capstan",
    "pump",
    "boat_on_chocks",
    "boat_hook",
]

SHIP_PROPS = {
    "ships_bell": build_ships_bell,
    "wheel": build_wheel,
    "binnacle": build_binnacle,
    "capstan": build_capstan,
    "pump": build_pump,
    "boat_on_chocks": build_boat_on_chocks,
    "boat_hook": build_boat_hook,
}
