#!/usr/bin/env node
// One picture sheet of a model made of pieces: whole, pulled apart, by material, what hangs on what, with a piece missing, and, if anything
// moves, how it does.
import { Document } from '@gltf-transform/core';
import sharp from 'sharp';
import { spawnSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { bodyOf } from './src/checks.mjs';
import { LIBRARY, cook, cookPieces } from './src/cook.mjs';
import { add, cross, dot, sub, unit } from './src/detail.mjs';
import { draw } from './src/draw.mjs';
import { manifestText } from './src/manifest.mjs';
import { shifted } from './src/pieces.mjs';
import { newIO } from './src/read.mjs';
import { solidOf } from './src/solids.mjs';

const [input, missing] = process.argv.slice(2), root = fileURLToPath(new URL('../..', import.meta.url));
if (!input?.endsWith('.build.json')) {
  console.error('node tools/cooker/sheet.mjs <name>.build.json [piece to leave out]\nWrites out/sheet/<name>/sheet.jpg. Cook the surfaces first: node tools/cooker/cook-surfaces.mjs');
  process.exit(1);
}
const { name } = JSON.parse(readFileSync(input, 'utf8')), out = join(root, 'out/sheet', String(name));
const made = await cookPieces(input, out, '../../surfaces'), { pieces, fastenings, stands } = made;
const bodies = pieces.map(bodyOf), low = [0, 1, 2].map((k) => Math.min(...bodies.map((b) => b.low[k]))), high = [0, 1, 2].map((k) => Math.max(...bodies.map((b) => b.high[k])));
const middle = (b) => add(b.low, b.high).map((v) => v / 2), center = middle({ low, high }), size = Math.hypot(...sub(high, low));

// Pulled apart: each piece away from the middle, and up from the ground.
const apart = pieces.map((piece, i) => { const away = sub(middle(bodies[i]), center); return shifted(piece, [away[0] * 0.45, (middle(bodies[i])[1] - low[1]) * 0.45, away[2] * 0.45]); });
const picture = draw(apart, { stands, library: LIBRARY });
await cook({ source: input, name: 'apart', surfaces: { from: '.', link: '../../surfaces' }, folder: LIBRARY, made: { ...picture, lods: [{ nodes: picture.levels[0], min_screen_height: 0 }], text: made.text, bytes: 0 } }, out);
// Its list has the pieces where they really are.
writeFileSync(join(out, 'apart.model.ron'), readFileSync(join(out, 'apart.model.ron'), 'utf8').replace(/ +pieces: .*\n/, ''));

const COLOURS = { stone: '#8d8a84', oak: '#b0702c', elm: '#8c5a3c', pine: '#e0b860', 'mild-steel': '#3d6fa8', sackcloth: '#c9b18a', sand: '#d9c27a' };
const FREE = ['#c0392b', '#27ae60', '#8e44ad', '#16a085', '#d35400', '#2c3e50'];
const linear = (hex) => [1, 3, 5].map((i) => (parseInt(hex.slice(i, i + 2), 16) / 255) ** 2.2);

/** Plain solids by colour: `[colour, faces]`, where a face is what `solidOf` gives. */
async function plain(file, groups) {
  const document = new Document(), buffer = document.createBuffer(), scene = document.createScene(file), made = new Map();
  for (const [colour, faces] of groups) {
    if (!made.has(colour)) made.set(colour, { p: [], n: [] });
    const { p, n } = made.get(colour);
    for (const face of faces) for (let i = 2; i < face.ring.length; i++) for (const corner of [face.ring[0], face.ring[i - 1], face.ring[i]]) { p.push(...corner); n.push(...face.n); }
  }
  for (const [colour, { p, n }] of made) {
    const accessor = (array) => document.createAccessor().setType('VEC3').setArray(new Float32Array(array)).setBuffer(buffer);
    const primitive = document.createPrimitive().setAttribute('POSITION', accessor(p)).setAttribute('NORMAL', accessor(n))
      .setMaterial(document.createMaterial(colour).setBaseColorFactor([...linear(colour), 1]).setRoughnessFactor(0.8).setMetallicFactor(0));
    scene.addChild(document.createNode(colour).setMesh(document.createMesh(colour).addPrimitive(primitive)));
  }
  writeFileSync(join(out, `${file}.glb`), await (await newIO()).writeBinary(document));
  writeFileSync(join(out, `${file}.model.ron`), manifestText({ gltf: `${file}.glb`, lods: [] }));
}
const materials = [...new Set(pieces.map((piece) => piece.of))], colourOf = (of) => COLOURS[of] ?? FREE[materials.indexOf(of) % FREE.length];
await plain('material', pieces.map((piece, i) => [colourOf(piece.of), bodies[i].parts.flatMap((part) => part.faces)]));

/** A thin stick from one point to another. */
function stick(from, to, thick) {
  const along = sub(to, from), long = Math.hypot(...along), way = unit(along), side = unit(cross(way, Math.abs(way[1]) > 0.9 ? [1, 0, 0] : [0, 1, 0])), up = cross(way, side);
  const corners = [0, long].flatMap((t) => [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(([a, b]) => add(add(add(from, way, t), side, a * thick), up, b * thick)));
  return long > 1e-6 ? solidOf({ hull: corners }).faces : [];
}
const at = new Map(pieces.map((piece, i) => [piece.name, middle(bodies[i])])), thin = Math.max(0.004, size / 700);
const [LIES, HOLDS, EARTH, PIECE] = ['#9aa3ad', '#d03a2b', '#2f6db5', '#f0c030'];
const hangs = fastenings.map(({ a, b, at: face, pull }) => [b === 'ground' ? EARTH : pull > 0 ? HOLDS : LIES, [...stick(at.get(a), face, thin), ...(b === 'ground' ? [] : stick(face, at.get(b), thin))]]);
await plain('hangs', [...hangs, ...pieces.map((piece) => { const p = at.get(piece.name), r = thin * 2.5; return [PIECE, solidOf({ box: { at: p, half: [r, r, r], turn: [0, 0, 0, 1] } }).faces]; })]);

// The one to leave out: near the middle, with pieces all round it. More than six are no better: that is a lintel.
const many = (piece) => fastenings.filter(({ a, b }) => a === piece.name || b === piece.name).length;
const gone = missing ?? pieces.map((piece, i) => [piece, Math.hypot(...sub(middle(bodies[i]), center)) / size - 0.1 * Math.min(6, many(piece))]).sort((a, b) => a[1] - b[1])[0][0].name;
if (!at.has(gone)) throw new Error(`no piece is called \`${gone}\``);

// A scene with all of them, far enough apart that none is in another's picture.
const WAY = 400 + 4 * size, number = (v) => v.toFixed(3), place = (p) => `(${p.map(number).join(', ')})`;
const body = (shape, p) => `(kind: Static, layer: World, shape: ${shape}, pose: (position: ${place(p)}, rotation: (0.0, 0.0, 0.0, 1.0)), motion: (linear: (0.0, 0.0, 0.0), angular: (0.0, 0.0, 0.0)), mass: 1.0, center_of_mass: None, friction: 0.8, restitution: 0.0, continuous: false)`;
// What moves has a picture of its own, and lies where its joint is.
const alone = (each) => [[each, each, [0, 0, 0]]], parted = (each) => made.objects.map(({ name, file, origin }) => [`${each} ${name}`, file, origin]);
const shown = [parted('whole'), alone('apart'), alone('material'), alone('hangs'), parted('holed')], floor = low[1] - 0.25;
const seen = Object.fromEntries(pieces.map((piece, i) => [piece.name, bodies[i]]))[gone], views = [];
const slant = unit([0.45, 0.28, -1]), FOV = 40, near = size / 2 / Math.tan((FOV * Math.PI) / 360) * 1.05;
const look = (view, k, way, distance, target, fov = FOV) => views.push([view, add([k * WAY, 0, 0], add(target, way, distance)), add([k * WAY, 0, 0], target), fov]);
look('whole', 0, slant, near, center);
look('apart', 1, slant, near * 1.5, add(center, [0, (high[1] - low[1]) * 0.25, 0]));
look('material', 2, slant, near, center);
look('hangs', 3, slant, near, center);
// Square to the widest side of what is missing.
const flat = bodyOf(pieces.find((piece) => piece.name === gone)).parts.flatMap((part) => part.faces).filter((face) => Math.abs(face.n[1]) < 0.5).sort((a, b) => spread(b) - spread(a));
function spread({ ring }) { return Math.hypot(...ring.slice(2).reduce((sum, p, i) => add(sum, cross(sub(ring[i + 1], ring[0]), sub(p, ring[0]))), [0, 0, 0])); }
const front = flat.find((face) => dot(face.n, slant) > 0)?.n ?? flat[0].n, toHole = unit([front[0], 0.12, front[2]]);
look('from 2.5 m', 0, toHole, 2.5, middle(seen));
// Half a dot aside of a picture 720 lines high: what is thin and upright would else lie right between two columns of dots.
const aside = (metres) => add([0, 0, 0], unit(cross(toHole, [0, 1, 0])), (metres * Math.tan((25 * Math.PI) / 180)) / 720);
for (const metres of [10, 80, 300]) look(`hole at ${metres} m`, 4, toHole, metres, add(middle(seen), aside(metres)), 50);
writeFileSync(join(out, 'sheet.scenario.ron'), `#![enable(implicit_some)]
// Written by tools/cooker/sheet.mjs.
(seed: 1, duration: 1.0, sea: None, characters: [], events: [], light: Morning,
 objects: [
${shown.flatMap((all, k) => all.map(([each, file, at]) => `   (name: "${each}", body: ${body('Box(half: (0.1, 0.1, 0.1))', add([k * WAY, 0, 0], at))}, float: None, model: "${file}"),`)).join('\n')}
   (name: "floor", body: ${body(`Box(half: (${number(Math.min(WAY * 4, 2000))}, 0.25, ${number(WAY * 2)}))`, [WAY * 2, floor, 0])}, float: None, model: None, paint: (color: (0.55, 0.6, 0.68), roughness: 1.0, metallic: 0.0)),
 ],
 cameras: [
${views.map(([view, p, to, fov]) => `   (name: "${view.replaceAll(' ', '_')}", follow: World, position: ${place(p)}, look_at: ${place(to)}, fov_deg: ${fov.toFixed(1)}),`).join('\n')}
 ],
 shots: [${views.map(([view]) => `(at: 0.2, camera: "${view.replaceAll(' ', '_')}")`).join(', ')}])
`);
const shots = join(out, 'shots'), holed = `holed ${made.objects.find((each) => each.pieces.some((piece) => piece.name === gone)).name}`;
function shoot(scene, ...more) {
  const run = spawnSync('cargo', ['xtask', 'shot', resolve(out, scene), '--out', shots, ...more], { cwd: root, stdio: 'inherit' });
  if (run.status) process.exit(run.status);
}
shoot('sheet.scenario.ron', '--without', `${holed}:${gone}`);

// Its own scene, where every hinge is turned the way it can go: 45 degrees a second from the first second on.
const hinges = made.joints.filter(({ kind }) => kind !== 'rope'), times = made.objects.length > 1 ? [0.5, 2, 3.5] : [];
if (times.length) {
  const turns = hinges.map(({ name, limits }) => `(Work(at: 1.0, joint: ${JSON.stringify(name)}, drive: Speed(${limits && Math.abs(limits[0]) > Math.abs(limits[1]) ? '-45.0' : '45.0'}), effort: 100000.0))`.slice(1, -1));
  const own = readFileSync(join(out, `${name}.scenario.ron`), 'utf8');
  writeFileSync(join(out, 'moving.scenario.ron'), own.replace('events: []', () => `events: [${turns.join(', ')}]`).replace('characters: []', 'sea: None, light: Morning, characters: []').replace(/shots: .*/, `shots: [${times.map((at) => `(at: ${number(at)}, camera: "near")`).join(', ')}],`));
  shoot('moving.scenario.ron');
}

// Far ones are enlarged dot by dot, so that one sees what is really drawn.
const wide = (view) => (view.startsWith('hole') ? Math.min(size, (view.endsWith(' 10 m') ? 2 : 8) * Math.hypot(...sub(seen.high, seen.low))) : view.startsWith('from') ? Infinity : size);
const WIDE = 1920, tile = async ([view, from, to, fov], [x, y, w, h]) => {
  const source = join(shots, `${view.replaceAll(' ', '_')}_0.20s.png`), { width, height } = await sharp(source).metadata();
  const needed = ((wide(view) * 1.1) / (2 * Math.tan((fov * Math.PI) / 360) * Math.hypot(...sub(from, to)))) * height, times = Math.max(1, Math.floor(height / needed));
  const cut = { width: Math.floor(width / times), height: Math.floor(height / times) };
  const label = `${view}${view.startsWith('hole') ? `, without ${gone}` : ''}${times > 1 ? `, ${times} times enlarged` : ''}`;
  const picture = await sharp(source).extract({ ...cut, left: Math.floor((width - cut.width) / 2), top: Math.floor((height - cut.height) / 2) }).resize(w, h, { kernel: times > 1 ? 'nearest' : 'lanczos3', fit: 'cover' }).toBuffer();
  return named(label, picture, [x, y, w]);
};
const named = (label, picture, [x, y, w]) => {
  const text = Buffer.from(`<svg width="${w}" height="34"><rect width="100%" height="100%" fill="#000" fill-opacity="0.6"/><text x="10" y="23" font-family="sans-serif" font-size="18" fill="#fff">${label.replaceAll('&', '&amp;').replaceAll('<', '&lt;')}</text></svg>`);
  return [{ input: picture, left: x, top: y }, { input: text, left: x, top: y }];
};
const places = [[0, 0, 960, 540], [960, 0, 960, 540], [0, 540, 960, 540], [960, 540, 960, 540], [0, 1080, 960, 540], [960, 1080, 960, 540], [0, 1620, 960, 540], [960, 1620, 960, 540]];
const words = `${name}: ${pieces.length} pieces, ${fastenings.length} fastenings, ${Math.round(made.mass)} kg. ${materials.map((of) => `${of} ${colourOf(of)}`).join(', ')}. Hangs: red holds, grey only lies there, blue on the ground.`;
const foot = Buffer.from(`<svg width="${WIDE}" height="40"><rect width="100%" height="100%" fill="#111"/><text x="10" y="26" font-family="sans-serif" font-size="18" fill="#fff">${words}</text></svg>`);
const moving = await Promise.all(times.map(async (at, i) => named(`${hinges.length ? 'turned by its hinges from 1 s on' : 'left alone'}, after ${at} s`, await sharp(join(shots, `near_${at.toFixed(2)}s.png`)).resize(640, 360).toBuffer(), [640 * i, 2160, 640])));
const end = moving.length ? 2520 : 2160;
await sharp({ create: { width: WIDE, height: end + 40, channels: 3, background: '#111' } })
  .composite([...(await Promise.all(views.map((view, i) => tile(view, places[i])))).flat(), ...moving.flat(), { input: foot, left: 0, top: end }])
  .jpeg({ quality: 90 }).toFile(join(out, 'sheet.jpg'));
console.log(`wrote ${join(out, 'sheet.jpg')}`);
