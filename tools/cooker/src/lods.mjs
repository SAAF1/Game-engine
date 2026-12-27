// Finds detail levels stored side by side in one file, such as `body_LOD0` and `body_LOD1`.
import { CookError } from './read.mjs';

const TAG = /^(.*?)[_.-]?LOD_?(\d+)$/i;

/** The tag on a node, or on the nearest node above it that has one. */
function tag(node) {
  for (let n = node; n; n = n.getParentNode()) {
    const match = TAG.exec(n.getName());
    if (match) return { base: match[1], level: +match[2] };
  }
  return null;
}

/** Bevy finds nodes by name, so every drawn node needs its own. Returns the names it changed. */
export function nameDrawnNodes(document) {
  const nodes = document.getRoot().listNodes(), used = new Set(nodes.filter((n) => !n.getMesh()).map((n) => n.getName()));
  const changed = [];
  for (const node of nodes.filter((n) => n.getMesh())) {
    const wanted = node.getName() || node.getMesh().getName() || 'mesh';
    let name = wanted;
    // The tag has to stay at the end.
    for (let i = 2; used.has(name); i++) {
      const match = TAG.exec(wanted);
      name = match ? `${match[1]}_${i}_LOD${match[2]}` : `${wanted}_${i}`;
    }
    used.add(name);
    if (name !== node.getName()) {
      changed.push(`"${node.getName()}" is now "${name}"`);
      node.setName(name);
    }
  }
  return changed;
}

/**
 * The manifest's `lods`. Parts without a tag appear in every level. A part with fewer levels than the
 * others keeps its last one, unless `ends` names it (`*` stands for anything): then nothing of it is drawn further away.
 */
export function findLods(document, heights, ends = []) {
  const stops = ends.map((p) => new RegExp(`^${p.replace(/[.+?^${}()|[\]\\]/g, '\\$&').replace(/\*/g, '.*')}$`));
  const drawn = document.getRoot().listNodes().filter((n) => n.getMesh()).map((n) => ({ name: n.getName(), tag: tag(n) }));
  const tagged = drawn.filter((d) => d.tag);
  if (!tagged.length) {
    if (heights) throw new CookError('lodScreenHeights is set, but no node name ends in _LOD0, _LOD1 and so on');
    return [];
  }
  const levels = [...new Set(tagged.map((d) => d.tag.level))].sort((a, b) => a - b);
  // Covering half as much of the picture for each level is a starting point. A recipe can change it.
  const screen = heights ?? levels.map((_, i) => (i === levels.length - 1 ? 0 : Math.round(1000 * 0.4 * 0.4 ** i) / 1000));
  if (screen.length !== levels.length) {
    throw new CookError(`lodScreenHeights has ${screen.length} numbers, but the model has ${levels.length} detail levels`);
  }
  const available = new Map();
  for (const { tag: { base, level } } of tagged) available.set(base, [...(available.get(base) ?? []), level]);
  for (const [i, p] of ends.entries()) if (![...available.keys()].some((base) => stops[i].test(base))) throw new CookError(`ends: no part with detail levels is called "${p}"`);
  return levels.map((level, i) => ({
    min_screen_height: screen[i],
    nodes: drawn.filter(({ tag: t }) => {
      if (!t) return true;
      if (stops.some((s) => s.test(t.base))) return t.level === level;
      const own = available.get(t.base).filter((l) => l <= level);
      return own.length ? t.level === Math.max(...own) : false;
    }).map((d) => d.name),
  }));
}
