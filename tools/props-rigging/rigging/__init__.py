"""Ship Rigging, Spars & Deck Seamanship props (8 circa-1800 props)."""

from .blocks import build_deadeye_lanyard, build_double_block
from .deckgear import build_boarding_pike_rack, build_fire_bucket, build_flemish_hawser
from .rails import build_belaying_pin_rack, build_cleat_staghorn, build_spare_spar_rack

RIGGING_ORDER = [
    "deadeye_lanyard",
    "double_block",
    "belaying_pin_rack",
    "cleat_staghorn",
    "spare_spar_rack",
    "fire_bucket",
    "boarding_pike_rack",
    "flemish_hawser",
]

RIGGING_PROPS = {
    "deadeye_lanyard": build_deadeye_lanyard,
    "double_block": build_double_block,
    "belaying_pin_rack": build_belaying_pin_rack,
    "cleat_staghorn": build_cleat_staghorn,
    "spare_spar_rack": build_spare_spar_rack,
    "fire_bucket": build_fire_bucket,
    "boarding_pike_rack": build_boarding_pike_rack,
    "flemish_hawser": build_flemish_hawser,
}
