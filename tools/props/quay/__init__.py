"""Batch 2 Quay prop generators (9 props in TASK-props.md order)."""

from __future__ import annotations

from .cargo import build_chest, build_handcart, build_sack
from .gear import build_ladder, build_net_with_floats, build_oars
from .mooring import build_anchor, build_iron_ring, build_mooring_post

QUAY_ORDER: list[str] = [
    "mooring_post",
    "iron_ring",
    "chest",
    "sack",
    "net_with_floats",
    "oars",
    "handcart",
    "ladder",
    "anchor",
]

QUAY_PROPS = {
    "mooring_post": build_mooring_post,
    "iron_ring": build_iron_ring,
    "chest": build_chest,
    "sack": build_sack,
    "net_with_floats": build_net_with_floats,
    "oars": build_oars,
    "handcart": build_handcart,
    "ladder": build_ladder,
    "anchor": build_anchor,
}
