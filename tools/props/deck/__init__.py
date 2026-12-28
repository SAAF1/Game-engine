"""Batch 1 (Deck) procedural maritime prop generators using headless Blender (bpy 5.3.1)."""

from .rigging import build_deadeye_pair, build_double_block, build_single_block
from .fittings import build_belaying_pin, build_cleat, build_rope_coil
from .deckware import build_barrel, build_bucket, build_grating, build_lantern

DECK_PROPS = {
    "single_block": build_single_block,
    "double_block": build_double_block,
    "deadeye_pair": build_deadeye_pair,
    "cleat": build_cleat,
    "belaying_pin": build_belaying_pin,
    "rope_coil": build_rope_coil,
    "bucket": build_bucket,
    "lantern": build_lantern,
    "barrel": build_barrel,
    "grating": build_grating,
}

DECK_ORDER = list(DECK_PROPS.keys())
