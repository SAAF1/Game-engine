"""Batch 5 (Harbor / Village keeps) procedural prop generators."""

from .harbor import build_lobster_creel, build_pier_piling_bent, build_village_signpost

HARBOR_ORDER = [
    "lobster_creel",
    "pier_piling_bent",
    "village_signpost",
]

HARBOR_PROPS = {
    "lobster_creel": build_lobster_creel,
    "pier_piling_bent": build_pier_piling_bent,
    "village_signpost": build_village_signpost,
}
