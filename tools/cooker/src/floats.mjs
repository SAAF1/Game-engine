// What floats, and how deep: the upright columns that push like a thing of pieces does. See "What floats" in the README.
//
// A coarse grid tells which air the sea can reach, and at which level. Fine upright rays through the real solids then tell
// how much of the thing, with the air it keeps dry, there is at each height.

const SEA = 1025;
/** What is narrower counts as shut: metres, or a share of the longest side. */
const SHUT = [0.02, 1 / 150];
/** The grid is so much finer upwards, because that is how exactly the sea's way in is known. */
const FINER = 4;
/** Rays across a cell of the grid, each way. */
const RAYS = 4;
/** The columns stand in so many fields across and along, like a ship's. Each is right to so many metres of height. */
const FIELDS = [6, 24], EXACT = 0.005;
/** Dry air below this share of what the thing pushes aside is only a puddle. */
const PUDDLE = 0.01;
/** The floor of what is dry inside is known at so much wider steps along the thing than across it. */
const LONGER = 4;
const TINY = 1e-6;

/** The lowest and highest place of a solid over a rectangle, or null if it isn't there. */
function heightsOver({ faces }, rect) {
  let low = Infinity, high = -Infinity;
  for (const { ring } of faces) {
    let points = ring;
    for (const [axis, sign, edge] of rect) {
      const inside = (p) => sign * (edge - p[axis]), next = [];
      for (let i = 0; i < points.length; i++) {
        const a = points[i], b = points[(i + 1) % points.length], u = inside(a), v = inside(b);
        if (u >= 0) next.push(a);
        if (u >= 0 !== v >= 0) next.push(a.map((c, k) => c + ((b[k] - c) * u) / (u - v)));
      }
      points = next;
    }
    for (const p of points) { low = Math.min(low, p[1]); high = Math.max(high, p[1]); }
  }
  return high > low ? [low, high] : null;
}

/** From where to where an upright line is in a solid, or null. */
function through({ faces }, x, z) {
  let low = -Infinity, high = Infinity;
  for (const { n, d } of faces) {
    const left = d - n[0] * x - n[2] * z;
    if (Math.abs(n[1]) < 1e-9) { if (left < 0) return null; } else if (n[1] > 0) high = Math.min(high, left / n[1]);
    else low = Math.max(low, left / n[1]);
  }
  return high > low ? [low, high] : null;
}

/** Whether a solid lies between two places. */
function parts({ faces }, a, b) {
  let from = 0, to = 1;
  for (const { n, d } of faces) {
    const u = d - n[0] * a[0] - n[1] * a[1] - n[2] * a[2], v = d - n[0] * b[0] - n[1] * b[1] - n[2] * b[2];
    if (u < 0 && v < 0) return false;
    if (u < 0) from = Math.max(from, u / (u - v));
    else if (v < 0) to = Math.min(to, u / (u - v));
  }
  return to > from;
}

/** The air of the grid, each cell with its solids and its free stretches `{ low, high, wet }`: dry until the sea stands at `wet`. */
function airAround(solids, low, high) {
  const size = Math.max(SHUT[0], SHUT[1] * Math.max(...high.map((v, k) => v - low[k]))), step = size / FINER;
  const start = low.map((v, k) => v - (k === 1 ? size + step : size)), steps = [size, step, size];
  const [nx, ny, nz] = start.map((v, k) => Math.ceil((high[k] - v) / steps[k] - TINY) + (k === 1 ? FINER + 1 : 1));
  const cells = Array.from({ length: nx * nz }, (_, at) => ({ solids: [], free: [], middle: [start[0] + (Math.floor(at / nz) + 0.5) * size, start[2] + ((at % nz) + 0.5) * size] })), full = new Uint8Array(nx * nz * ny);
  for (const solid of solids) {
    const [from, to] = [solid.low, solid.high].map((p, end) => [0, 2].map((k) => Math.floor((p[k] - start[k]) / size + (end ? -TINY : TINY))));
    for (let i = from[0]; i <= to[0]; i++) for (let k = from[1]; k <= to[1]; k++) {
      const x = start[0] + i * size, z = start[2] + k * size;
      // What only touches the cell isn't in it.
      const on = heightsOver(solid, [[0, 1, x + size - TINY], [0, -1, x + TINY], [2, 1, z + size - TINY], [2, -1, z + TINY]]);
      if (!on) continue;
      cells[i * nz + k].solids.push(solid);
      const at = (i * nz + k) * ny;
      full.fill(1, at + Math.floor((on[0] - start[1]) / step + TINY), at + Math.ceil((on[1] - start[1]) / step - TINY));
    }
  }
  // A lump of water as large as a cell lies at a place if the cell is free there for all its height.
  const fits = (at, j) => { for (let i = 0; i < FINER; i++) if (full[at + j + i]) return false; return true; };
  const layers = ny - FINER + 1, reached = new Int32Array(nx * nz * layers).fill(-1), todo = Array.from({ length: layers }, () => []);
  const visit = (i, k, j, level) => {
    const cell = i * nz + k, place = cell * layers + j;
    if (reached[place] >= 0 || !fits(cell * ny, j)) return;
    reached[place] = Math.max(level, j);
    todo[reached[place]].push(place);
  };
  for (let i = 0; i < nx; i++) for (let k = 0; k < nz; k++) for (let j = 0; j < layers; j++) if (!i || !k || i === nx - 1 || k === nz - 1 || !j || j === layers - 1) visit(i, k, j, j);
  // The sea rises, and runs on to everything that is no higher.
  // What starts at the border is in the list of its own height already, so the lowest way in always comes first.
  for (let level = 0; level < layers; level++) for (let place; (place = todo[level].pop()) !== undefined;) {
    const j = place % layers, cell = (place - j) / layers, k = cell % nz, i = (cell - k) / nz;
    if (i) visit(i - 1, k, j, level);
    if (i < nx - 1) visit(i + 1, k, j, level);
    if (k) visit(i, k - 1, j, level);
    if (k < nz - 1) visit(i, k + 1, j, level);
    if (j) visit(i, k, j - 1, level);
    if (j < layers - 1) visit(i, k, j + 1, level);
  }
  const height = (j) => start[1] + j * step;
  cells.forEach((cell, at) => {
    for (let j = 0; j < layers; j++) {
      if (!fits(at * ny, j)) continue;
      const first = j, level = reached[at * layers + j];
      while (j + 1 < layers && fits(at * ny, j + 1)) j++;
      cell.free.push({ low: height(first), high: height(j + FINER), wet: level < 0 ? Infinity : level > first + 2 ? height(level) : -Infinity });
    }
  });
  const near = (i, k) => [-1, 0, 1].flatMap((a) => [-1, 0, 1].flatMap((b) => (i + a >= 0 && i + a < nx && k + b >= 0 && k + b < nz ? [cells[(i + a) * nz + k + b]] : [])));
  cells.forEach((cell, at) => { let all; cell.around = () => (all ??= near(Math.floor(at / nz), at % nz)); });
  const cellAt = (x, z) => cells[Math.floor((x - start[0]) / size) * nz + Math.floor((z - start[2]) / size)];
  return { start, size, step, nx, ny, nz, cells, cellAt };
}

/** What is taken up along an upright line, as [low, high, wet]: `wet` only for dry air. */
function takenAt(x, z, cell) {
  const inside = cell.solids.map((solid) => through(solid, x, z)).filter(Boolean).sort((a, b) => a[0] - b[0]), taken = [];
  const dry = (low, high, wet) => { if (Math.min(high, wet) > low) taken.push([low, Math.min(high, wet), wet]); };
  const gap = (low, high) => {
    const free = cell.free.filter((each) => each.low > low - TINY && each.high < high + TINY);
    if (free.length) {
      free.forEach((each, i) => {
        dry(i ? each.low : low, i < free.length - 1 ? each.high : high, each.wet);
        if (i) dry(free[i - 1].high, each.low, Infinity);
      });
      return;
    }
    // Something fills the rest of this cell. Then it is as wet as what it is open to beside it, and shut if that is nothing.
    let wet = Infinity;
    for (const other of cell.around()) for (const each of other.free) {
      const from = Math.max(low, each.low), to = Math.min(high, each.high), y = (from + to) / 2;
      if (to - from > TINY && each.wet < wet && !cell.around().some(({ solids }) => solids.some((solid) => parts(solid, [x, y, z], [other.middle[0], y, other.middle[1]])))) wet = each.wet;
    }
    dry(low, high, wet);
  };
  let top = -Infinity;
  for (const [low, high] of inside) {
    if (low > top + TINY) gap(top, low);
    if (high > top) { taken.push([Math.max(low, top), high, null]); top = high; }
  }
  gap(top, Infinity);
  return taken;
}

/** The fewest straight lines that stay within `room` of a curve given by its values at 0, 1, 2 and so on. */
function corners(curve, room) {
  const kept = [0], split = (a, b) => {
    let worst = a, most = room;
    for (let i = a + 1; i < b; i++) {
      const off = Math.abs(curve[a] + ((curve[b] - curve[a]) * (i - a)) / (b - a) - curve[i]);
      if (off > most) { worst = i; most = off; }
    }
    if (worst > a) { split(a, worst); split(worst, b); } else kept.push(b);
  };
  split(0, curve.length - 1);
  return kept;
}

/** What `columns` push aside with the sea at `y`, m3. */
const pushed = (columns, y) => columns.reduce((sum, { bottom, height, area }) => sum + area * Math.min(Math.max(y - bottom[1], 0), height), 0);

/**
 * The closed volume in which no sea is drawn: the dry air up to `lid`, and a little way into the wood around it. Its floor
 * is a net that is fine across the thing and wider along it, its sides are upright, and its lid is flat.
 */
function dryInside({ start, size, nx, nz, cellAt }, lid) {
  const steps = [size, size * LONGER], counts = [nx, nz].map((n, i) => Math.ceil(((n - 0.02) * size) / steps[i]) + 1);
  const place = (...node) => node.map((n, i) => start[2 * i] + Math.min(0.01 * size + n * steps[i], ([nx, nz][i] - 0.01) * size));
  /** How low the floor is there, or null where no air stays dry. */
  const floorAt = ([x, z]) => {
    const taken = takenAt(x, z, cellAt(x, z)), i = taken.findIndex(([low, , wet]) => Number.isFinite(wet) && wet !== null && wet > lid - TINY && low < lid - TINY);
    if (i < 0) return null;
    let first = i;
    while (first && taken[first][0] - taken[first - 1][1] < TINY) first--;
    return taken[i][0] - Math.min((taken[i][0] - taken[first][0]) / 2, size / 2);
  };
  const isFull = ([x, z]) => cellAt(x, z).solids.some((solid) => { const on = through(solid, x, z); return on && on[0] < lid - TINY && on[1] > lid - size; });
  const vertices = [], triangles = [], put = ([x, z], y) => vertices.push([x, y, z]) - 1;
  const nodes = Array.from({ length: counts[0] }, (_, i) => Array.from({ length: counts[1] }, (__, k) => { const y = floorAt(place(i, k)); return y === null ? null : put(place(i, k), y); }));
  /** Where the floor ends between two nodes: in the middle of the wood that stands there. */
  const ends = new Map(), endOf = ([i, k], [m, n]) => {
    const key = [i, k, m, n].join();
    if (!ends.has(key)) {
      const from = place(i, k), to = place(m, n), far = Math.hypot(to[0] - from[0], to[1] - from[1]), at = (t) => from.map((v, axis) => v + (to[axis] - v) * t);
      let [dry, wet] = [0, 1], floor = vertices[nodes[i][k]][1];
      for (let pass = 0; pass < 12; pass++) { const t = (dry + wet) / 2, y = floorAt(at(t)); if (y === null) wet = t; else { dry = t; floor = y; } }
      let on = 0;
      while (on < size && dry + (on + size / 20) / far < 1 && isFull(at(dry + (on + size / 20) / far))) on += size / 20;
      ends.set(key, put(at(dry + on / 2 / far), Math.min(floor, lid - 0.001)));
    }
    return ends.get(key);
  };
  const rim = [];
  for (let i = 0; i + 1 < counts[0]; i++) for (let k = 0; k + 1 < counts[1]; k++) {
    const around = [[i, k], [i + 1, k], [i + 1, k + 1], [i, k + 1]], ring = [];
    around.forEach((a, n) => {
      const b = around[(n + 1) % 4], [u, v] = [a, b].map(([p, q]) => nodes[p][q]);
      if (u !== null) ring.push([u, false]);
      // True for a corner after which the floor ends.
      if (u !== null && v === null) ring.push([endOf(a, b), true]);
      if (u === null && v !== null) ring.push([endOf(b, a), false]);
    });
    for (let n = 2; n < ring.length; n++) triangles.push([ring[0][0], ring[n - 1][0], ring[n][0]]);
    ring.forEach(([a, last], n) => { if (last) rim.push([a, ring[(n + 1) % ring.length][0]]); });
  }
  if (!triangles.length) return null;
  const above = new Map(), top = (a) => { if (!above.has(a)) above.set(a, put([vertices[a][0], vertices[a][2]], lid)); return above.get(a); };
  const middle = put([0, 1].map((axis) => rim.reduce((sum, [a]) => sum + vertices[a][2 * axis], 0) / rim.length), lid);
  for (const [a, b] of rim) triangles.push([b, a, top(a)], [b, top(a), top(b)], [top(b), top(a), middle]);
  return { vertices, triangles };
}

/** `bodies`: all solids of the thing, see `bodyOf`. `mass` with all that lies in it, kg. */
export function floatOf(bodies, mass, read) {
  const solids = bodies.flatMap((body) => body.parts), reach = (pick, side) => [0, 1, 2].map((k) => solids.reduce((best, solid) => pick(best, solid[side][k]), solids[0][side][k]));
  const low = reach(Math.min, 'low'), high = reach(Math.max, 'high'), air = airAround(solids, low, high), { start, size, step, nx, ny, nz, cells } = air;
  const count = FIELDS.map((most, i) => Math.min(most, Math.ceil((high[2 * i] - low[2 * i]) / size - TINY)));
  // For each field and height: area, and area times x and z.
  const fields = Array.from({ length: count[0] * count[1] }, () => [0, 1, 2].map(() => new Float64Array(ny + 1)));
  const basins = new Map(), area = (size / RAYS) ** 2;
  for (let i = 0; i < nx; i++) for (let k = 0; k < nz; k++) {
    const cell = cells[i * nz + k];
    if (!cell.solids.length && cell.free.every(({ wet }) => wet === -Infinity)) continue;
    for (let a = 0; a < RAYS; a++) for (let b = 0; b < RAYS; b++) {
      const x = start[0] + (i + (a + 0.5) / RAYS) * size, z = start[2] + (k + (b + 0.5) / RAYS) * size;
      const [u, v] = [x, z].map((at, n) => Math.min(count[n] - 1, Math.max(0, Math.floor(((at - low[2 * n]) / (high[2 * n] - low[2 * n])) * count[n])))), sums = fields[u * count[1] + v];
      for (const [from, to, wet] of takenAt(x, z, cell)) {
        if (Number.isFinite(wet) && wet !== null) basins.set(wet, (basins.get(wet) ?? 0) + (to - from) * area);
        const first = (from - start[1]) / step, last = (to - start[1]) / step;
        for (let j = Math.floor(first); j < last; j++) {
          const share = (Math.min(last, j + 1) - Math.max(first, j)) * area;
          sums[0][j] += share; sums[1][j] += share * x; sums[2][j] += share * z;
        }
      }
    }
  }
  const columns = fields.flatMap((sums) => {
    const volume = [0], across = sums[0].reduce((most, each) => Math.max(most, each), 0);
    sums[0].forEach((each, j) => volume.push(volume[j] + each * step));
    return corners(volume, EXACT * across).slice(1).flatMap((to, i, all) => {
      const from = i ? all[i - 1] : 0, [whole, x, z] = sums.map((each) => each.subarray(from, to).reduce((sum, one) => sum + one, 0));
      // Under 1 mm2 it pushes less than a gram, and the text would round it to nothing.
      return whole > (to - from) * 1e-6 ? [{ bottom: [x / whole, start[1] + from * step, z / whole], height: (to - from) * step, area: whole / (to - from) }] : [];
    });
  });
  const wanted = mass / SEA, most = pushed(columns, Infinity);
  if (most < wanted) read.wrong(`it sinks: it weighs ${mass.toFixed(0)} kg, and the sea that it can push aside only ${(most * SEA).toFixed(0)} kg. Make it lighter or roomier, close its gaps, or leave \`floats\` out`);
  let [under, over] = [low[1], start[1] + (ny + 1) * step];
  for (let i = 0; i < 50; i++) { const y = (under + over) / 2; if (pushed(columns, y) < wanted) under = y; else over = y; }
  const entries = [...basins].filter(([, held]) => held > PUDDLE * wanted).map(([wet]) => wet);
  const entry = entries.length ? Math.min(...entries) : null;
  return { columns, slices: { bow: low[2], stern: high[2], count: FIELDS[1] }, level: over, entry, mask: entry === null ? null : dryInside(air, entry) };
}
