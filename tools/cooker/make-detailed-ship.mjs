#!/usr/bin/env node
// Dresses the test ship: the same lines, collisions and floating, but built from planks, copper plates, guns and ropes.
// Three detail levels. One gun and the deck around it are finished for a close look. Bow -Z, starboard +X.
import { mkdirSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { Document } from '@gltf-transform/core';
import sharp from 'sharp';
import { lines, makeShip } from './make-ship.mjs';
import { Parts, X, Y, Z, add, addParts, between, buildFittings, buildGun, buildLid, cross, random, restart, unit } from './src/detail.mjs';
import { buildRig, spars } from './src/rig.mjs';
import { newIO } from './src/read.mjs';
import { lookOf, readSurface } from './src/surfaces.mjs';

const { STATIONS, ROWS, WALL, MAIN, LOWER, HATCH, LADDER, PORTS, PORT_ROWS, at, zAt, paintOf, deckHeight, deckEdge } = lines;
const MATERIAL = { copper: 'surface:copper', black: 'surface:tarred', ochre: 'surface:spar/side' };
const PLANK = 0.035, STEP = [2, 2, 2], BUTT = 7.2;
/** The openings are narrower than the holes in the plain hull, to suit the guns. Stations from the port's first. */
const OPENING = [0.35, 1.65];
/** The port that gets every bolt and rope. */
const FINE = { port: 32, side: 1 }, FINE_Z = zAt(FINE.port + 1);
const GUN_SCALE = 0.46;

const mirror = (v, side) => [v[0] * side, v[1], v[2]];
const minus = (a, b) => add(a, b, -1), size = (v) => Math.hypot(...v), middle = (a, b) => add(a, minus(b, a), 0.5);

/** Where a strake is at station `u`: its middle on the surface, its width, up along it and out of it. */
function strake(u, j, side, inwards = 0) {
  const low = at(u, j, inwards), high = at(u, j + 1, inwards), up = unit(minus(high, low)), v = Math.min(STATIONS - 0.05, Math.max(0.05, u));
  const along = minus(at(v + 0.05, j + 0.5, inwards), at(v - 0.05, j + 0.5, inwards)), out = unit(cross(along, up));
  const outward = out[0] < 0 ? out.map((c) => -c) : out;
  return { p: mirror(middle(low, high), side), up: mirror(up, side), out: mirror(outward, side), width: size(minus(high, low)) };
}

/** Stretches of a row between ports and changes of paint, as [from, to, paint, starts at a port, ends at one]. */
function stretches(j) {
  const found = [], isOpen = (i) => PORT_ROWS.includes(j) && PORTS.some((p) => i === p || i === p + 1);
  for (let i = 0; i < STATIONS; i++) {
    if (isOpen(i)) continue;
    const paint = paintOf((at(i, j)[1] + at(i + 1, j + 1)[1]) / 2, j), last = found.at(-1);
    if (last && last[1] === i && last[2] === paint) last[1] = i + 1; else found.push([i, i + 1, paint]);
  }
  return found.map(([a, b, paint]) => [isOpen(a - 1) ? a - 2 + OPENING[1] : a, isOpen(b) ? b + OPENING[0] : b, paint]);
}

/** Cuts a stretch where one plank ends and the next begins, somewhere else in every row. */
function cuts(from, to, length, row) {
  const list = [from];
  for (let u = -length + ((row * 0.37) % 1) * length; u < to - 0.6; u += length) if (u > from + 0.6) list.push(u);
  return [...list, to];
}

const between2 = (a, b, step) => { const n = Math.max(1, Math.ceil((b - a) / step)); return Array.from({ length: n + 1 }, (_, i) => a + ((b - a) * i) / n); };
const near = (z, reach) => Math.abs(z - FINE_Z) < reach;

function planking(m, side) {
  const { level } = m;
  for (let j = 0; j < ROWS; j++) for (const [from, to, paint] of stretches(j)) {
    const copper = paint === 'copper', wale = (j === 18 || j === 15) && !copper ? 0.075 : j === 22 ? 0.02 : 0, list = level && copper ? [from, to] : cuts(from, to, copper ? 2.4 : BUTT, copper ? j * 1.35 : j);
    for (let k = 0; k + 1 < list.length; k++) {
      restart(`side ${side} ${j} ${list[k].toFixed(2)}`);
      const gap = level === 2 ? 0 : copper ? -0.012 : level ? 0.014 : 0.006, shift = between(-0.0012, 0.0012), end = copper || level === 2 ? 0 : 0.003;
      const place = (u) => {
        const { p, up, out, width } = strake(u, j, side);
        // Each copper plate lies over the one below it, so its lower edge stands out.
        const tilted = copper && !level ? unit(add(out, up, -0.018)) : out;
        return { p: add(p, out, copper ? 0.003 + (k % 2) * 0.0015 : wale + shift - PLANK / 2), side: unit(cross(tilted, cross(up, tilted))), up: tilted, width: width - gap };
      };
      const frames = between2(list[k] + end, list[k + 1] - end + (copper ? 0.03 : 0), copper && !level ? 1.2 : STEP[level]).map((u) => place(Math.min(STATIONS, u)));
      m.sweep(MATERIAL[paint], frames, copper ? 0.003 : PLANK, copper ? { laid: true, sheet: true, wear: 0.6 } : { laid: true, round: 0.005, wear: wale ? 0.9 : 0.7 });
      if (level) continue;
      if (copper && side === FINE.side && near(zAt(list[k]), 2.5) && at(list[k], j)[1] > -0.6) {
        for (let u = list[k] + 0.1; u < list[k + 1]; u += 0.2) { const f = place(u); m.lathe('surface:copper', add(add(f.p, f.side, (f.width / 2 - 0.018) * Math.sign(f.side[1])), f.up, 0.0015), f.up, [[0, 0.0055], [0.002, 0.0001]], { sides: 5, look: 0.85 }); }
        for (const q of [-0.3, 0, 0.3]) { const f = place(list[k] + 0.04); m.lathe('surface:copper', add(add(f.p, f.side, f.width * q), f.up, 0.0015), f.up, [[0, 0.0055], [0.002, 0.0001]], { sides: 5, look: 0.85 }); }
      } else if (!copper && near(zAt(list[k]), 9)) {
        for (let u = Math.ceil(list[k] + 0.3); u < list[k + 1] - 0.2; u++) for (const q of [-0.27, 0.27]) { const f = place(u + q * 0.3); if (near(f.p[2], 5)) m.bolt(add(add(f.p, f.side, f.width * q), f.up, PLANK / 2), f.up, 0.009, MATERIAL[paint]); }
      }
    }
  }
  // The inside above the deck.
  for (let j = 19; j < ROWS; j++) for (const [from, to] of stretches(j)) {
    const list = cuts(Math.max(from, 2), Math.min(to, STATIONS - 0.6), BUTT, j + 2);
    for (let k = 0; k + 1 < list.length; k++) {
      restart(`inside ${side} ${j} ${list[k].toFixed(2)}`);
      const frames = between2(list[k] + 0.003, list[k + 1] - 0.003, STEP[level]).map((u) => { const { p, up, out, width } = strake(u, j, side, WALL); return { p: add(p, out, -PLANK / 2), side: up, up: out.map((c) => -c), width: width - 0.004 }; });
      m.sweep('surface:painted/red', frames, PLANK, { laid: true, round: 0.005, wear: 0.8 });
    }
  }
  // The rail, smooth from hands and ropes, and the waterway at the deck's edge.
  const flat = (u) => { const [a, b] = [at(Math.max(0, u - 0.05), ROWS), at(Math.min(STATIONS, u + 0.05), ROWS)]; return mirror(unit([b[2] - a[2], 0, a[0] - b[0]]), side); };
  for (const [name, material, width, thick, place, options] of [
    ['rail', 'surface:spar', 0.36, 0.06, (u) => add(add(mirror(at(u, ROWS), side), flat(u), -WALL / 2), Y, 0.03), { round: 0.02, wear: 0.9, handled: 0.35 }],
    ['waterway', 'surface:painted/ochre', 0.13, 0.09, (u) => { const x = deckEdge(MAIN, u) - 0.09; return [side * x, deckHeight(MAIN, u, x) + 0.03, zAt(u)]; }, { round: 0.02, wear: 0.9 }],
    // The timber along her sides that the deck lies on. Without it, light finds its way between the two.
    ['shelf', 'surface:spar', 0.16, 0.18, (u) => { const x = Math.max(deckEdge(MAIN, u) - 0.11, 0.02); return [side * x, deckHeight(MAIN, u, x) - 0.13, zAt(u)]; }, { round: 0.02, wear: 0.4 }],
  ]) {
    const list = level === 2 ? [0.5, STATIONS] : cuts({ rail: 0.3, shelf: 0.5 }[name] ?? 2, STATIONS - (name === 'rail' ? 0 : 0.6), 11, 1);
    for (let k = 0; k + 1 < list.length; k++) {
      restart(`${name} ${side} ${k}`);
      m.sweep(material, between2(list[k] + 0.003, list[k + 1] - 0.003, STEP[level]).map((u) => ({ p: place(u), side: flat(u), up: Y, width })), thick, options);
    }
  }
}

function ends(m) {
  for (let j = 0; j < ROWS; j++) {
    const [a, b] = [at(STATIONS, j), at(STATIONS, j + 1)], y = (a[1] + b[1]) / 2, w = (a[0] + b[0]) / 2;
    restart(`stern ${j}`);
    if (w > 0.1) m.board(MATERIAL[paintOf(a[1], j)], [-w, y, a[2] - 0.002], [w, y, a[2] - 0.002], Y, Z, b[1] - a[1] - 0.004, 0.03, { round: 0.004 });
  }
  // The deck ends a little before both ends of the ship. Boards close what is left.
  for (const [from, to] of [[0.1, 2.05], [STATIONS - 1.05, STATIONS - 0.1]]) for (let u = from; u < to - 1e-6; u += (to - from) / 4) {
    const middle = u + (to - from) / 8, w = deckEdge(MAIN, middle) + 0.03, y = deckHeight(MAIN, middle, 0) - 0.05;
    restart(`end ${u.toFixed(2)}`);
    if (w > 0.03) m.board('surface:spar', [-w, y, zAt(middle)], [w, y, zAt(middle)], Z, Y, (zAt(to) - zAt(from)) / 4, 0.06, { round: 0.004 });
  }
  // Inside, a post closes her sides at the bow, where they are still a hand apart.
  restart('inner stem');
  m.board('surface:painted/below', [0, at(0, 0)[1], zAt(0) + 0.06], [0, deckHeight(MAIN, 0, 0) - 0.05, zAt(0) + 0.06], X, Z, 0.3, 0.05, { round: 0.004 });
  restart('stem');
  m.sweep('surface:tarred', between2(0, ROWS + 0.6, 2).map((j) => ({ p: [0, at(0, j)[1], zAt(0) - 0.05], side: X, up: [0, 0, -1], width: 0.16 })), 0.14, { round: 0.02, wear: 0.8 });
}

function deck(m) {
  const { level } = m, WIDE = HATCH.x / 4;
  for (const side of [-1, 1]) for (let row = 0; row < 24; row++) {
    const x = (row + 0.5) * WIDE, fits = (u) => deckEdge(MAIN, u) > x - WIDE * 0.4;
    let [from, to] = [2, STATIONS - 1];
    while (from < to && !fits(from)) from += 0.5;
    while (to > from && !fits(to)) to -= 0.5;
    if (to - from < 1) continue;
    const hatch = HATCH.z.map((z) => ((z - zAt(0)) / (zAt(STATIONS) - zAt(0))) * STATIONS);
    for (const [a, b] of x < HATCH.x ? [[from, hatch[0]], [hatch[1], to]] : [[from, to]]) {
      const list = cuts(a, b, BUTT, row * 1.7 + (side > 0 ? 1 : 0));
      for (let k = 0; k + 1 < list.length; k++) {
        restart(`deck ${side} ${row} ${k} ${a.toFixed(1)}`);
        const shift = between(-0.001, 0.0005), tilt = unit([side, -0.0088 * x, 0]), up = unit([0.0088 * x * side, 1, 0]);
        const place = (u) => ({ p: [side * x, deckHeight(MAIN, u, x) + shift - 0.02, zAt(u)], side: tilt, up, width: WIDE - 0.007 });
        m.sweep('surface:deck', between2(list[k] + 0.007, list[k + 1] - 0.007, [8, 8, 12][level]).map(place), 0.04, { laid: true, round: 0.004, wear: 0.35 });
        if (level === 0 && side > 0) for (let u = Math.ceil(list[k] + 0.3); u < list[k + 1] - 0.2; u += 1.4) if (near(zAt(u), 3.5)) for (const q of [-0.28, 0.28]) {
          const f = place(u);
          m.lathe('surface:deck', add([f.p[0] + q * WIDE, f.p[1] + 0.0165, f.p[2]], Z, between(-0.02, 0.02)), up, [[0, 0.011], [0.0045, 0.0108], [0.005, 0.0001]], { sides: 6, look: 0.3 + 0.2 * random() });
        }
      }
    }
  }
}

function ports(m) {
  // Away from the finished one, guns never need more than the second level.
  const simple = Object.assign(new Parts(m.library, Math.max(1, m.level)), { parts: m.parts, far: m.far });
  for (const i of PORTS) for (const side of [-1, 1]) {
    const fine = i === FINE.port && side === FINE.side, own = fine ? m : simple, u = i + 1;
    const corner = (v, j) => mirror(at(v, j), side), [a, b] = OPENING.map((v) => i + v), [low, high] = [PORT_ROWS[0], PORT_ROWS[1] + 1];
    const face = strake(u, low + 0.5, side), out = unit([face.out[0], 0, face.out[2]]), inside = (p) => add(p, out, -WALL / 2);
    restart(`port ${i} ${side}`);
    for (const j of [low, high]) own.board('surface:painted/red', inside(corner(a, j)), inside(corner(b, j)), out, Y, WALL + 0.05, 0.045, { round: 0.008, wear: 1, handled: j === low ? 0.5 : 0 });
    for (const v of [a, b]) own.board('surface:painted/red', inside(corner(v, low)), inside(corner(v, high)), out, unit(minus(corner(b, low), corner(a, low))), WALL + 0.05, 0.045, { round: 0.008, wear: 1 });
    const [foot, head] = [corner(u, low), corner(u, high)], wide = size(minus(corner(b, low), corner(a, low)));
    own.at(add(add(head, out, 0.02), Y, 0.03), out, 1, () => buildLid(own, wide, head[1] - foot[1]));

    const inner = mirror(at(u, low + 1, WALL), side), x = Math.abs(inner[0]) - 0.5, origin = add([inner[0], deckHeight(MAIN, u, x), inner[2]], out, -PLANK + 0.11 * GUN_SCALE);
    restart(`gun ${i} ${side}`);
    own.at(origin, out, GUN_SCALE, () => {
      buildGun(own, { out: 0.4, fine: fine && m.level === 0 });
      if (!fine) return;
      const ahead = cross(out, Y), to = minus([0, 13, 3.5], origin), dot = (p, q) => p[0] * q[0] + p[1] * q[1] + p[2] * q[2];
      buildFittings(own, [dot(to, out), dot(to, Y), dot(to, ahead)].map((c) => c / GUN_SCALE));
    });
  }
}

/** A point on the rail's top at `z`, and the way outboard there. */
function rail(z, side) {
  const u = Math.max(0.05, Math.min(STATIONS - 0.05, ((z - zAt(0)) / (zAt(STATIONS) - zAt(0))) * STATIONS)), [a, b] = [at(u - 0.05, ROWS), at(u + 0.05, ROWS)];
  return { p: add(mirror(at(u, ROWS), side), Y, 0.06), out: mirror(unit([b[2] - a[2], 0, a[0] - b[0]]), side) };
}

/** The planks' outer face at height `y`, and the way outboard there. */
function skin(z, y, side) {
  const u = Math.max(0.05, Math.min(STATIONS - 0.05, ((z - zAt(0)) / (zAt(STATIONS) - zAt(0))) * STATIONS));
  let j = 0;
  while (j < ROWS - 1 && at(u, j + 1)[1] < y) j++;
  const [low, high] = [at(u, j), at(u, j + 1)], t = (y - low[1]) / (high[1] - low[1]), { out } = strake(u, j, side);
  return { p: mirror(add(low, minus(high, low), t), side), out };
}

/** A line through points, as a bent timber lying flat or on edge. */
function timber(m, material, points, up, width, thick, options) {
  m.sweep(material, points.map((p, i) => {
    const along = unit(minus(points[Math.min(points.length - 1, i + 1)], points[Math.max(0, i - 1)])), side = unit(cross(up, along));
    return { p, side, up: unit(cross(along, side)), width };
  }), thick, options);
}

/** Cutwater, figure scroll, head rails, catheads with anchors, and the open rail over the forecastle. */
function head(m) {
  restart('head');
  // The knee of the head, in convex pieces, [z, y].
  const knee = [[[-15.05, -2.0], [-15.3, -1.2], [-15.45, 0.1], [-15.05, 0.1]], [[-15.05, 0.1], [-15.45, 0.1], [-15.95, 1.0], [-15.05, 1.0]], [[-15.05, 1.0], [-15.95, 1.0], [-16.75, 1.85], [-16.95, 2.25], [-15.05, 2.15]]];
  knee.forEach((piece, i) => m.slab(i ? 'surface:tarred' : 'surface:copper', [0, 0, 0], Z, Y, piece, [0.18, 0.17, 0.15][i], { round: 0.02 }));
  const curl = Array.from({ length: [22, 10, 5][m.level] }, (_, i) => { const t = i / [21, 9, 4][m.level], a = -0.6 + t * 8.5, r = 0.27 * (1 - t * 0.86); return [0, 2.4 + Math.sin(a) * r, -16.95 - Math.cos(a) * r + 0.1]; });
  m.tube('surface:painted/ochre', curl, (t) => 0.095 * (1 - t * 0.5), { sides: [8, 5, 3][m.level], look: 0.55 });
  for (const side of [1, -1]) {
    for (const [from, to, sag] of [[[side * 0.07, 2.2, -16.7], 3.4, 0.35], [[side * 0.07, 1.75, -16.4], 3.0, 0.3]]) {
      const end = rail(-15 + to - 0.6, side), n = [8, 4, 2][m.level], last = add(add(end.p, end.out, 0.04), Y, from[1] - 2.35);
      timber(m, 'surface:painted/ochre', Array.from({ length: n + 1 }, (_, i) => { const t = i / n; return add(add(from, minus(last, from), t), Y, -sag * 4 * t * (1 - t)); }), Y, 0.09, 0.12, { round: 0.02, wear: 0.8 });
    }
    // Cathead and anchor.
    const c = rail(-12.4, side), out = unit(add(c.out, [0, 0, -0.55])), tip = add(add(c.p, out, 1.15), Y, 0.28);
    m.board('surface:tarred', add(c.p, out, -0.8), tip, unit(cross(out, Y)), Y, 0.2, 0.2, { round: 0.02, wear: 0.9 });
    const ring = add(tip, Y, -0.75), foot = add(add(ring, Y, -1.55), Z, 0.55), way = unit(minus(foot, ring)), across = unit(cross(way, c.out));
    m.tube('surface:rope', [add(tip, Y, -0.1), ring], 0.02, { sides: 4, look: 0.47 });
    m.tube('surface:iron', [ring, foot], 0.055, { sides: [8, 5, 3][m.level] });
    const n = [10, 6, 4][m.level], arms = Array.from({ length: n + 1 }, (_, i) => { const a = ((i / n) * 2 - 1) * 1.05; return add(add(foot, across, Math.sin(a) * 0.72), way, (Math.cos(a) - 1) * 0.72); });
    m.tube('surface:iron', arms, 0.05, { sides: [8, 5, 3][m.level] });
    for (const end of [arms[1], arms.at(-2)]) m.board('surface:iron', add(end, way, -0.14), add(end, way, 0.06), c.out, across, 0.26, 0.03, { round: 0.005 });
    m.board('surface:tarred', add(add(ring, way, 0.16), c.out, -0.72), add(add(ring, way, 0.16), c.out, 0.72), across, way, 0.15, 0.15, { round: 0.02 });
  }
  openRail(m, -14.6, -9.4);
}

/** A light rail on short posts above the bulwark. She looks less like a box with her ends raised. */
function openRail(m, from, to) {
  const n = Math.round((to - from) / 0.65);
  for (const side of [1, -1]) {
    restart(`open rail ${from} ${side}`);
    const top = (q) => { const { p, out } = rail(from + ((to - from) * q) / n, side); return add(add(p, out, -0.12), Y, 0.4); };
    for (let q = 0; q <= n; q++) m.board('surface:spar', add(top(q), Y, -0.38), add(top(q), Y, -0.02), Z, X, 0.07, 0.07, { round: 0.01, wear: 0.8 });
    timber(m, 'surface:spar', Array.from({ length: n + 1 }, (_, q) => top(q)), Y, 0.15, 0.06, { round: 0.015, wear: 0.9, handled: 0.3 });
  }
}

/** The counter and transom stand out behind the flat stern, with windows, a curved taffrail and the rudder below. */
function stern(m) {
  const z = zAt(STATIONS), over = (y) => z + 0.12 + 0.75 * Math.max(0, Math.min(1, (y - 0.75) / 2.2)), top = at(STATIONS, ROWS)[1];
  const half = (y) => at(STATIONS, Math.max(0, Math.min(ROWS, ((y - at(STATIONS, 0)[1]) / (top - at(STATIONS, 0)[1])) * ROWS)))[0] + 0.05;
  const row = 0.2, first = 0.75, rows = Math.ceil((top + 0.05 - first) / row);
  for (let j = 0; j < rows; j++) {
    const y = first + (j + 0.5) * row, w = half(y), up = unit([0, row, over(y + row / 2) - over(y - row / 2)]), out = unit(cross(X, up)).map((v) => -v), glass = y > 1.75 && y < 2.25;
    restart(`transom ${j}`);
    const paint = y < 1.5 ? 'surface:tarred' : 'surface:spar/side', middle = (x) => [x, y, over(y)], stops = glass ? [-w, -1.75, -1.05, -0.35, 0.35, 1.05, 1.75, w].filter((x) => Math.abs(x) <= w) : [-w, w];
    // Between windows only the posts are planked.
    for (let k = 0; k + 1 < stops.length; k++) {
      const [a, b] = glass && stops.length > 2 ? [k === 0 ? stops[0] : stops[k] + 0.0, k === stops.length - 2 ? stops.at(-1) : stops[k + 1]] : [stops[k], stops[k + 1]];
      const window = glass && k > 0 && k < stops.length - 2;
      m.board(window ? 'surface:iron/glass' : paint, add(middle(a), out, window ? -0.05 : 0), add(middle(b), out, window ? -0.05 : 0), up, out, Math.hypot(row, over(y + row / 2) - over(y - row / 2)) - (window ? 0 : 0.004), 0.05, { round: 0.005, wear: window ? 0 : 0.7 });
    }
    // The sides close the overhang.
    if (m.level < 2 || j % 2 === 0) for (const side of [1, -1]) m.board(paint, [side * (w - 0.02), y, z - 0.02], [side * (w - 0.02), y, over(y) - 0.02], Y, [side, 0, 0], m.level === 2 ? row * 2 : row - 0.004, 0.05, { round: 0.005 });
  }
  restart('stern trim');
  for (const side of [1, -1]) timber(m, 'surface:painted/ochre', [0.78, 1.3, 1.9, 2.5, top + 0.12].map((y) => [side * (half(y) + 0.01), y, over(y) + 0.03]), Z, 0.1, 0.09, { round: 0.02, wear: 0.9 });
  for (const x of [-1.75, -1.05, -0.35, 0.35, 1.05, 1.75]) m.board('surface:painted/lime', [x, 1.7, over(1.7) + 0.03], [x, 2.3, over(2.3) + 0.03], X, Z, 0.09, 0.05, { round: 0.008 });
  if (m.level === 0) for (const x of [-1.4, -0.7, 0, 0.7, 1.4]) { m.board('surface:painted/lime', [x, 1.75, over(1.75)], [x, 2.25, over(2.25)], X, Z, 0.022, 0.025, { round: 0.003 }); m.board('surface:painted/lime', [x - 0.3, 2.0, over(2.0)], [x + 0.3, 2.0, over(2.0)], Y, Z, 0.022, 0.025, { round: 0.003 }); }
  for (const y of [1.66, 2.33]) m.board('surface:painted/lime', [-half(y), y, over(y) + 0.045], [half(y), y, over(y) + 0.045], Y, Z, 0.075, 0.07, { round: 0.015 });
  const w = half(top) + 0.06, n = [10, 6, 3][m.level];
  timber(m, 'surface:spar', Array.from({ length: n + 1 }, (_, i) => { const t = (i / n) * 2 - 1; return [t * w, top + 0.1 + 0.32 * (1 - t * t), over(top) + 0.02]; }), Z, 0.12, 0.12, { round: 0.02, wear: 0.9 });
  for (let i = 0; i < 9; i++) { const t = ((i + 0.5) / 9) * 2 - 1, y = top + 0.32 * (1 - t * t); m.board('surface:tarred', [t * w, top - 0.02, over(top)], [t * w, y + 0.06, over(top)], X, Z, (w * 2) / 9 - 0.004, 0.05, { round: 0.004 }); }
  // Rudder: copper below the water, tarred above, on iron straps.
  for (const [material, piece] of [['surface:copper', [[15.06, -0.9], [15.95, -1.0], [15.8, 0.05], [15.06, 0.05]]], ['surface:tarred', [[15.06, 0.05], [15.8, 0.05], [15.45, 1.1], [15.06, 1.1]]]]) m.slab(material, [0, 0, 0], Z, Y, piece, 0.13, { round: 0.015 });
  for (const y of [-0.6, 0.0, 0.7]) for (const side of [1, -1]) m.board('surface:iron', [side * 0.07, y, 14.75], [side * 0.07, y, 15.6], Y, [side, 0, 0], 0.07, 0.015, { round: 0.003 });
  openRail(m, 8.6, 14.95);

  // Wheel.
  const hub = [0, 2.62, 11.55], r = 0.55, spokes = 8, y0 = deckHeight(MAIN, ((11.5 - zAt(0)) / 30) * STATIONS, 0);
  restart('wheel');
  if (m.level < 2) {
    m.tube('surface:spar', Array.from({ length: m.level ? 11 : 25 }, (_, i) => { const t = (i / (m.level ? 10 : 24)) * 2 * Math.PI; return [hub[0] + Math.cos(t) * r * 0.78, hub[1] + Math.sin(t) * r * 0.78, hub[2]]; }), 0.035, { closed: true, sides: m.level ? 4 : 7, look: 0.65 });
    m.lathe('surface:spar', add(hub, Z, -0.09), Z, [[0, 0.0001], [0, 0.07], [0.04, 0.1], [0.14, 0.1], [0.18, 0.07], [0.6, 0.06], [0.6, 0.0001]], { sides: 14 });
    for (let k = 0; k < spokes; k++) { const a = (k / spokes) * 2 * Math.PI, d = [Math.cos(a), Math.sin(a), 0]; m.lathe('surface:spar', add(hub, d, 0.08), d, [[0, 0.018], [0.25, 0.024], [0.4, 0.02], [0.46, 0.015], [0.52, 0.024], [0.6, 0.018], [0.62, 0.0001]], { sides: 8, look: 0.62 }); }
    for (const dz of [0.14, 0.42]) m.board('surface:spar', [0, y0, hub[2] + dz], [0, hub[1] + 0.02, hub[2] + dz], X, Z, 0.24, 0.07, { round: 0.015, wear: 0.9 });
  }
}

/**
 * The edge round the hatch: the middle of its boards, and their top 23 cm above the deck. Water on deck has to climb it,
 * people step over it. It is open where the ladder comes up.
 */
const COAMING = { x: HATCH.x + 0.05, z: [HATCH.z[0] - 0.05, HATCH.z[1] + 0.05], top: 1.8, high: 0.24, wide: 0.1 };
/** What stops people, things and water there. */
const coaming = () => {
  const { x, z: [z0, z1], top, high, wide } = COAMING, y = top - high / 2, half = high / 2;
  return [...[1, -1].map((side) => ({ center: [side * x, y, (z0 + z1) / 2], half: [wide / 2, half, (z1 - z0) / 2] })), { center: [0, y, z1], half: [x + wide / 2, half, wide / 2] }];
};
const HOUSE = { z: 9, half: [0.8, 0.5, 1.1] };
/** `total` boards in groups of `most`, as [first, how many]; the last group is cut short. */
const groups = (total, most) => Array.from({ length: Math.ceil(total / most) }, (_, i) => [i * most, Math.min(most, total - i * most)]);
/** The box on the after deck becomes a companion: planked walls, a door, a sliding hatch. The hatch amidships gets a coaming. */
function deckhouse(m) {
  const [hx, , hz] = HOUSE.half, foot = deckHeight(MAIN, ((HOUSE.z - zAt(0)) / 30) * STATIONS, 0) - 0.04, top = foot + 1.0, count = m.level ? 3 : 1;
  restart('deckhouse');
  for (const side of [1, -1]) {
    for (const [k, n] of groups(6, count)) m.board('surface:painted/ochre', [side * (hx - 0.01), foot + ((k + n / 2) * 1.0) / 6, HOUSE.z - hz], [side * (hx - 0.01), foot + ((k + n / 2) * 1.0) / 6, HOUSE.z + hz], Y, [side, 0, 0], n / 6 - 0.004, 0.035, { round: 0.005 });
    for (const [k, n] of groups(10, count)) { const x = -hx + ((k + n / 2) * hx * 2) / 10; if (side > 0 && Math.abs(x) < 0.34) continue; m.board('surface:painted/ochre', [x, foot, HOUSE.z + side * (hz - 0.01)], [x, top, HOUSE.z + side * (hz - 0.01)], X, [0, 0, side], (n * hx) / 5 - 0.004, 0.035, { round: 0.005 }); }
    for (const x of [-hx, hx]) m.board('surface:spar', [x, foot, HOUSE.z + side * hz], [x, top, HOUSE.z + side * hz], X, Z, 0.09, 0.09, { round: 0.015, wear: 1 });
  }
  for (const x of [-0.165, 0.165]) { m.board('surface:painted/red', [x, foot + 0.05, HOUSE.z + hz], [x, top, HOUSE.z + hz], X, Z, 0.31, 0.035, { round: 0.008, wear: 1 }); for (const y of [0.28, 0.72]) m.board('surface:painted/red', [x, foot + y - 0.14, HOUSE.z + hz + 0.02], [x, foot + y + 0.14, HOUSE.z + hz + 0.02], X, Z, 0.2, 0.02, { round: 0.008 }); }
  m.ring([0.05, foot + 0.55, HOUSE.z + hz + 0.035], Z, 0.03, 0.007);
  for (const [k, n] of groups(8, count)) { const x = -hx - 0.05 + ((k + n / 2) * (hx + 0.05) * 2) / 8; m.board('surface:deck', [x, top + 0.02 + 0.05 * (1 - (x / hx) ** 2), HOUSE.z - hz - 0.05], [x, top + 0.02 + 0.05 * (1 - (x / hx) ** 2), HOUSE.z + hz + 0.05], X, Y, (n * (hx + 0.05)) / 4 - 0.004, 0.04, { round: 0.006 }); }
  m.board('surface:spar', [0, top + 0.12, HOUSE.z + 0.1], [0, top + 0.12, HOUSE.z + hz + 0.06], X, Y, 0.72, 0.05, { round: 0.015, wear: 0.9, handled: 0.3 });
  for (const x of [-0.39, 0.39]) m.board('surface:spar', [x, top + 0.1, HOUSE.z - 0.9], [x, top + 0.1, HOUSE.z + hz + 0.06], X, Y, 0.06, 0.08, { round: 0.01 });
  // Round the hatch, with the grating laid aside.
  const y = deckHeight(MAIN, ((-1.5 - zAt(0)) / 30) * STATIONS, 0.6) + 0.06, w = COAMING.x, [z0, z1] = COAMING.z, rim = COAMING.top - COAMING.high / 2;
  for (const side of [1, -1]) m.board('surface:spar', [side * w, rim, z0], [side * w, rim, z1], X, Y, COAMING.wide, COAMING.high, { round: 0.015, wear: 1 });
  m.board('surface:spar', [-w, rim, z1], [w, rim, z1], Z, Y, COAMING.wide, COAMING.high, { round: 0.015, wear: 1 });
  // The deck's own thickness shows all round the opening.
  const [below, thick] = [y - 0.36, 0.045];
  for (const side of [1, -1]) m.board('surface:spar', [side * (HATCH.x - thick / 2), y - 0.21, z0 + 0.05], [side * (HATCH.x - thick / 2), y - 0.21, z1 - 0.05], Y, [-side, 0, 0], 0.3, thick, { round: 0.006, wear: 0.6 });
  for (const [z, way] of [[HATCH.z[0] + thick / 2, 1], [HATCH.z[1] - thick / 2, -1]]) m.board('surface:spar', [-HATCH.x + thick, y - 0.21, z], [HATCH.x - thick, y - 0.21, z], Y, [0, 0, way], 0.3, thick, { round: 0.006, wear: 0.6 });
  // The plain ship has the steps. Two sides carry them, from the lower deck to the head of the hatch.
  const foot2 = [0, deckHeight(LOWER, ((LADDER.foot + 15) / 30) * STATIONS, 0), LADDER.foot + 0.12], head = [0, below + 0.2, 0], rise = (MAIN - LOWER) / (LADDER.foot - LADDER.head), way = unit([0, rise, -1]), long = (head[1] - foot2[1]) / way[1], end = add(foot2, way, long);
  for (const side of [1, -1]) m.board('surface:spar', add(foot2, X, side * 0.475), add(end, X, side * 0.475), [0, -way[2], way[1]], [side, 0, 0], 0.24, 0.05, { round: 0.008, wear: 0.9, handled: 0.3 });
  // The grating has been lifted off. One edge rests on the coaming, the other on the deck.
  const across = 1.3, near2 = [-(w + 0.03), COAMING.top, -1.75], low = -2.0, far = [low, deckHeight(MAIN, ((-1.75 + 15) / 30) * STATIONS, -low), -1.75], lean = unit(add(far, near2, -1)), flat = cross(Z, lean).map((c, _, n) => c * Math.sign(n[1])), on = (a, b, up = 0) => add(add(add(near2, lean, a), Z, b), flat, up + 0.035);
  const half = across / 2, bar = 0.09;
  for (const b of [-half, half]) m.board('surface:spar', on(0, b), on(across, b), Z, flat, bar, 0.07, { round: 0.008, wear: 1 });
  for (const a of [bar / 2, across - bar / 2]) m.board('surface:spar', on(a, -half), on(a, half), lean, flat, bar, 0.07, { round: 0.008, wear: 1 });
  if (m.level === 2) return;
  for (let k = 1; k < 12; k++) {
    const t = (k / 12) * across;
    m.board('surface:spar', on(t, -half), on(t, half), lean, flat, 0.045, 0.045, { round: 0.004, wear: 0.9 });
    m.board('surface:spar', on(0.05, t - half, 0.012), on(across - 0.05, t - half, 0.012), Z, flat, 0.045, 0.03, { round: 0.004, wear: 0.9 });
  }
}

/** The plain ship's own surfaces, for what the planks don't cover. Hull and deck go below the planks, dark as the pitch in the seams. */
function plainParts(m, plain) {
  const under = { 'hull': ['surface:tarred', 0.06], 'hull_inner': ['surface:painted/below', 0], 'deck_main': ['surface:tarred', PLANK], 'deck_lower': ['surface:deck/below', 0], 'fittings': ['surface:spar', 0] };
  const inHouse = (p) => Math.abs(p[0]) < 0.81 && p[1] > 1.4 && Math.abs(p[2] - HOUSE.z) < HOUSE.half[2] + 0.01;
  for (const node of plain.getRoot().listNodes().filter((n) => under[n.getName()])) for (const primitive of node.getMesh().listPrimitives()) {
    const [material, sink] = under[node.getName()], index = primitive.getIndices().getArray(), [P, N] = ['POSITION', 'NORMAL'].map((k) => primitive.getAttribute(k));
    for (let i = 0; i < index.length; i += 3) {
      const three = [0, 1, 2].map((k) => index[i + k]), n = three.map((k) => N.getElement(k, [])), below = node.getName() === 'deck_main' && n[0][1] < 0;
      if (node.getName() === 'fittings' && three.every((k) => inHouse(P.getElement(k, [])))) continue;
      const dark = node.getName() === 'fittings' && three.every((k) => P.getElement(k, [])[1] < 0.95);
      const use = below || dark ? 'surface:spar/below' : material, part = m.part(use), s = m.surface(use), main = [0, 1, 2].sort((a, b) => Math.abs(n[0][b]) - Math.abs(n[0][a]))[0];
      // Pictures are laid on from the side a face looks to most, boards along the ship or up a mast.
      const uv = ([x, y, z]) => { const [across, along] = main === 1 ? [x, z] : main === 0 ? [y, z] : [y, x]; return s.grain === 'u' ? [along / s.size, across / s.size] : [across / s.size, along / s.size]; };
      // The two sides of her inside leave a slit at the bow, through which one could look out. Here they meet.
      const meet = (p) => (node.getName() === 'hull_inner' && Math.abs(p[0]) < 0.021 ? [0, p[1], p[2]] : p);
      part.index.push(...three.map((k, q) => { const p = add(meet(P.getElement(k, [])), n[q], below ? 0 : -sink); return m.vertex(part, p, n[q], uv(p), [0.5, use.endsWith('/below') ? 0.4 : 0.5]); }));
    }
  }
}

/** Her parts, in the order they are built. */
const SECTIONS = { starboard: (m) => planking(m, 1), port: (m) => planking(m, -1), ends, deck, ports, head, stern, deckhouse, rig: buildRig };

/** The box around every section at every level: [level] of { section: [low, high] }. */
export function extents(library) {
  const settled = new Map();
  return [0, 1, 2].map((level) => Object.fromEntries(Object.entries(SECTIONS).map(([name, build]) => {
    const m = Object.assign(new Parts(library, level), { far: level > 0, ship: { rail, skin }, settled: (key, make) => { if (!settled.has(key)) settled.set(key, make()); return settled.get(key); } }), low = [Infinity, Infinity, Infinity], high = low.map((v) => -v);
    build(m);
    for (const { p } of m.parts.values()) p.forEach((v, i) => { low[i % 3] = Math.min(low[i % 3], v); high[i % 3] = Math.max(high[i % 3], v); });
    return [name, [low, high]];
  })));
}

/** Every line and sail of the finest level, as points, with the corners of the rig's iron and where the gun ports begin and end. */
export function rigging(library) {
  const m = Object.assign(new Parts(library, 0), { ship: { rail, skin }, settled: (_, make) => make(), drawn: { lines: [], sails: [] } });
  buildRig(m);
  return { ...m.drawn, iron: m.parts.get('surface:iron').p, ports: PORTS.map((i) => OPENING.map((v) => zAt(i + v))) };
}

/** One mast, `fore` or `main`, without its ropes: a list of triangles, each three corners in the ship's metres. */
export function mastAlone(library, name, level = 0) {
  const m = Object.assign(new Parts(library, level), { far: level > 0 });
  spars(m, name);
  return [...m.parts.values()].flatMap(({ p, index }) => Array.from({ length: index.length / 3 }, (_, k) => [0, 1, 2].map((c) => { const i = index[3 * k + c] * 3; return [p[i], p[i + 1], p[i + 2]]; })));
}

export async function makeDetailedShip(library, plainBytes) {
  const document = new Document(), plain = new Parts(library);
  plainParts(plain, await (await newIO()).readBinary(plainBytes));
  addParts(document, plain, '_plain');
  const triangles = [], settled = new Map();
  for (const level of [0, 1, 2]) {
    const m = Object.assign(new Parts(library, level), {
      far: level > 0,
      ship: { rail, skin },
      // Every level draws the same settled sail.
      settled: (name, make) => { if (!settled.has(name)) settled.set(name, make()); return settled.get(name); },
    });
    for (const build of Object.values(SECTIONS)) build(m);
    // From the deck only a part of her is in sight.
    addParts(document, m, `_LOD${level}`, level ? null : (x, y, z) => (y > 4.6 ? 'aloft' : z < -5 ? 'fore' : z < 4 ? 'waist' : 'aft'));
    triangles.push([...m.parts.values()].reduce((sum, p) => sum + p.index.length / 3, 0) + [...plain.parts.values()].reduce((sum, p) => sum + p.index.length / 3, 0));
  }
  return { bytes: await (await newIO()).writeBinary(document), triangles };
}

/** One plank with tiny pictures of its own: enough to run the surface shader in checks without the library. */
export async function makePlank(library) {
  restart('plank');
  const m = new Parts(library), side = 32;
  m.board('surface:deck', [0, 0, -0.6], [0, 0, 0.6], X, Y, 0.3, 0.06);
  const document = addParts(new Document(), m), [material] = document.getRoot().listMaterials();
  const picture = async (name, pixel) => document.createTexture(name).setMimeType('image/png').setImage(await sharp(Buffer.from(Array.from({ length: side * side }, (_, i) => pixel(i % side, random())).flat()), { raw: { width: side, height: side, channels: 3 } }).png().toBuffer());
  const shades = await picture('orm', (_, r) => [255, 170 + 60 * r, 0].map(Math.round));
  material.setName('plank').setExtras({ surface: lookOf(readSurface(library, 'deck')) })
    .setBaseColorTexture(await picture('color', (x, r) => [0.62, 0.55, 0.45].map((c) => Math.round(c * (180 + 40 * Math.sin(x) + 30 * r)))))
    .setNormalTexture(await picture('normal', (x) => [Math.round(128 + 20 * Math.cos(x)), 128, 254]))
    .setMetallicRoughnessTexture(shades).setOcclusionTexture(shades);
  return (await newIO()).writeBinary(document);
}

/**
 * Her own balance. She is closed up to the deck, which rises towards both ends. The metacentric height puts her centre
 * of gravity 2.7 m over the keel instead of the plain ship's 3.4 m: as if about 90 t of her 345 t were ballast at the
 * bottom. The README of the naval sandbox has the comparison with real ships.
 */
const BALANCE = { floatTop: 'deck_main', metacentricHeight: 1.65 };
export const detailedRecipe = ({ ship: { slices, dragVertical, dragHorizontal, ...ship }, ...recipe }) => ({ ...recipe, ship: { ...ship, ...BALANCE, blocks: [...ship.blocks, ...coaming()] }, source: 'detailed_ship.glb', shapesFrom: 'test_ship.glb', ends: ['*'], lodScreenHeights: [1.8, 0.5, 0] });

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const here = fileURLToPath(new URL('../../', import.meta.url)), out = process.argv[2] ?? join(here, 'out/made'), library = join(here, 'assets/surfaces');
  const plain = await makeShip(), { bytes, triangles } = await makeDetailedShip(library, plain.bytes);
  mkdirSync(out, { recursive: true });
  const write = (name, data) => writeFileSync(join(out, name), typeof data === 'object' && !(data instanceof Uint8Array) ? `${JSON.stringify(data, null, 2)}\n` : data);
  write('test_ship.glb', plain.bytes);
  write('detailed_ship.glb', bytes);
  write('detailed_ship.cook.json', { ...detailedRecipe(plain.recipe), surfaces: { from: '../../assets/surfaces', link: '../surfaces' } });
  write('plank.glb', await makePlank(library));
  write('plank.cook.json', { source: 'plank.glb' });
  console.log(`detailed_ship.glb: ${(bytes.length / 1e6).toFixed(1)} MB, triangles at each level: ${triangles.join(', ')}`);
}
