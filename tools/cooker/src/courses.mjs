// A wall of staggered stones from its middle line, openings and corners. Used by pieces.mjs.
//
// Each stretch of the path is measured in half stones from its outer edge. In every second course the upright joints
// lie on the even halves, in the others on the odd ones. Whatever is cut out of a wall only takes joints away, so those
// that are left never lie above each other.

/** docs/specs/MODELS.md: pieces further apart don't touch. */
const TOUCHING = 0.005;
const MOST_ROWS = 1000;
const NEAR = 1e-9;
const metres = (value) => `${Math.round(value * 1e4) / 1e4} m`;

function readCourses(piece, outer) {
  const thick = outer.above0(piece.thick, 'thick'), read = outer.within('`courses`'), { courses } = piece;
  read.keys(courses, ['path', 'rows', 'stone', 'gap'], ['openings']);
  const path = read.points(courses.path, 'path', 2, 2), rows = read.whole(courses.rows, 'rows', 1, MOST_ROWS);
  const [stone, tall] = read.numbers(courses.stone, 'stone', 2).map((v, k) => read.above0(v, `stone[${k}]`)), { gap } = courses;
  if (!Number.isFinite(gap) || gap < 0 || gap > TOUCHING) read.wrong(`\`gap\` is ${JSON.stringify(gap)}; it must be 0 to ${TOUCHING} m, as stones further apart don't touch`);
  if (gap > stone / 10 || gap > tall / 10) read.wrong('`gap` is over a tenth of a stone');
  return { read, thick, path, rows, stone, tall, gap, openings: courses.openings ?? [] };
}

/** The straight stretches of the wall, each with its own half stone. `even`: whether its joints begin on even halves. */
function stretchesOf({ read, path, thick, stone }) {
  const apart = (a, b) => Math.hypot(a[0] - b[0], a[1] - b[1]);
  if (path.length > 2 && apart(path[0], path.at(-1)) < 1e-6) read.wrong("`path` ends where it begins, and a wall that closes in a ring isn't built yet");
  const lines = path.slice(1).map((to, i) => {
    const from = path[i], long = apart(from, to);
    if (long < 1e-6) read.wrong(`\`path[${i + 1}]\` is the same point as the one before`);
    return { from, long, way: [(to[0] - from[0]) / long, (to[1] - from[1]) / long] };
  });
  let even = 0;
  return lines.map((line, i) => {
    const { way, long } = line, before = lines[i - 1], first = i === 0, last = i === lines.length - 1;
    if (!first && Math.abs(before.way[0] * way[0] + before.way[1] * way[1]) > 1e-6) read.wrong(`the corner at \`path[${i}]\` isn't a right angle`);
    // From outer edge to outer edge: a corner reaches half the wall's thickness past its point.
    const start = first ? 0 : -thick / 2, end = long + (last ? 0 : thick / 2);
    const halves = Math.round((end - start) / (stone / 2)), half = (end - start) / halves;
    if (halves < 4 || end - start < 2 * thick + half) read.wrong(`stretch ${i} is only ${metres(long)} long; it needs at least two stones`);
    const stretch = { ...line, first, last, start, end, half, halves, even };
    // In a course where one stretch runs through the corner, the next one doesn't.
    even += halves + 1;
    return stretch;
  });
}

/** The openings, checked against the ends of their stretch and against each other. */
function openingsOf({ read, rows, thick, openings }, stretches) {
  if (!Array.isArray(openings)) read.wrong('`openings` must be a list in [ ]');
  const names = new Set();
  const all = openings.map((opening, i) => {
    const at = read.within(typeof opening?.name === 'string' && opening.name.trim() ? `opening \`${opening.name}\`` : `openings[${i}]`);
    at.keys(opening, ['name', 'stretch', 'from', 'to', 'rows']);
    if (names.has(at.word(opening.name, 'name'))) at.wrong('another opening has this name');
    names.add(opening.name);
    const stretch = stretches[at.whole(opening.stretch, 'stretch', 0, stretches.length - 1)], { half } = stretch;
    const [from, to] = at.numbers([opening.from, opening.to], 'from, to', 2), [low, high] = at.numbers(opening.rows, 'rows', 2);
    at.whole(low, 'rows[0]', 0, rows - 1);
    at.whole(high, 'rows[1]', low + 1, rows);
    if (!(to - from > 0.01)) at.wrong(`goes from ${from} to ${to}; \`to\` must be larger`);
    const left = stretch.start + (stretch.first ? 0 : thick) + half, right = stretch.end - (stretch.last ? 0 : thick) - half;
    if (from < left - NEAR || to > right + NEAR) at.wrong(`leaves less than half a stone beside it. This stretch can be open from ${metres(left)} to ${metres(right)}`);
    return { name: opening.name, at, stretch, from, to, low, high };
  });
  for (const a of all) for (const b of all) {
    // The stone above an opening lies in its next course, so another one can't begin right there.
    if (a === b || a.stretch !== b.stretch || a.from > b.from || a.low > b.high || b.low > a.high) continue;
    if (b.from - a.to < a.stretch.half - NEAR) b.at.wrong(`lies less than half a stone (${metres(a.stretch.half)}) beside opening \`${a.name}\`, or right above or below it`);
  }
  return all;
}

/** One course of one stretch: its runs between openings, each from `a` to `b` with the joints in it. */
function runsOf(stretch, row, openings, { thick, gap }) {
  const { first, last, start, end, half, halves, even } = stretch, quarter = half / 2;
  const isJoint = (k) => (row + even + k) % 2 === 0;
  const from = first || isJoint(0) ? start : start + thick + gap, to = last || isJoint(halves) ? end : end - thick - gap;
  const own = openings.filter((o) => o.stretch === stretch), lintels = own.filter((o) => o.high === row);
  const open = own.filter((o) => row >= o.low && row < o.high).sort((a, b) => a.from - b.from);
  const joints = Array.from({ length: halves + 1 }, (_, k) => k).filter(isJoint).map((k) => start + k * half)
    // One stone lies over the whole opening and a quarter past it.
    .filter((x) => !lintels.some((o) => x > o.from - quarter + NEAR && x < o.to + quarter - NEAR));
  const edges = [from, ...open.flatMap((o) => [o.from, o.to]), to];
  return Array.from({ length: edges.length / 2 }, (_, i) => {
    const a = edges[2 * i], b = edges[2 * i + 1];
    return { a, b, joints: joints.filter((x) => x - a > quarter - NEAR && b - x > quarter - NEAR) };
  });
}

/** All upright joints of such a course. Where it ends at the other stretch of a corner is one too. */
function jointsOf(runs, { first, last, start, end }, gap) {
  const a = runs[0].a, b = runs.at(-1).b;
  return [...(!first && a > start ? [a - gap / 2] : []), ...runs.flatMap((run) => run.joints), ...(!last && b < end ? [b + gap / 2] : [])];
}

/** Where a stretch of the wall is, from `a` to `b` along it and from `low` to `high`, as one box. */
function boxOf({ from, way }, { thick }, [a, b], [low, high]) {
  const angle = Math.atan2(-way[1], way[0]) / 2, middle = (a + b) / 2;
  return { at: [from[0] + way[0] * middle, (low + high) / 2, from[1] + way[1] * middle], half: [(b - a) / 2, (high - low) / 2, thick / 2], turn: [0, Math.sin(angle), 0, Math.cos(angle)] };
}

/** The openings as boxes through the wall. */
export function wallOpenings(piece, outer) {
  const wall = readCourses(piece, outer), { tall, gap } = wall;
  return openingsOf(wall, stretchesOf(wall)).map(({ stretch, from, to, low, high }) => ({ box: boxOf(stretch, wall, [from, to], [low * (tall + gap), high * (tall + gap)]) }));
}

/** One box a stone, course by course from the bottom, and along the path in each. */
export function layCourses(piece, outer) {
  const wall = readCourses(piece, outer), { read, rows, tall, gap } = wall;
  const stretches = stretchesOf(wall), openings = openingsOf(wall, stretches), stones = [], below = [];
  for (let row = 0; row < rows; row++) stretches.forEach((stretch, i) => {
    const { half } = stretch, runs = runsOf(stretch, row, openings, wall), low = row * (tall + gap);
    for (const { a, b, joints } of runs) {
      const lefts = [a, ...joints.map((x) => x + gap / 2)], rights = [...joints.map((x) => x - gap / 2), b];
      lefts.forEach((left, k) => {
        stones.push({ grain: null, solid: [{ box: boxOf(stretch, wall, [left, rights[k]], [low, low + tall]) }] });
      });
    }
    const joints = jointsOf(runs, stretch, gap), close = joints.find((x) => below[i]?.some((y) => Math.abs(x - y) < half / 2 - NEAR));
    if (close !== undefined) read.wrong(`in stretch ${i}, ${metres(close)} along, the upright joints of courses ${row - 1} and ${row} lie less than a quarter of a stone apart. At a corner, \`thick\` should be about half a stone's length`);
    below[i] = joints;
  });
  return stones;
}
