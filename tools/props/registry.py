"""Pluggable batch registry for unified `tools/props/`.

Built-in batches:
  - deck     (10 props: Batch 1 deck & rigging fittings)
  - quay     (9 props:  Batch 2 quay & harbor cargo/mooring)
  - ship     (7 props:  Batch 3 ship hero fittings & machinery)
  - interior (8 props:  Batch 4 cottage/workshop interior & architecture)
  - harbor   (3 props:  Batch 5 harbor/village keeps — lobster_creel, pier_piling_bent, village_signpost)

Pluggable optional batches (auto-discovered when present as `tools/props/<batch>/__init__.py`):
  - gun_crew (Q2A gun-crew tools)
  - land     (Q2A textured land props)

Any batch package only needs to export `ORDER` & `PROPS` (or `<UPPER_NAME>_ORDER` & `<UPPER_NAME>_PROPS`).
"""

from __future__ import annotations

import ast
import importlib
from pathlib import Path
from typing import Callable

HERE = Path(__file__).resolve().parent

BUILTIN_BATCH_ORDER: tuple[str, ...] = ("deck", "quay", "ship", "interior", "harbor", "gun_crew", "land")
PLUGGABLE_BATCH_NAMES: tuple[str, ...] = ()

# Props whose historical origin is NOT on the floor (TASK-props.md: "origin where it stands or hangs"):
# - single_block, double_block: hang from top iron hook (max_y == 0)
# - belaying_pin: seated in pinrail at waist collar (min_y < 0 < max_y)
HANGING_ORIGIN_PROPS: frozenset[str] = frozenset({"single_block", "double_block"})
COLLAR_ORIGIN_PROPS: frozenset[str] = frozenset({"belaying_pin"})

# Static fallback order for bpy-free verification / CI (kept in sync with batch __init__.py).
BUILTIN_PROP_ORDERS: dict[str, tuple[str, ...]] = {
    "deck": (
        "single_block", "double_block", "deadeye_pair", "cleat", "belaying_pin",
        "rope_coil", "bucket", "lantern", "barrel", "grating",
    ),
    "quay": (
        "mooring_post", "iron_ring", "chest", "sack", "net_with_floats",
        "oars", "handcart", "ladder", "anchor",
    ),
    "ship": (
        "ships_bell", "wheel", "binnacle", "capstan", "pump", "boat_on_chocks", "boat_hook",
    ),
    "interior": (
        "workbench", "plank_table", "timber_bench", "stool",
        "shelving_rack", "door_plank", "window_shutter", "hearth_surround",
    ),
    "harbor": (
        "lobster_creel", "pier_piling_bent", "village_signpost",
    ),
    "gun_crew": (
        "rammer", "sponge", "worm", "powder_box", "wad_basket",
        "shot_rack", "match_tub", "handspike", "gun_tackles",
    ),
    "land": (
        "fence", "gate", "cart", "well", "trough", "beach_boat",
    ),
}


def _extract_order_from_ast(init_path: Path, batch_name: str) -> list[str] | None:
    """Extract literal ORDER / <BATCH>_ORDER list or <BATCH>_PROPS keys without importing bpy."""
    tree = ast.parse(init_path.read_text(encoding="utf-8"))
    upper = batch_name.upper()
    target_lists = (f"{upper}_ORDER", "ORDER")
    target_dicts = (f"{upper}_PROPS", "PROPS")
    for node in tree.body:
        if isinstance(node, (ast.Assign, ast.AnnAssign)):
            names = (
                [t.id for t in node.targets if isinstance(t, ast.Name)]
                if isinstance(node, ast.Assign)
                else ([node.target.id] if isinstance(node.target, ast.Name) else [])
            )
            val = node.value
            if val is None:
                continue
            if any(n in target_lists for n in names) and isinstance(val, (ast.List, ast.Tuple)):
                if all(isinstance(el, ast.Constant) and isinstance(el.value, str) for el in val.elts):
                    return [str(el.value) for el in val.elts]
    for node in tree.body:
        if isinstance(node, (ast.Assign, ast.AnnAssign)):
            names = (
                [t.id for t in node.targets if isinstance(t, ast.Name)]
                if isinstance(node, ast.Assign)
                else ([node.target.id] if isinstance(node.target, ast.Name) else [])
            )
            val = node.value
            if val is None:
                continue
            if any(n in target_dicts for n in names) and isinstance(val, ast.Dict):
                if all(isinstance(k, ast.Constant) and isinstance(k.value, str) for k in val.keys):
                    return [str(k.value) for k in val.keys]
    return None


def discover_batch_orders() -> dict[str, list[str]]:
    """Return `{batch_name: [prop_names...]}` without requiring Blender `bpy`."""
    orders: dict[str, list[str]] = {}
    for name in (*BUILTIN_BATCH_ORDER, *PLUGGABLE_BATCH_NAMES):
        pkg_init = HERE / name / "__init__.py"
        if not pkg_init.exists():
            continue
        parsed = _extract_order_from_ast(pkg_init, name)
        if parsed:
            orders[name] = parsed
        elif name in BUILTIN_PROP_ORDERS:
            orders[name] = list(BUILTIN_PROP_ORDERS[name])
        else:
            order, _ = _load_batch_module(name)
            orders[name] = order
    return orders


def _load_batch_module(batch_name: str) -> tuple[list[str], dict[str, Callable]]:
    mod = importlib.import_module(batch_name)
    upper = batch_name.upper()
    props = getattr(mod, f"{upper}_PROPS", None) or getattr(mod, "PROPS", None)
    order = getattr(mod, f"{upper}_ORDER", None) or getattr(mod, "ORDER", None)
    if props is None:
        raise ImportError(f"Batch module '{batch_name}' must export {upper}_PROPS or PROPS")
    if order is None:
        order = list(props.keys())
    return list(order), dict(props)


def discover_batches() -> dict[str, tuple[list[str], dict[str, Callable]]]:
    """Return ordered mapping `{batch_name: (prop_order, prop_builders)}` for all installed batches."""
    batches: dict[str, tuple[list[str], dict[str, Callable]]] = {}
    for name in BUILTIN_BATCH_ORDER:
        batches[name] = _load_batch_module(name)
    for name in PLUGGABLE_BATCH_NAMES:
        pkg_init = HERE / name / "__init__.py"
        if pkg_init.exists():
            batches[name] = _load_batch_module(name)
    return batches


def all_prop_names(batches: dict[str, list[str]] | dict[str, tuple[list[str], dict[str, Callable]]] | None = None) -> list[str]:
    reg = batches if batches is not None else discover_batch_orders()
    names: list[str] = []
    for entry in reg.values():
        order = entry[0] if isinstance(entry, tuple) else entry
        names.extend(order)
    return names
