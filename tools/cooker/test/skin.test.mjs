// A skin of planks and the ribs under it. Written before the code: the answers come from the README, worked out by hand.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { bodyOf } from '../src/checks.mjs';
import { build, lay } from '../src/pieces.mjs';
import { dot, refused, sub } from './helpers.mjs';

const PINE = { of: 'pine', look: 'spar' }, OAK = { of: 'oak', look: 'spar' };
const file = (pieces, more = {}) => JSON.stringify({ name: 'try', stands: 'loose', pieces, ...more });
const THICK = 0.02;
const plank = (skin, more = {}) => ({ plank: { skin, thick: THICK, ...PINE, ...more } });
const rib = (ribs, more = {}) => ({ rib: { ribs: { under: 'plank', ...ribs }, wide: 0.04, thick: 0.04, ...OAK, ...more } });
const entry = (name, pieces) => lay(file(pieces)).pieces.filter((p) => p.entry === name);
const planks = (...of) => entry('plank', plank(...of));

const sum = (list, of) => list.reduce((all, each) => all + of(each), 0), volume = (piece) => bodyOf(piece).volume;
const same = (found, want, room, what) => assert.ok(Math.abs(found - want) <= room * Math.abs(want), `${what}: ${found}, not ${want}`);
const close = (found, want, room, what) => assert.ok(Math.abs(found - want) <= room, `${what}: ${found}, not ${want}`);
const unit = (v) => { const long = Math.hypot(...v); return v.map((c) => c / long); }, rad = (degrees) => (degrees * Math.PI) / 180;
/** Metres. Room for rounding. */
const NEAR = 1e-6;

/** A line across: part of a circle round the Z axis, from `from` to `to` degrees. 0 is straight down, 90 is +X, 180 is up. */
const arc = (radius, z, from, to, count = 48) => Array.from({ length: count + 1 }, (_, i) => { const a = rad(from + ((to - from) * i) / count); return [radius * Math.sin(a), -radius * Math.cos(a), z]; });
/** Where a point is on such a line, in degrees, and how far from the axis. */
const angle = ([x, y]) => { const a = (Math.atan2(x, -y) * 180) / Math.PI; return a < -90 ? a + 360 : a; }, radius = ([x, y]) => Math.hypot(x, y);
const evenly = (from, to, count) => Array.from({ length: count + 1 }, (_, i) => from + ((to - from) * i) / count);
/** Half a pipe of radius 1, its open side towards -X, from z = 0 to `long`. */
const pipe = (long, [from, to] = [0, 180]) => [0, long / 2, long].map((z) => arc(1, z, from, to));
/** A barrel: 1 in the middle, 0.7 at both ends. */
const barrel = (from, to, size = 1) => evenly(-1, 1, 8).map((z) => arc(size * (1 - 0.3 * z * z), size * z, from, to));
/** Longer on top: 2 m below, 3 in the middle, 4 above. Flat, and it looks towards +X. */
const FAN = [[[0, 0, -1], [0, 1, -2]], [[0, 0, 1], [0, 1, 2]]];

const points = (piece) => piece.solid.flatMap(({ hull }) => hull);
const reach = (list) => { const all = [].concat(list).flatMap(points), on = (pick) => [0, 1, 2].map((k) => all.reduce((best, p) => pick(best, p[k]), all[0][k])); return { low: on(Math.min), high: on(Math.max) }; };
/** Planks of a skin that runs along Z, strip by strip: a new one begins where the next plank lies further back. */
function strips(list) {
  const all = [];
  for (const piece of list) {
    const at = reach(piece).low[2];
    if (!all.length || at < reach(all.at(-1).at(-1)).low[2] + NEAR) all.push([]);
    all.at(-1).push(piece);
  }
  return all;
}

test('one long plank a strip: counted from the keel, side by side, `thick` outwards', () => {
  const list = planks({ sections: pipe(2), strips: 9, long: 2 });
  assert.deepEqual(list.map((p) => p.name), Array.from({ length: 9 }, (_, i) => `plank/${i}`));
  list.forEach((piece, i) => {
    assert.deepEqual([piece.entry, piece.of, piece.look], ['plank', 'pine', 'spar']);
    const all = points(piece), { low, high } = reach(piece), angles = all.map(angle);
    close(low[2], 0, NEAR, 'start');
    close(high[2], 2, NEAR, 'end');
    // 9 strips of 20 degrees.
    close(Math.min(...angles), 20 * i, 0.05, `${piece.name}, lower edge`);
    close(Math.max(...angles), 20 * i + 20, 0.05, `${piece.name}, upper edge`);
    // Corners lie on the sections. Outside there is 1 / cos 10 more room where the thickness is measured square to a flat strip.
    for (const p of all) {
      const out = radius(p) - 1, inner = Math.abs(out) < 1e-4;
      assert.ok(inner || (out > THICK - 1e-4 && out < THICK / Math.cos(rad(10)) + 1e-4), `${piece.name}: a corner ${out} m outside`);
    }
    assert.ok(all.some((p) => radius(p) < 1 + 1e-4) && all.some((p) => radius(p) > 1 + THICK / 2));
  });
});

test('outside is left of who looks along the sections, with their way for up', () => {
  const outwards = (sections) => { const far = planks({ sections, strips: 12, long: 2 }).flatMap(points).map(radius); return [Math.min(...far), Math.max(...far)]; };
  const there = pipe(2), back = there.toReversed(), down = there.map((line) => line.toReversed());
  for (const [sections, low, high] of [[there, 1, 1 + THICK], [back, 1 - THICK, 1], [down, 1 - THICK, 1], [back.map((line) => line.toReversed()), 1, 1 + THICK]]) {
    const [least, most] = outwards(sections);
    close(least, low, 1e-3, 'nearest to the axis');
    close(most, high, 1e-3, 'furthest from the axis');
  }
  // In the README's example it is +X.
  const flat = reach(planks({ sections: FAN, strips: 2, long: 5 }));
  close(flat.low[0], 0, NEAR, 'inner side');
  close(flat.high[0], THICK, NEAR, 'outer side');
});

test('a pipe and a part of a sphere have the volume of their area', () => {
  // Flat strips of 11.25 degrees cut off corners: 1 in 150 of it, and nearly as much again from the thickness.
  same(sum(planks({ sections: pipe(3), strips: 16, long: 1 }), volume), (Math.PI / 2) * 3 * ((1 + THICK) ** 2 - 1), 0.015, 'm3 of half a pipe');
  // A belt of a sphere is as large as the same height of a cylinder round it: 2 pi / 3 * 1.2 m2. Strips of 7.5 degrees.
  const belt = evenly(-0.6, 0.6, 12).map((z) => arc(Math.sqrt(1 - z * z), z, 30, 150)), area = ((2 * Math.PI) / 3) * 1.2;
  const list = planks({ sections: belt, strips: 16, long: 0.5, step: 0.05 });
  same(sum(list, volume), (area * ((1 + THICK) ** 3 - 1)) / 3, 0.01, 'm3 of a belt of a sphere');
});

test('strips are narrower where sections are shorter, and all run from end to end', () => {
  const list = planks({ sections: [arc(1, 0, 0, 180), arc(0.5, 2, 0, 180)], strips: 10, long: 3 });
  assert.equal(list.length, 10);
  // Between the two edges of 18 degrees, straight across.
  const width = (piece, z, r) => { const on = points(piece).filter((p) => Math.abs(p[2] - z) < 1e-4 && Math.abs(radius(p) - r) < 1e-4); assert.ok(on.length >= 2, `${piece.name}: no edge at z = ${z}`); return Math.max(...on.flatMap((p) => on.map((q) => Math.hypot(...sub(p, q))))); };
  for (const piece of list) {
    close(width(piece, 0, 1), 2 * Math.sin(rad(9)), 1e-3, `${piece.name}, wide end`);
    close(width(piece, 2, 0.5), Math.sin(rad(9)), 1e-3, `${piece.name}, narrow end`);
  }
  // A cone: half the girth of both ends, times the slant.
  same(sum(list, volume), THICK * (Math.PI / 2) * 1.5 * Math.hypot(2, 0.5), 0.02, 'm3 of half a cone');
});

test('`long` cuts all strips alike, and every second one begins and ends with half a plank', () => {
  for (const [long, most, count, whole] of [[6, 1.7, 5, 4], [6, 2, 2, 3], [4, 2.1, 3, 2], [2, 0.3, 7, 7]]) {
    const list = planks({ sections: pipe(long), strips: count, long: most }), all = strips(list), one = long / whole;
    assert.deepEqual(list.map((p) => p.name), list.map((_, i) => `plank/${i}`));
    assert.deepEqual(all.map((strip) => strip.length), Array.from({ length: count }, (_, i) => whole + (i % 2)), `${long} m in planks of ${most}`);
    all.forEach((strip, i) => {
      const cuts = i % 2 ? [0, ...evenly(one / 2, long - one / 2, whole - 1), long] : evenly(0, long, whole);
      strip.forEach((piece, k) => {
        const { low, high } = reach(piece);
        close(low[2], cuts[k], 1e-4, `${piece.name}, start`);
        close(high[2], cuts[k + 1], 1e-4, `${piece.name}, end`);
        close(piece.solid.length ? angle(points(piece)[0]) : NaN, (180 / count) * (i + 0.5), 90 / count + 0.05, `${piece.name}, its strip`);
      });
    });
  }
  // The longest strip says how many: 3.75 m, or 4 at its edge, in planks of 1.5. The shortest alone would need two.
  assert.deepEqual(strips(planks({ sections: FAN, strips: 4, long: 1.5 })).map((strip) => strip.length), [3, 4, 3, 4]);
});

test('`step` is the longest straight stretch, 0.25 m unless told', () => {
  for (const [more, most] of [[{}, 0.25], [{ step: 0.1 }, 0.1], [{ step: 0.7 }, 0.7]]) {
    for (const piece of planks({ sections: pipe(3), strips: 3, long: 1.6, ...more })) {
      const ends = piece.solid.map((solid) => reach({ solid: [solid] })).map(({ low, high }) => [low[2], high[2]]).sort((a, b) => a[0] - b[0]);
      for (const [low, high] of ends) assert.ok(high - low <= most + 1e-4, `${piece.name}: a stretch of ${high - low} m, not ${most}`);
      // One goes on where the last one ends.
      ends.slice(1).forEach(([low], i) => close(low, ends[i][1], 1e-4, `${piece.name}, stretch ${i + 1}`));
    }
  }
});

/** What a line meets of the solids: whether any is in its way. The room is for rounding. */
const stops = ({ faces }, from, way) => {
  let low = 0, high = Infinity;
  for (const { n, d } of faces) {
    const slope = dot(n, way), off = d + NEAR - dot(n, from);
    if (Math.abs(slope) < 1e-12) { if (off < 0) return false; } else if (slope > 0) high = Math.min(high, off / slope); else low = Math.max(low, off / slope);
  }
  return low <= high;
};
test('no light gets through: not between two strips, not at a joint', () => {
  const list = planks({ sections: barrel(20, 160), strips: 8, long: 0.9 }), parts = list.flatMap((p) => bodyOf(p).parts);
  const balls = parts.map((part) => { const at = part.low.map((v, k) => (v + part.high[k]) / 2); return { part, at, far: Math.hypot(...sub(part.high, at)) + NEAR }; });
  let lines = 0;
  // Right beside each edge of each stretch, on all sides. A gap would be there.
  for (const { faces } of parts) for (const { ring } of faces) ring.forEach((p, i) => {
    const q = ring[(i + 1) % ring.length];
    for (const share of [0.03, 0.5]) {
      const on = p.map((v, k) => v + (q[k] - v) * share), a = rad(angle(on)), side = [Math.cos(a), Math.sin(a), 0];
      // The rim of the skin leans, so what is near it is left out.
      if (Math.abs(on[2]) > 0.96 || Math.abs(angle(on) - 90) > 67) continue;
      for (const back of [0, 0.3]) for (const [u, v] of [[2e-4, 0], [-2e-4, 0], [0, 2e-4], [0, -2e-4]]) {
        const from = [0, 0, on[2] * (1 - back)], way = unit(sub([on[0] + side[0] * u, on[1] + side[1] * u, on[2] + v], from));
        const shut = balls.some(({ part, at, far }) => { const to = sub(at, from), ahead = dot(to, way); return ahead > 0 && dot(to, to) - ahead * ahead <= far * far && stops(part, from, way); });
        assert.ok(shut, `light beside ${on}`);
        lines++;
      }
    }
  });
  assert.ok(lines > 5000, `only ${lines} lines`);
});

/** How far a point is outside a piece's solids: at least so much. Below 0 inside. */
const outside = (parts, p) => Math.min(...parts.map(({ faces }) => Math.max(...faces.map(({ n, d }) => dot(n, p) - d))));
const README = [[[0, 0, -2], [0, 0.6, -2.3]], [[0, 0, 0], [0.5, 0.1, 0], [0.7, 0.6, 0]], [[0, 0.1, 2], [0.5, 0.6, 2]]];
test('the skin goes through all sections, which lie on its inner side', () => {
  // Narrow strips: where it bends most, a flat one of 4.5 cm is a few mm off.
  for (const sections of [README, barrel(10, 120)]) {
    const parts = planks({ sections, strips: 24, long: 2.2, step: 0.05 }).flatMap((p) => bodyOf(p).parts);
    for (const p of sections.flat()) close(outside(parts, p), 0, 0.004, `a section's point ${p}: m from the inner side`);
  }
});

test('it bends smoothly between the sections, along and across', () => {
  const turn = (a, b) => Math.acos(Math.min(1, dot(a, b))) / rad(1), most = (ways) => Math.max(...ways.slice(1).map((way, i) => turn(ways[i], way)));
  // Out by half a metre and back: a fold at the middle section would turn by 28 degrees.
  const [low] = planks({ sections: [[-2, 0], [0, 0.5], [2, 0]].map(([z, x]) => [[x, 0, z], [x, 1, z]]), strips: 2, long: 10, step: 0.1 });
  /** From the middle of one hull to that of the next. */
  const ways = (hulls) => { const middles = hulls.map((hull) => [0, 1, 2].map((k) => sum(hull, (p) => p[k]) / hull.length)); return middles.slice(1).map((p, i) => unit(sub(p, middles[i]))); };
  const along = ways(low.solid.map(({ hull }) => hull).sort((a, b) => sum(a, (p) => p[2]) / a.length - sum(b, (p) => p[2]) / b.length));
  assert.ok(along.length > 30 && most(along) < 10, `turns by ${most(along)} along`);
  // The same across: two metres that turn by 60 degrees, in 24 strips. A fold would turn by 30 twice.
  const line = (z) => [[0, 0, z], [0, 1, z], [Math.sin(rad(60)), 1.5, z]];
  const across = ways(planks({ sections: [line(0), line(1)], strips: 24, long: 2 }).map(points));
  assert.ok(most(across) < 20, `turns by ${most(across)} across`);
});

test('the grain runs along each plank, unless told', () => {
  for (const { grain } of planks({ sections: pipe(3), strips: 4, long: 1 })) close(Math.abs(grain[2]), 1, 1e-6, 'grain along the pipe');
  // On the barrel it follows the bend, from the plank's one end to the other.
  for (const piece of planks({ sections: barrel(20, 160), strips: 10, long: 0.7, step: 0.1 })) {
    const all = points(piece), { low, high } = reach(piece), middle = (z) => { const on = all.filter((p) => Math.abs(p[2] - z) < 0.02); return [0, 1, 2].map((k) => sum(on, (p) => p[k]) / on.length); };
    const way = unit(sub(middle(high[2]), middle(low[2])));
    assert.ok(Math.abs(dot(piece.grain, way)) > Math.cos(rad(3)), `${piece.name}: grain ${piece.grain}, not ${way}`);
  }
  for (const { grain } of planks({ sections: pipe(3), strips: 4, long: 1 }, { grain: null })) assert.equal(grain, null);
});

/** All of `list` and then all of it again in the mirror. */
function twins(list) {
  const half = list.length / 2;
  for (let i = 0; i < half; i++) {
    const a = reach(list[i]), b = reach(list[i + half]);
    close(a.low[0], -b.high[0], NEAR, `${list[i + half].name} in the mirror`);
    for (const k of [1, 2]) close(a.low[k], b.low[k], NEAR, `${list[i + half].name} in the mirror`);
    same(volume(list[i + half]), volume(list[i]), 1e-6, 'm3');
  }
}
test('a side like the README example lies there, first one side and then the other', () => {
  const pieces = { ...plank({ sections: README, strips: 8, long: 1.9, step: 0.2 }, { mirror: 'x' }), ...rib({ every: 0.4, parts: 2 }, { mirror: 'x' }) };
  // Strips of over 3.8 m and under 5.7: three planks each, and four in every second.
  const skin = entry('plank', pieces), ribs = entry('rib', pieces);
  assert.deepEqual(skin.map((p) => p.name), Array.from({ length: 56 }, (_, i) => `plank/${i}`));
  twins(skin);
  // Each side has the same whole number of ribs, each in two parts.
  assert.ok(ribs.length >= 40 && ribs.length % 4 === 0, `${ribs.length} parts of ribs`);
  twins(ribs);
});

test('ribs lie on the inner side in even gaps, half a gap from the ends', () => {
  // 3 m in gaps of at most 0.4: eight of 0.375.
  const ribs = entry('rib', { ...plank({ sections: pipe(3), strips: 16, long: 1.6 }), ...rib({ every: 0.4 }, { wide: 0.05, thick: 0.1 }) });
  assert.deepEqual(ribs.map((p) => p.name), Array.from({ length: 8 }, (_, i) => `rib/${i}`));
  ribs.forEach((piece, i) => {
    assert.deepEqual([piece.of, piece.look], ['oak', 'spar']);
    const { low, high } = reach(piece), far = points(piece).map(radius), angles = points(piece).map(angle);
    close(low[2], 0.1875 + 0.375 * i - 0.025, 1e-4, `${piece.name}, wide along the skin`);
    close(high[2], 0.1875 + 0.375 * i + 0.025, 1e-4, `${piece.name}, wide along the skin`);
    close(Math.max(...far), 1, 1e-4, `${piece.name}, at the skin`);
    close(Math.min(...far), 0.9, 2e-3, `${piece.name}, thick inwards`);
    close(Math.min(...angles), 0, 0.1, `${piece.name}, from the first point of the sections`);
    close(Math.max(...angles), 180, 0.1, `${piece.name}, to the last`);
    // Flat stretches under flat strips, as with the pipe.
    same(volume(piece), 0.05 * (Math.PI / 2) * (1 - 0.9 ** 2), 0.015, `${piece.name}, m3`);
  });
  // Just enough gaps: 3 m in six of 0.5.
  assert.equal(entry('rib', { ...plank({ sections: pipe(3), strips: 4, long: 3 }), ...rib({ every: 0.501 }) }).length, 6);
});

test('the gaps are measured along the middle of the skin, and ribs lean with it', () => {
  // 3 m there, so six of 0.5. Below it would be four, above eight.
  const ribs = entry('rib', { ...plank({ sections: FAN, strips: 4, long: 5 }), ...rib({ every: 0.501 }) });
  assert.equal(ribs.length, 6);
  ribs.forEach((piece, i) => {
    const { low, high } = reach(piece), middle = -1.25 + 0.5 * i;
    close((low[2] + high[2]) / 2, middle, 0.01, `${piece.name} in the middle`);
    close(low[0], -0.04, 1e-4, 'inwards');
    close(high[0], 0, 1e-4, 'at the skin');
    // From 2/3 of that below to 4/3 above.
    const mean = (list) => sum(list, (p) => p[2]) / list.length, all = points(piece);
    close(mean(all.filter((p) => p[1] < 0.05)), (middle * 2) / 3, 0.02, `${piece.name} below`);
    close(mean(all.filter((p) => p[1] > 0.95)), (middle * 4) / 3, 0.02, `${piece.name} above`);
  });
});

test('`parts` cuts each rib into equal lengths that touch, each with its own grain', () => {
  // Seven strips, so that cuts fall inside one.
  for (const parts of [2, 3, 5]) {
    const ribs = entry('rib', { ...plank({ sections: pipe(2), strips: 7, long: 2 }), ...rib({ every: 0.5, parts }) }), each = 180 / parts;
    assert.deepEqual(ribs.map((p) => p.name), Array.from({ length: 4 * parts }, (_, i) => `rib/${i}`));
    ribs.forEach((piece, i) => {
      const from = each * (i % parts), angles = points(piece).map(angle), { low, high } = reach(piece);
      close((low[2] + high[2]) / 2, 0.25 + 0.5 * Math.floor(i / parts), 1e-4, `${piece.name}, its rib`);
      // Inside a flat strip even lengths aren't quite even angles, and the cut may lean with the strip: together under a degree.
      close(Math.min(...angles), from, 1, `${piece.name}, start`);
      close(Math.max(...angles), from + each, 1, `${piece.name}, end`);
      // An end in the middle of a flat strip lies 2.5 cm further in, which leans the line between both ends by up to 3.
      const middle = rad(from + each / 2);
      assert.ok(Math.abs(dot(piece.grain, [Math.cos(middle), Math.sin(middle), 0])) > Math.cos(rad(4)), `${piece.name}: grain ${piece.grain}`);
    });
  }
});

/** The fastenings between the entries `a` and `b`. */
const between = (made, a, b) => { const of = new Map(made.pieces.map((p) => [p.name, p.entry])); return made.fastenings.filter((f) => (of.get(f.a) === a && of.get(f.b) === b) || (of.get(f.a) === b && of.get(f.b) === a)); };
test('the whole `build` nails every rib to every strip, and the strips to each other', () => {
  for (const [name, sections] of [['pipe', pipe(2)], ['barrel', barrel(0, 180)]]) {
    const pieces = { ...plank({ sections, strips: 6, long: 0.9 }, { mirror: 'x' }), ...rib({ every: 0.5 }, { mirror: 'x' }) };
    // The seam alone can't carry one side, so each rib is glued to its twin.
    const made = build(file(pieces, { held: [{ a: 'rib', b: 'rib', by: 'glue', pull: 9000, slide: 9000 }] }));
    const skin = made.pieces.filter((p) => p.entry === 'plank'), ribs = made.pieces.filter((p) => p.entry === 'rib');
    // Each side: strips of 3 and 4 planks by turns, and ribs in gaps of 0.5, on the longer way over the barrel too few to fit in four.
    assert.deepEqual([skin.length, ribs.length], [42, name === 'pipe' ? 8 : 10], name);
    const strip = new Map(strips(skin.slice(0, 21)).flatMap((list, i) => list.map((p) => [p.name, i])));
    const nails = between(made, 'plank', 'rib');
    for (const f of nails) assert.deepEqual([f.by, f.pull, f.slide], ['iron nail', 1000, 1600], `${f.a} on ${f.b}`);
    for (const { name: one } of ribs.slice(0, ribs.length / 2)) {
      const own = nails.filter((f) => f.a === one || f.b === one), found = new Set(own.map((f) => strip.get(f.a === one ? f.b : f.a)));
      assert.deepEqual([...found].filter((i) => i !== undefined).sort(), [0, 1, 2, 3, 4, 5], `${name}: strips that ${one} holds`);
      // Six flat strips of 30 degrees, 0.04 wide.
      if (name === 'pipe') same(sum(own, (f) => f.area), 0.04 * 6 * 2 * Math.sin(rad(15)), 0.02, `m2 under ${one}`);
    }
    const seams = between(made, 'plank', 'plank').filter((f) => strip.has(f.a) && strip.has(f.b));
    for (const f of seams) { assert.equal(f.by, 'seam'); close(Math.abs(strip.get(f.a) - strip.get(f.b)), 1, 0, `${f.a} beside ${f.b}`); }
    assert.equal(new Set(seams.map((f) => Math.min(strip.get(f.a), strip.get(f.b)))).size, 5, `${name}: strips side by side`);
  }
});

test('a mistake in the skin is refused with its name', () => {
  const skin = (more, beside) => () => planks({ sections: pipe(1), strips: 2, long: 2, ...more }, beside);
  assert.equal(skin()().length, 2);
  for (const strips of [1, 0, 1001, 2.5, '4']) refused(skin({ strips }), 'plank', /strips/);
  for (const sections of [pipe(1).slice(1, 2), [[[0, 0, 0]], [[0, 0, 1], [0, 1, 1]]]]) refused(skin({ sections }), 'plank', /section/);
  for (const key of ['long', 'step']) refused(skin({ [key]: 0 }), 'plank', new RegExp(key));
  for (const [key, value] of [['row', { count: 2, step: [5, 0, 0] }], ['trim', []], ['moves', 'free']]) refused(skin({}, { [key]: value }), 'plank', new RegExp(key));
  // Two lines like an X, and two that begin and end together.
  refused(skin({ sections: [[[0, 0, 0], [0, 1, 1]], [[0, 0, 1], [0, 1, 0]]] }), 'plank', /section/);
  refused(skin({ sections: [[[0, 0, 0], [0, 1, 0]], [[0, 0, 0], [0, 0.5, 0.5], [0, 1, 0]]] }), 'plank', /section/);
  // One end may be shared: a flat triangle of half a m2.
  const corner = planks({ sections: [[[0, 0, 0], [0, 1, 0]], [[0, 0, 0], [0, 1, 1]]], strips: 4, long: 5 });
  assert.equal(corner.length, 4);
  same(sum(corner, volume), 0.5 * THICK, 1e-3, 'm3 of the triangle');
});

test('a skin that bends tighter than it is thick is refused', () => {
  // Hollow on the outside, so there it has less room: across first, then along. Well clear of the edge, as a smooth line
  // through points is no exact circle.
  const across = [0, 1].map((z) => arc(1, z, 30, 150).toReversed());
  const along = evenly(-60, 60, 24).map((a) => [0, 1].map((y) => [1 - Math.cos(rad(a)), y, Math.sin(rad(a))]));
  for (const [sections, strips] of [[across, 12], [along, 2]]) {
    const skin = (thick) => () => planks({ sections, strips, long: 5, step: 0.1 }, { thick });
    assert.equal(skin(0.7)().length, strips);
    refused(skin(1.3), 'plank', /thick|tight|bend/);
  }
});

test('a mistake in the ribs is refused with their name', () => {
  const skin = plank({ sections: pipe(1), strips: 2, long: 2 }), ribs = (more, beside) => () => entry('rib', { ...skin, post: { stick: [[5, 0, 0], [5, 1, 0]], wide: 0.1, thick: 0.1, ...OAK }, ...rib({ every: 0.5, ...more }, beside) });
  assert.equal(ribs()().length, 2);
  assert.equal(ribs({ parts: 100 })().length, 200);
  for (const under of ['post', 'rib', 'nobody']) refused(ribs({ under }), 'rib', /skin/);
  for (const parts of [0, 101, 1.5]) refused(ribs({ parts }), 'rib', /parts/);
  refused(ribs({ every: 0 }), 'rib', /every/);
  for (const [key, value] of [['row', { count: 2, step: [5, 0, 0] }], ['trim', []], ['moves', 'free']]) refused(ribs({}, { [key]: value }), 'rib', new RegExp(key));
});
