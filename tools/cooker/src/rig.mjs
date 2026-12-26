// The rig of a small brig under easy sail. Proportions follow Steel (1794) as quoted by model builders: main yard 8/9 of
// the main lower mast, fore yard 7/8 of that, topsail yards 5/7 and topgallant yards 3/5 of the yard below. Heights of
// the masts are ours, on the modest side for her length. Bow -Z, starboard +X.
import { X, Y, Z, add, between, cross, restart, unit } from './detail.mjs';
import { drawSail, settle } from './sails.mjs';

const minus = (a, b) => add(a, b, -1), size = (v) => Math.hypot(...v), lerp = (a, b, t) => add(a, minus(b, a), t);
const DEGREES = Math.PI / 180;
/** Where the wind she feels comes from, in degrees from the bow to starboard. The decision scene gives about 130. */
export const WIND_FROM = 130;
const SPAR = 'surface:spar/mast', BLACK = 'surface:tarred', TARRED = 'surface:rope/tarred', HEMP = 'surface:rope';

/** `head`s are where each part of the mast ends. The masts stand where the plain ship has them, for collisions. */
/** `shrouds`: how far aft of the mast each one meets the side. They keep clear of the gun ports, whose lids open below the channels. */
const MASTS = {
  fore: { z: -7, r: 0.19, shrouds: [0.05, 0.45, 0.85, 2.05, 2.45], heads: [10.4, 15.8, 20.4], foot: 1.4, yards: [[9.1, 10.7], [14.3, 7.6], [18.4, 4.6]] },
  main: { z: 3.5, r: 0.21, shrouds: [-0.1, 0.25, 1.6, 1.95, 2.3], heads: [11.3, 17.3, 22.2], foot: 1.4, yards: [[10.0, 12.2], [15.7, 8.7], [20.0, 5.2]] },
};
const DOUBLING = 1.3;
const BOWSPRIT = { heel: [0, 2.35, -12.6], cap: [0, 5.0, -19.2], boom: [0, 6.6, -23.3] };

/** Standing lines hold the masts, running lines move sails, small ones are ratlines. Metres of radius at each level: thinner
 *  than about a third of a pixel, a line breaks into dots, so it gets stouter with distance or is left out. */
const RADIUS = { heavy: [0.026, 0.032, 0.045], standing: [0.019, 0.026, 0.04], running: [0.011, 0.02, 0], small: [0.008, 0.014, 0] };

function line(m, kind, from, to, { sag = 0, tarred = kind !== 'running' } = {}) {
  const r = RADIUS[kind][m.level];
  if (!r) return;
  const n = sag ? (kind === 'small' ? 2 : [6, 4, 2][m.level]) : 1, points = Array.from({ length: n + 1 }, (_, i) => add(lerp(from, to, i / n), Y, -sag * 4 * (i / n) * (1 - i / n)));
  m.drawn?.lines.push({ kind, points });
  m.tube(tarred ? TARRED : HEMP, points, r, { sides: m.level || kind === 'small' ? 3 : kind === 'heavy' ? 5 : 4, look: 0.47 });
}
function block(m, at, r = 0.07, along = Y) {
  if (m.level < 2) m.lathe(SPAR, add(at, along, -r * 1.2), along, [[0, 0.0001], [r * 0.4, r * 0.62], [r * 1.2, r * 0.82], [r * 2, r * 0.62], [r * 2.4, 0.0001]], { sides: m.level ? 12 : 9, wear: 0.6 });
}
/** A tapering spar with pointed ends, thickest in the middle or, with `heel`, at its start. */
function spar(m, material, from, to, r, { heel = false, sides = 16 } = {}) {
  const l = size(minus(to, from)), shape = heel ? [[0, 0.0001], [0, r], [l * 0.4, r * 0.95], [l * 0.8, r * 0.75], [l, r * 0.6], [l, 0.0001]]
    : [[0, 0.0001], [0, r * 0.45], [l * 0.12, r * 0.62], [l * 0.3, r * 0.9], [l * 0.5, r], [l * 0.7, r * 0.9], [l * 0.88, r * 0.62], [l, r * 0.45], [l, 0.0001]];
  // No simplifying: a spar has few steps already.
  m.lathe(material, from, minus(to, from), shape, { sides, wear: 0.4, look: 0.5 });
}

/** The middle of the pin rail at a mast, on the side without a sail that reaches down there. */
const pinsAt = (m, name) => { const z = MASTS[name].z + (name === 'main' ? -0.62 : 0.62); return [0, m.ship.deck(0, z) + 0.92, z]; };

function mast(m, name) {
  const { z, r, heads, foot } = MASTS[name], ahead = [0, 0, -1];
  restart(`mast ${name}`);
  m.lathe(SPAR, [0, foot, z], Y, [[0, r * 1.05], [4, r], [heads[0] - foot - DOUBLING, r * 0.86], [heads[0] - foot, r * 0.7], [heads[0] - foot, 0.0001]], { sides: 24, look: 0.5 });
  const step = r * 1.5;
  spar(m, SPAR, [0, heads[0] - DOUBLING, z - step], [0, heads[1], z - step], r * 0.62, { heel: true, sides: 18 });
  spar(m, SPAR, [0, heads[1] - DOUBLING * 0.7, z - step * 1.75], [0, heads[2], z - step * 1.75], r * 0.4, { heel: true, sides: 14 });
  if (m.level < 2) {
    // Bands, the cap, the coat where she goes through the deck, and the truck on top.
    for (let y = 3; y < heads[0] - DOUBLING; y += 1.5) m.lathe('surface:iron', [0, y, z], Y, [[0, r * 1.0], [0, r * 1.06], [0.07, r * 1.05], [0.07, r * 1.0]], { sides: 24, wear: 0.4 });
    m.lathe('surface:painted/lime', [0, m.ship.deck(0, z) - 0.02, z], Y, [[0, r * 1.9], [0.12, r * 1.75], [0.24, r * 1.15], [0.24, r]], { sides: 20, look: 0.4 });
    for (const [y, back, w] of [[heads[0], step, r * 2.4], [heads[1], step * 1.4, r * 1.6]]) m.board(BLACK, [0, y, z - back * 1.4], [0, y, z + r * 0.9], X, Y, w, 0.14, { round: 0.015, wear: 0.6 });
    m.lathe('surface:painted/ochre', [0, heads[2], z - step * 1.75], Y, [[0, 0.06], [0.02, 0.1], [0.05, 0.1], [0.08, 0.0001]], { sides: 12 });
  }
  // A rail with pins at the mast, where the ropes from aloft are made fast, and their coils.
  const [pin, wide] = [pinsAt(m, name), 0.62];
  for (const side of [1, -1]) m.board('surface:spar', [side * wide, m.ship.deck(wide, pin[2]) - 0.05, pin[2]], [side * wide, pin[1] + 0.16, pin[2]], X, Z, 0.11, 0.11, { round: 0.015, wear: 1 });
  m.board('surface:spar', [-wide - 0.09, pin[1], pin[2]], [wide + 0.09, pin[1], pin[2]], Z, Y, 0.13, 0.07, { round: 0.012, wear: 1, handled: 0.4 });
  if (m.level < 2) for (let k = 0; k < 7; k++) {
    const x = (k - 3) * 0.15, at = [x, pin[1], pin[2]];
    restart(`pin ${name} ${k}`);
    m.lathe('surface:spar', add(at, Y, -0.17), Y, [[0, 0.0001], [0.01, 0.012], [0.2, 0.013], [0.21, 0.02], [0.32, 0.016], [0.34, 0.0001]], { sides: 8, wear: 0.9 });
    if (k % 2) continue;
    const drop = between(0.42, 0.58), full = between(0.07, 0.1);
    for (let c = 0; c < 3; c++) m.tube(HEMP, Array.from({ length: 11 }, (_, i) => { const t = (i / 10) * Math.PI * 2; return [x + Math.sin(t) * full * (1 - 0.25 * c), pin[1] + 0.06 - ((1 - Math.cos(t)) / 2) * (drop - 0.05 * c), pin[2] + 0.085 + 0.018 * c]; }), 0.012, { sides: m.level ? 3 : 5, look: 0.47 });
  }
  // The top: a planked half-round platform on its cross-trees.
  const y = heads[0] - DOUBLING, half = name === 'main' ? 1.15 : 1.0;
  for (let k = 0; k < 9; k++) {
    const x = (k - 4) * (half / 4.5), front = 0.95 * Math.sqrt(Math.max(0.1, 1 - (x / half) ** 2));
    if (Math.abs(x) < r * 1.2) { m.board('surface:deck', [x, y, z - front], [x, y, z - step - r], X, Y, half / 4.7, 0.045); m.board('surface:deck', [x, y, z + r * 1.1], [x, y, z + 0.75], X, Y, half / 4.7, 0.045); } else m.board('surface:deck', [x, y, z - front], [x, y, z + 0.75], X, Y, half / 4.7, 0.045);
  }
  for (const dz of [-0.45, 0.45]) m.board(BLACK, [-half, y - 0.08, z + dz], [half, y - 0.08, z + dz], Z, Y, 0.11, 0.1);
  for (const x of [-r * 1.2, r * 1.2]) m.board(BLACK, [x, y - 0.19, z - 0.8], [x, y - 0.19, z + 0.75], X, Y, 0.1, 0.14);
  const cross2 = heads[1] - DOUBLING * 0.7;
  for (const dz of [-0.25, 0.3]) m.board(BLACK, [-0.55, cross2, z - step + dz], [0.55, cross2, z - step + dz], add([0, 0, 0], ahead, -1), Y, 0.07, 0.06);

  // Shrouds with ratlines, on channels outside the rail.
  const { shrouds } = MASTS[name], count = shrouds.length, last = shrouds.at(-1);
  for (const side of [1, -1]) {
    const footAt = (k) => { const at = m.ship.rail(z + shrouds[k], side); return add(add(at.p, at.out, 0.34), Y, -0.04); };
    const headAt = (k) => [side * r * 0.9, heads[0] - DOUBLING + 0.12 + k * 0.03, z - 0.05 + k * 0.05];
    for (let k = 0; k < count; k++) {
      restart(`shroud ${name} ${side} ${k}`);
      const low = footAt(k), high = headAt(k), dir = unit(minus(high, low)), eye = add(low, dir, 0.52);
      line(m, 'heavy', eye, high);
      if (m.level < 2) {
        for (const q of [0.06, 0.52]) m.lathe(BLACK, add(add(low, dir, q), [side, 0, 0], -0.035), [side, 0, 0], [[0, 0.0001], [0, 0.05], [0.015, 0.075], [0.055, 0.075], [0.07, 0.05], [0.07, 0.0001]], { sides: 14 });
        if (m.level === 0) for (const q of [-0.03, 0, 0.03]) m.tube(HEMP, [add(add(low, dir, 0.08), Z, q), add(add(low, dir, 0.5), Z, q)], 0.009, { sides: 3 });
        const bolted = m.ship.skin(low[2], low[1] - 0.95, side); m.board('surface:iron', add(low, Y, 0.02), add(bolted.p, bolted.out, 0.012), Z, bolted.out, 0.05, 0.014);
      }
    }
    const channel = [0, 1].map((k) => { const at = m.ship.rail(z + (k ? last + 0.18 : shrouds[0] - 0.18), side); return { at: add(add(at.p, at.out, 0.2), Y, -0.06), out: at.out }; });
    m.board(BLACK, channel[0].at, channel[1].at, channel[0].out, Y, 0.38, 0.07, { round: 0.012, wear: 0.8 });
    if (m.level < 2) for (let y2 = 3.3; y2 < heads[0] - DOUBLING - 0.5; y2 += 0.38) {
      restart(`rat ${name} ${side} ${y2.toFixed(1)}`);
      const row = Array.from({ length: count }, (_, k) => { const [a, b] = [footAt(k), headAt(k)]; return lerp(a, b, (y2 - a[1]) / (b[1] - a[1])); });
      if (m.level) line(m, 'small', row[0], row.at(-1));
      else for (let k = 0; k + 1 < count; k++) line(m, 'small', row[k], row[k + 1], { sag: 0.015 });
    }
    // Topmast shrouds from the edge of the top, and backstays down to the side.
    const rim = (k) => [side * half * 0.93, heads[0] - DOUBLING + 0.05, z - 0.3 + k * 0.42], upper = [side * r * 0.5, cross2, z - step];
    for (let k = 0; k < 3; k++) line(m, 'standing', rim(k), upper);
    if (m.level < 2) for (let q = 0.08; q < 0.86; q += 0.085) line(m, 'small', lerp(rim(0), upper, q), lerp(rim(2), upper, q));
    for (const [k, high] of [[0, heads[1] - 0.6], [1, heads[2] - 0.7]]) { const at = m.ship.rail(z + last + 0.25 + k * 0.35, side); line(m, 'standing', add(at.p, at.out, 0.12), [side * 0.08, high, z - step * (1 + 0.75 * k)]); }
  }
}

/** Which way the yards point, starboard arm first, and what is ahead of them. Upper yards are braced a little less. */
const braced = (extra = 0) => { const a = (Math.min(90, 38 + (WIND_FROM - 67) * 0.52) + extra) * DEGREES, arm = [Math.sin(a), 0, -Math.cos(a)]; return { arm, ahead: cross(Y, arm) }; };

/** The fore braces end short of the main sails: at the main mast below its yard, and at blocks on the stays in front of them. */
const foreBraces = (side) => {
  const { fore, main } = MASTS, mainStay = [[0, main.heads[0] - 0.9, main.z], [0, 2.0, fore.z + 0.6]], topmastStay = [[0, main.heads[1] - 0.8, main.z - main.r * 1.5], [0, fore.heads[0] - 0.3, fore.z + 0.3]];
  return [[side * 0.15, 8.5, main.z - 0.2], add(lerp(...mainStay, 0.22), X, side * 0.05), add(lerp(...topmastStay, 0.42), X, side * 0.05)];
};

function yards(m, name) {
  const { z, r, heads, yards: list } = MASTS[name], found = list.map(([y, long], k) => {
    const { arm, ahead } = braced(k * 3), middle = add([0, y, z - r * 1.5 * [0, 1, 1.75][k]], ahead, r * [2.0, 1.4, 1.0][k]), thick = long / 88;
    restart(`yard ${name} ${k}`);
    spar(m, BLACK, add(middle, arm, long / 2), add(middle, arm, -long / 2), thick, { sides: 14 });
    // Lifts, the foot-rope men stand on, and the braces that turn her.
    for (const side of [1, -1]) {
      const tip = add(middle, arm, side * long * 0.47);
      line(m, k ? 'running' : 'standing', tip, [side * 0.06, Math.min(heads[k] + 0.1, y + long * 0.3), z - r * 1.5 * [0, 1, 1.75][k]]);
      if (m.level < 2) { line(m, 'running', add(add(middle, arm, side * 0.3), Y, -0.1), tip, { sag: 0.55 }); if (m.level === 0) for (const q of [0.35, 0.65]) line(m, 'small', add(middle, arm, side * long * 0.47 * q), add(add(middle, arm, side * long * 0.47 * q), Y, -0.1 - 2.2 * q * (1 - q)), {}); }
      const other = MASTS[name === 'fore' ? 'main' : 'fore'], lead = name === 'fore' ? foreBraces(side)[k] : [side * 0.15, y - 1.0, other.z + 0.2];
      line(m, 'running', tip, lead, { sag: 0.25 }); block(m, add(tip, unit(minus(lead, tip)), 0.12), 0.06, unit(minus(lead, tip)));
    }
    return { middle, arm, ahead, long, thick, y };
  });
  return found;
}

function squareSail(m, name, head, foot, wind, { reefs, roach, drop = 0, hang = 0.93 }) {
  const under = (yard, q, down) => add(add(yard.middle, yard.arm, q * yard.long * 0.5), Y, -down);
  const corners = [under(head, 0.88, head.thick), under(head, -0.88, head.thick), foot.clews ? foot.clews[1] : under(foot, -hang, -foot.thick - 0.1), foot.clews ? foot.clews[0] : under(foot, hang, -foot.thick - 0.1)];
  if (drop) corners[2][1] += drop;
  const shape = m.settled(name, () => settle(corners, wind, { held: (u, v) => v === 0, roach, slack: [1.075, 1.035] }));
  const [wide, high] = [size(minus(corners[2], corners[3])), size(minus(corners[3], corners[0]))];
  drawSail(m, name, shape, { wide, high, reefs });
  if (m.level < 2) for (let k = 0; k <= wide / 0.61; k++) { const p = shape((k * 0.61) / wide, 0); m.ring(add(p, Y, head.thick), head.arm, head.thick + 0.012, 0.007, HEMP, 8); }
  return { shape, corners, wide, high };
}

/** `m.drawn`, if there, collects every line and sail, to check that none goes through a sail. */
export function buildRig(m) {
  const blows = (WIND_FROM + 180) * DEGREES, wind = [Math.sin(blows), 0, -Math.cos(blows)], { fore, main } = MASTS;
  mast(m, 'fore'); mast(m, 'main');

  // Bowsprit, jib-boom and the stays that lead there.
  restart('bowsprit');
  spar(m, SPAR, BOWSPRIT.heel, BOWSPRIT.cap, 0.19, { heel: true, sides: 20 });
  const along = unit(minus(BOWSPRIT.cap, BOWSPRIT.heel));
  // Two posts and a beam hold her heel.
  const [, heelY, heelZ] = BOWSPRIT.heel, bitts = m.ship.deck(0.3, heelZ);
  for (const side of [1, -1]) m.board(BLACK, [side * 0.3, bitts - 0.05, heelZ + 0.05], [side * 0.3, heelY + 0.42, heelZ + 0.05], X, Z, 0.17, 0.2, { round: 0.02, wear: 0.9 });
  m.board(BLACK, [-0.52, heelY - 0.02, heelZ + 0.2], [0.52, heelY - 0.02, heelZ + 0.2], Y, Z, 0.2, 0.12, { round: 0.015, wear: 0.9 });
  spar(m, SPAR, add(add(BOWSPRIT.cap, along, -2.2), Y, 0.24), BOWSPRIT.boom, 0.095, { heel: true, sides: 14 });
  if (m.level < 2) m.board(BLACK, add(BOWSPRIT.cap, Y, -0.22), add(BOWSPRIT.cap, Y, 0.42), X, along, 0.36, 0.12, { round: 0.015 });
  if (m.level < 2) for (let k = 1; k < 4; k++) m.lathe(TARRED, add(BOWSPRIT.heel, along, 1.9 + k * 0.9), along, [[0, 0.17], [0, 0.205], [0.16, 0.2], [0.16, 0.16]], { sides: 14, look: 0.45 });
  const headOf = (mastOf, k, down) => [0, mastOf.heads[k] - down, mastOf.z - mastOf.r * 1.5 * [0, 1, 1.75][k] - 0.1];
  const tip = BOWSPRIT.boom, stay = { fore: [headOf(fore, 0, 0.9), add(BOWSPRIT.cap, along, -2.6)], topmast: [headOf(fore, 1, 0.8), add(BOWSPRIT.cap, along, -0.15)], jib: [headOf(fore, 1, 0.5), lerp(add(BOWSPRIT.cap, Y, 0.3), tip, 0.62)], gallant: [headOf(fore, 2, 0.6), tip] };
  line(m, 'heavy', ...stay.fore); line(m, 'heavy', ...stay.topmast); line(m, 'standing', ...stay.jib); line(m, 'standing', ...stay.gallant);
  const striker = add(BOWSPRIT.cap, [0, -1.9, -0.25]);
  if (m.level < 2) spar(m, BLACK, add(BOWSPRIT.cap, Y, -0.2), striker, 0.045, { heel: true, sides: 10 });
  line(m, 'standing', tip, striker); line(m, 'standing', striker, [0, 1.7, -16.0]); line(m, 'heavy', add(BOWSPRIT.cap, along, -0.3), [0, 0.5, -15.55]);
  for (const side of [1, -1]) { const at = m.ship.rail(-12.2, side); line(m, 'standing', add(BOWSPRIT.cap, along, -0.3), at.p); line(m, 'standing', tip, add(at.p, Y, 0.1)); }
  line(m, 'heavy', headOf(main, 0, 0.9), [0, m.ship.deck(0, fore.z + 0.75), fore.z + 0.75]);
  line(m, 'standing', headOf(main, 1, 0.8), [0, fore.heads[0] - 0.3, fore.z + 0.3]); line(m, 'standing', headOf(main, 2, 0.6), [0, fore.heads[1] - 0.4, fore.z]);

  const spars = { fore: yards(m, 'fore'), main: yards(m, 'main') };
  // The fore course reaches down to the deck: its weather corner is held forward, its lee corner is sheeted aft.
  const { arm, ahead } = spars.fore[0], low = [add(add([0, 3.7, fore.z], arm, 4.5), ahead, 0.5), add(add([0, 3.9, fore.z], arm, -4.5), ahead, 0.35)];
  const sails = [
    ['fore course', spars.fore[0], { clews: low }, { reefs: [0.16, 0.3], roach: 0.05 }],
    ['fore topsail', spars.fore[1], spars.fore[0], { reefs: [0.13, 0.26, 0.39], roach: 0.07 }],
    ['fore topgallant', spars.fore[2], spars.fore[1], { reefs: [], roach: 0.06 }],
    ['main topsail', spars.main[1], spars.main[0], { reefs: [0.13, 0.26, 0.39], roach: 0.07, hang: 0.86 }],
    ['main topgallant', spars.main[2], spars.main[1], { reefs: [], roach: 0.06 }],
  ];
  for (const [name, head, foot, options] of sails) {
    const { corners, shape } = squareSail(m, name, head, foot, wind, options), mastOf = name.startsWith('fore') ? fore : main;
    for (const [k, side] of [[3, 1], [2, -1]]) {
      const clew = corners[k];
      block(m, clew, 0.06);
      line(m, 'running', clew, add(head.middle, head.arm, side * head.long * 0.12), { sag: 0.1 }); // clewline, up behind the sail
      const at = m.ship.rail(name === 'fore course' ? mastOf.z + 4.5 : mastOf.z + 1, side);
      if (foot.clews) { line(m, 'running', clew, at.p, { sag: 0.12 }); const front = m.ship.rail(mastOf.z - 4, side); line(m, 'running', clew, front.p); } else line(m, 'running', add(add(foot.middle, foot.arm, side * 0.5), Y, -0.15), add(pinsAt(m, mastOf === fore ? 'fore' : 'main'), [side * (head === spars.fore[2] || head === spars.main[2] ? 0.3 : 0.45), 0.05, 0]));
    }
    if (m.level === 0) for (const u of [0.3, 0.7]) line(m, 'small', shape(u, 1), shape(u, 0.02), {}); // buntlines
  }

  // The boom mainsail behind the main mast, eased to leeward as far as the backstays let it.
  restart('boom');
  const ease = Math.max(10, Math.min(27, (WIND_FROM - 50) * 0.5)) * DEGREES, swing = (l, y, turn) => [-Math.sin(ease * turn) * l, y, main.z + 0.3 + Math.cos(ease * turn) * l];
  const boom = [swing(0, 3.35, 1), swing(11.2, 3.75, 1)], gaff = [swing(0, 8.3, 1.12), swing(6.0, 11.4, 1.12)];
  spar(m, SPAR, ...boom, 0.13, { sides: 16 }); spar(m, SPAR, ...gaff, 0.085, { sides: 14 });
  const corners = [add(gaff[0], Y, -0.12), add(lerp(...gaff, 0.95), Y, -0.1), add(lerp(...boom, 0.95), Y, 0.22), add(boom[0], Y, 0.3)];
  const shape = m.settled('mainsail', () => settle(corners, wind, { held: (u, v) => u === 0 || v === 0, roach: 0.02, slack: [1.045, 1.03] }));
  drawSail(m, 'mainsail', shape, { wide: 10, high: 6, reefs: [0.66, 0.82] });
  if (m.level === 0) for (let k = 1; k < 9; k++) m.ring([0, shape(0, k / 9)[1], main.z], Y, main.r * 1.35, 0.014, SPAR);
  line(m, 'running', lerp(...gaff, 0.9), [0, main.heads[0] - 0.2, main.z]); line(m, 'running', lerp(...gaff, 0.45), [0, main.heads[0] - 0.4, main.z]);
  const topping = [0, main.heads[0] - 0.6, main.z + 0.15]; line(m, 'running', boom[1], topping);
  const sheet = [-0.6, m.ship.deck(0.6, 14.2) + 0.1, 14.2]; for (const q of [0, 0.12]) line(m, 'running', add(lerp(...boom, 0.82), X, q), add(sheet, X, q)); block(m, lerp(...boom, 0.82), 0.09); block(m, sheet, 0.09);
  for (const side of [1, -1]) line(m, 'running', lerp(...gaff, 0.95), m.ship.rail(13.6, side).p, { sag: 0.3 }); // vangs

  // Headsails on their stays.
  // The jib is sheeted further out than the staysail behind it, so that they keep clear of each other.
  for (const [name, [high, low2], back, y, out, slack] of [['jib', stay.jib, 0.56, 4.4, 2.7, 1.05], ['fore topmast staysail', stay.topmast, 0.68, 3.9, 0.95, 1.02]]) {
    // The sail hangs just under its stay.
    const under = (t) => add(lerp(high, low2, t), Y, -0.06), top = under(0.1), tack = under(0.93), clew = [-out, y, lerp(tack, [0, 0, fore.z], back)[2]];
    const net = m.settled(name, () => settle([top, add(top, Y, -0.02), clew, tack], wind, { held: (u, v) => u === 0 || v === 0, roach: 0.03, slack: [slack, slack - 0.01] }));
    drawSail(m, name, net, { wide: size(minus(clew, tack)), high: size(minus(top, tack)) });
    for (const side of [1, -1]) line(m, 'running', clew, m.ship.rail(-9.5, side).p, { sag: side > 0 ? 0.5 : 0.05 });
    line(m, 'running', top, high);
  }

  // Flag halyard to the gaff's end and a long pennant at the main truck, streaming down the wind.
  if (m.level < 2) { line(m, 'running', lerp(...gaff, 0.98), [0.4, m.ship.deck(0.4, 14.4), 14.4], { sag: 0.15 }); }
  restart('pennant');
  const staff = [0, main.heads[2] + 0.05, main.z - main.r * 1.5 * 1.75], cloth = m.part('surface:canvas/red'), first = cloth.p.length / 3, n = [28, 14, 6][m.level], sideways = cross(wind, Y);
  for (const face of [1, -1]) for (let i = 0; i <= n; i++) {
    const t = i / n, wave = Math.sin(t * 13) * 0.16 * t, at = add(add(add(staff, wind, t * 4.2), sideways, wave), Y, -t * t * 0.7), tilt = unit(add(sideways, wind, -Math.cos(t * 13) * 0.5 * t)).map((c) => c * face);
    for (const e of [0.5, -0.5]) m.vertex(cloth, add(at, Y, e * 0.34 * (1 - t * 0.85)), tilt, [t * 15, e], [0.5, 0.5]);
  }
  for (const f of [0, 1]) for (let i = 0; i < n; i++) { const a = first + f * (n + 1) * 2 + i * 2; cloth.index.push(a, a + 1, a + 3, a, a + 3, a + 2); }
}
