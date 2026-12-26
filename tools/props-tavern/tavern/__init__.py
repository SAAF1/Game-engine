"""Circa-1800 harbor inn, galley & smithy prop generators."""

from .inn_galley import (
    build_chart_case,
    build_galley_cauldron,
    build_hanging_inn_sign,
    build_iron_chandelier,
    build_jug_crate,
    build_wine_cask_stand,
)
from .smithy import build_grindstone_trough, build_smithy_anvil

TAVERN_ORDER = [
    "hanging_inn_sign",
    "galley_cauldron",
    "wine_cask_stand",
    "chart_case",
    "iron_chandelier",
    "jug_crate",
    "smithy_anvil",
    "grindstone_trough",
]

TAVERN_PROPS = {
    "hanging_inn_sign": build_hanging_inn_sign,
    "galley_cauldron": build_galley_cauldron,
    "wine_cask_stand": build_wine_cask_stand,
    "chart_case": build_chart_case,
    "iron_chandelier": build_iron_chandelier,
    "jug_crate": build_jug_crate,
    "smithy_anvil": build_smithy_anvil,
    "grindstone_trough": build_grindstone_trough,
}
