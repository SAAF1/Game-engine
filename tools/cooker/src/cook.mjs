// The whole job: read, change, write, read back, compare.
import sharp from 'sharp';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, realpathSync, writeFileSync } from 'node:fs';
import { basename, dirname, join, relative, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { dequantize, mergeDocuments } from '@gltf-transform/functions';
import { differences, snapshot } from './contents.mjs';
import { bodyOf, checkCost } from './checks.mjs';
import { draw } from './draw.mjs';
import { findHoles } from './holes.mjs';
import { findLods, nameDrawnNodes } from './lods.mjs';
import { manifestText, scenarioText } from './manifest.mjs';
import { checkVariety } from './dress.mjs';
import { build, modelsIn } from './pieces.mjs';
import { Reader } from './reader.mjs';
import { coatTerms } from './coats.mjs';
import { linkSurfaces, lookOf, readSurface, surfaceUses } from './surfaces.mjs';
import { Poser, comparePoses, expectedPoses } from './poses.mjs';
import { CookError, glbJson, newIO, readModel, shapeIn } from './read.mjs';
import { buildShip, readySolid } from './ship.mjs';
import { attachTextures, cookTextures, useTextures } from './textures.mjs';

/** Fixed definition in docs/specs/M1-INTERFACES.md. */
const TOLERANCE_MM = 1;
const H = Math.SQRT1_2;
/** Turns the model's forward to the engine's -Z. Up stays +Y. */
const TURNS = { '-Z': null, '+Z': [0, 1, 0, 0], '+X': [0, H, 0, H], '-X': [0, -H, 0, H] };
const REMOVED = ['EXT_meshopt_compression', 'KHR_mesh_quantization', 'EXT_texture_webp'];
/** Marks our files, so that cooking never replaces anyone else's. */
const MADE_BY = 'Game-engine tools/cooker';
/** Where pieces get their surfaces. */
export const LIBRARY = fileURLToPath(new URL('../../../assets/surfaces', import.meta.url)), MATERIALS = fileURLToPath(new URL('../../../assets/materials', import.meta.url));
const RECIPE_KEYS = ['source', 'name', 'forward', 'textures', 'maxTextureSize', 'textureQuality', 'lodScreenHeights', 'ends', 'between', 'zstd', 'include', 'ship', 'shapesFrom', 'solids', 'ground', 'surfaces'];

/** A recipe is a small JSON file. A bare model is a recipe with only a `source`. */
export function readRecipe(path) {
  if (!path.endsWith('.json')) return { source: resolve(path), folder: dirname(resolve(path)) };
  let recipe;
  try { recipe = JSON.parse(readFileSync(path, 'utf8')); } catch (error) { throw new CookError(`${path}: ${error.message}`); }
  const unknown = Object.keys(recipe).filter((k) => !RECIPE_KEYS.includes(k));
  if (unknown.length) throw new CookError(`${path}: unknown setting ${unknown}. Use ${RECIPE_KEYS.join(', ')}`);
  if (!recipe.source) throw new CookError(`${path}: add "source", the model's path from this file`);
  const folder = dirname(resolve(path));
  return { ...recipe, source: resolve(folder, recipe.source), folder };
}

/** Single hairs come as lines, and the engine makes a ribbon of two triangles from each. */
const LINES = 1, TRIANGLES = 4;
const corners = (p) => (p.getIndices() ?? p.getAttribute('POSITION')).getCount();
const trianglesIn = (p) => (p.getMode() === TRIANGLES ? corners(p) / 3 : 0);
const linesIn = (p) => (p.getMode() === LINES ? corners(p) / 2 : 0);

function count(document) {
  const root = document.getRoot(), meshes = root.listMeshes(), primitives = meshes.flatMap((m) => m.listPrimitives());
  const sum = (items, value) => items.reduce((total, item) => total + value(item), 0);
  return {
    nodes: root.listNodes().length,
    meshes: meshes.length,
    vertices: sum(primitives, (p) => p.getAttribute('POSITION').getCount()),
    triangles: sum(primitives, trianglesIn),
    lines: sum(primitives, linesIn),
    attributes: sum(primitives, (p) => p.listSemantics().length),
    materials: root.listMaterials().length,
    textures: root.listTextures().length,
    skins: root.listSkins().length,
    joints: sum(root.listSkins(), (s) => s.listJoints().length),
    animations: root.listAnimations().length,
    channels: sum(root.listAnimations(), (a) => a.listChannels().length),
    faceShapes: sum(meshes, (m) => m.listPrimitives()[0]?.listTargets().length ?? 0),
  };
}

/** What a level really draws, counted in the finished file. */
function trianglesOf(document, names) {
  const drawn = new Set(names);
  return document.getRoot().listNodes().filter((n) => n.getMesh() && drawn.has(n.getName())).flatMap((n) => n.getMesh().listPrimitives()).reduce((sum, p) => sum + trianglesIn(p) + 2 * linesIn(p), 0);
}

const rounded = (value) => JSON.parse(JSON.stringify(value, (_, v) => (typeof v === 'number' ? Math.round(v * 1000) / 1000 : v)));

function checkLimits(document) {
  for (const skin of document.getRoot().listSkins()) {
    const joints = skin.listJoints().length;
    if (joints > 256) throw new CookError(`skin "${skin.getName()}" has ${joints} joints; Bevy draws at most 256`);
  }
  for (const mesh of document.getRoot().listMeshes()) for (const p of mesh.listPrimitives()) {
    const shapes = p.listTargets().length;
    if (shapes > 256) throw new CookError(`mesh "${mesh.getName()}" has ${shapes} face shapes; Bevy draws at most 256`);
    if (![TRIANGLES, LINES].includes(p.getMode())) throw new CookError(`mesh "${mesh.getName()}" isn't made of plain triangles or lines`);
    if (p.getAttribute('JOINTS_1')) throw new CookError(`mesh "${mesh.getName()}" has more than 4 joints per vertex; Bevy uses only 4`);
  }
}

/** Puts another file's nodes into the same scene. */
function addModel(document, other) {
  const root = document.getRoot(), [scene] = root.listScenes(), [buffer] = root.listBuffers();
  mergeDocuments(document, other);
  for (const extra of root.listScenes().filter((s) => s !== scene)) {
    extra.listChildren().forEach((child) => scene.addChild(child));
    extra.dispose();
  }
  root.listAccessors().forEach((a) => a.setBuffer(buffer));
  root.listBuffers().filter((b) => b !== buffer).forEach((b) => b.dispose());
}

const topNodes = (document) => document.getRoot().listScenes().flatMap((s) => s.listChildren());
/** A file is public only if every topmost node says exactly `private: false`. A missing note counts as private. */
const isPublic = (document) => topNodes(document).length > 0 && topNodes(document).every((n) => n.getExtras().private === false);

/** Takes `private: false` off every node, for a file with parts that aren't public. Returns how many had it. */
function withdrawPublic(document) {
  const claims = document.getRoot().listNodes().filter((n) => n.getExtras().private === false);
  for (const node of claims) {
    const { private: _, ...rest } = node.getExtras();
    node.setExtras(rest);
  }
  return claims.length;
}

/** Drawn nodes at rest, as triangles in engine axes. */
function partsAtRest(document, poser) {
  const posed = poser.pose();
  return poser.parts.map((part, i) => {
    const primitive = poser.nodes[part.node].getMesh().listPrimitives()[part.primitive];
    const index = primitive.getIndices()?.getArray() ?? Uint32Array.from({ length: posed[i].length / 3 }, (_, v) => v);
    const corner = (v) => Array.from(posed[i].subarray(v * 3, v * 3 + 3));
    return { name: part.name, material: primitive.getMaterial()?.getName() ?? '', triangles: Array.from({ length: primitive.getMode() === TRIANGLES ? index.length / 3 : 0 }, (_, t) => [corner(index[t * 3]), corner(index[t * 3 + 1]), corner(index[t * 3 + 2])]) };
  });
}

/** `solids` may be a list, or the path of a JSON file that holds one. */
function withSolids({ ship, folder }) {
  if (typeof ship.solids !== 'string') return ship;
  const path = resolve(folder, ship.solids);
  try { return { ...ship, solids: JSON.parse(readFileSync(path, 'utf8')) }; } catch (error) { throw new CookError(`ship: solids: ${path}: ${error.message}`); }
}

/** Reads the picture of heights that a recipe's `ground` names, and checks what the engine would refuse. */
async function readGround({ ground, folder, forward = '-Z', ship }) {
  const wrong = (message) => { throw new CookError(`ground: ${message}`); };
  if (ship || forward !== '-Z') wrong('is for things that stand still and already look along -Z');
  const unknown = Object.keys(ground).filter((k) => !['file', 'spacing', 'low', 'high', 'at'].includes(k));
  if (unknown.length) wrong(`unknown setting ${unknown}. Use file, spacing, low, high, at`);
  if (!/^[\w.-]+\.png$/.test(ground.file ?? '')) wrong('file must be the name of a .png beside the recipe');
  if (!(ground.spacing > 0) || !(ground.high > ground.low) || ![ground.low, ground.high, ...(ground.at?.length === 3 ? ground.at : [NaN])].every(Number.isFinite)) wrong('needs a spacing above 0, low below high, and at: [x, y, z], its middle');
  let bytes, picture;
  try { bytes = readFileSync(resolve(folder, ground.file)); picture = await sharp(bytes).metadata(); } catch (error) { wrong(`${ground.file}: ${error.message}`); }
  if (picture.format !== 'png' || picture.depth !== 'ushort' || picture.channels !== 1) wrong(`${ground.file} must have 16 bits of grey`);
  return new Uint8Array(bytes);
}

/** Turns a recipe's point or direction, given in the source's axes. */
const turner = (forward) => ([x, y, z]) => ({ '-Z': [x, y, z], '+Z': [-x, y, -z], '+X': [z, y, -x], '-X': [-z, y, x] })[forward];

/** Stops if writing to `path` would replace the source, or a model or manifest that the cooker didn't write. */
function protect(path, source) {
  if (!existsSync(path)) return;
  // Links are followed, because the folder may be the source's own under another name.
  if (realpathSync(path) === realpathSync(source)) throw new CookError(`${path} is the source; choose another --out`);
  const ours = path.endsWith('.glb')
    ? () => glbJson(new Uint8Array(readFileSync(path))).asset?.generator === MADE_BY
    : () => !path.endsWith('.ron') || readFileSync(path, 'utf8').includes('// Written by tools/cooker.');
  let known = false;
  try { known = ours(); } catch { /* not a model, so not ours */ }
  if (!known) throw new CookError(`${path} exists and the cooker didn't write it; choose another --out or move it away`);
}

/** Tells each material what lies on it. */
function withCoats(picture) {
  for (const material of picture.document.getRoot().listMaterials()) {
    const coats = picture.coated.get(material.getName());
    if (coats) material.setExtras({ coats: { foot: picture.foot, list: coatTerms(coats) } });
  }
  return picture;
}

/** Makes the pieces of a `.build.json` and their picture, and writes both into `out`. */
export async function cookPieces(path, out, link = '../surfaces') {
  let made, picture, source, pictures;
  try {
    source = readFileSync(path);
    const text = source.toString('utf8'), models = {};
    for (const name of modelsIn(text)) { const beside = resolve(dirname(path), name); if (existsSync(beside)) models[name] = await shapeIn(beside); }
    made = build(text, undefined, models);
    pictures = made.objects.map(({ pieces, stands, dress, coats }) => withCoats(draw(pieces, { stands, library: LIBRARY, dress, coats })));
    for (const { pieces, dress } of made.objects) checkVariety(pieces, dress, (look) => lookOf(readSurface(LIBRARY, look.split('/')[0]), look.split('/')[1]).variation);
    // What moves is drawn by itself, and all of it is paid for.
    const sum = (key) => pictures[0][key].map((_, i) => pictures.reduce((all, each) => all + (each[key][i] ?? each[key].at(-1)), 0));
    picture = { ...pictures[0], triangles: sum('triangles'), draws: sum('draws') };
    checkCost(picture, made.wanted, new Reader('the list of pieces'));
  } catch (error) { throw error instanceof CookError || error.code ? new CookError(`${path}: ${error.message}`) : error; }
  const reports = [];
  for (const [k, { file, text }] of made.objects.entries()) {
    const each = pictures[k], lods = each.levels.map((nodes, i) => ({ nodes, min_screen_height: each.heights[i] }));
    reports.push((await cook({ source: path, name: file, surfaces: { from: '.', link }, folder: LIBRARY, made: { ...each, lods, text, bytes: source.length, float: k ? undefined : made.float } }, out)).report);
  }
  if (made.joints.length || made.objects.length > 1) {
    const bodies = made.pieces.map(bodyOf), on = (pick, side) => [0, 1, 2].map((k) => pick(...bodies.map((each) => each[side][k])));
    const scene = join(out, `${made.name}.scenario.ron`);
    protect(scene, path);
    writeFileSync(scene, scenarioText({ ...made, low: on(Math.min, 'low'), high: on(Math.max, 'high'), materials: relative(out, MATERIALS).split(sep).join('/') }));
  }
  return { ...made, picture, report: reports[0], reports, file: `${made.name}.pieces.ron` };
}

/** What tells one list of pieces from another: FNV-1a of its text, which `eng-assets` works out too. */
export const markOf = (text) => new TextEncoder().encode(text).reduce((mark, byte) => Math.imul(mark ^ byte, 0x01000193), 0x811c9dc5) >>> 0;

/** Cooks one model into `out` and returns its report. Nothing is written if something was lost. */
export async function cook(recipe, out, { poses: writePoses } = {}) {
  const started = performance.now();
  if (!(recipe.forward === undefined || recipe.forward in TURNS)) {
    throw new CookError(`forward must be one of ${Object.keys(TURNS).join(', ')}`);
  }
  if (recipe.solids && recipe.ship) throw new CookError('`solids` beside `ship` is for things that stand still; put them inside `ship`');
  const ground = recipe.ground && (await readGround(recipe));
  const turn = TURNS[recipe.forward ?? '-Z'];
  const name = recipe.name ?? basename(recipe.source).replace(/\.glb(\.gz)?$/, '');
  // What is made here of pieces comes as it is; everything else from a file.
  const { made } = recipe;
  const { document, fileSize, unzippedSize, warnings } = made ? { document: made.document, fileSize: made.bytes, unzippedSize: made.bytes, warnings: [] } : await readModel(recipe.source);
  const notPublic = isPublic(document) ? [] : [basename(recipe.source)];
  for (const file of recipe.include ?? []) {
    const other = await readModel(resolve(recipe.folder, file));
    warnings.push(...other.warnings);
    if (!isPublic(other.document)) notPublic.push(file);
    addModel(document, other.document);
  }
  // One part that isn't public makes the whole not public, however its other parts are marked.
  if (recipe.include?.length && notPublic.length && withdrawPublic(document)) {
    warnings.push(`the result is not marked public, because these files aren't: ${notPublic.join(', ')}`);
  }
  // So that nobody draws it beside another list: its corners have the numbers of this one.
  if (made) document.getRoot().listScenes()[0].setExtras({ pieces: markOf(made.text) });
  checkLimits(document);
  const { limits: mipLimits, warnings: unused } = await attachTextures(document, recipe.textures, recipe.folder);
  warnings.push(...unused);
  warnings.push(...nameDrawnNodes(document).map((change) => `renamed for Bevy: ${change}`));
  const before = count(document), source = new Poser(document, turn), contents = snapshot(document);

  // Colours of whole bytes are plain glTF, and four times as small.
  await document.transform(dequantize({ pattern: /^(?!JOINTS_|COLOR_)/ }));
  for (const extension of document.getRoot().listExtensionsUsed()) {
    if (REMOVED.includes(extension.extensionName)) extension.dispose();
  }
  if (turn) {
    for (const scene of document.getRoot().listScenes()) {
      const top = document.createNode('to_engine_axes').setRotation(turn);
      const roots = scene.listChildren();
      // Tools look for notes about the whole file on its topmost node.
      if (roots.length === 1) top.setExtras(roots[0].getExtras());
      else if (roots.some((r) => Object.keys(r.getExtras()).length)) warnings.push(`the topmost node has no notes, because the model has ${roots.length} root nodes`);
      roots.forEach((child) => top.addChild(child));
      scene.addChild(top);
    }
  }
  // A plainer model of the same ship can stand in, so that decoration never changes how she floats or is walked in.
  if (recipe.shapesFrom && !recipe.ship) throw new CookError('shapesFrom is only used with `ship`');
  const plain = recipe.shapesFrom && (await readModel(resolve(recipe.folder, recipe.shapesFrom))).document;
  const drawn = recipe.ship && partsAtRest(document, source);
  const ship = recipe.ship && buildShip(withSolids(recipe), plain ? partsAtRest(plain, new Poser(plain, turn)) : drawn, turner(recipe.forward ?? '-Z'));
  if (ship) {
    // Her collision shape has closed sides, so what is open there comes from what is drawn.
    ship.holes = findHoles(drawn, ship.form, ship.report.drawnWaterline);
    ship.report.holes = ship.holes.length;
  }
  const still = recipe.solids && (typeof recipe.solids === 'string' ? withSolids({ ship: recipe, folder: recipe.folder }).solids : recipe.solids).map((s, i) => readySolid(s, i, turner(recipe.forward ?? '-Z')));
  const lods = made?.lods ?? findLods(document, recipe.lodScreenHeights, recipe.ends, recipe.between);
  const { files, report: textures } = await cookTextures(document, recipe, mipLimits);

  document.getRoot().getAsset().generator = MADE_BY;
  const io = await newIO(), outputs = new Map();
  const surfaces = surfaceUses(document, recipe);
  const twice = files || surfaces;
  const [gltf, astc] = [`${name}.glb`, twice && `${name}.astc.glb`];
  for (const [file, format] of twice ? [[gltf, 'bc7'], [astc, 'astc']] : [[gltf]]) {
    if (files) useTextures(document, files[format]);
    outputs.set(file, await io.writeBinary(document));
  }
  outputs.set(`${name}.model.ron`, new TextEncoder().encode(manifestText({ gltf, astc, lods, ship, still, ground: recipe.ground, pieces: made && `${name}.pieces.ron`, float: made?.float })));
  if (made) outputs.set(`${name}.pieces.ron`, new TextEncoder().encode(made.text));
  if (ground) outputs.set(recipe.ground.file, ground);

  // From here on, only what was written counts.
  const written = await io.readBinary(outputs.get(gltf));
  const after = count(written), extra = turn ? document.getRoot().listScenes().length : 0;
  after.nodes -= extra;
  const lost = Object.keys(before).filter((k) => before[k] !== after[k]).map((k) => `${k}: ${before[k]} became ${after[k]}`);
  const left = glbJson(outputs.get(gltf)).extensionsRequired ?? [];
  lost.push(...differences(contents, snapshot(written)));
  if (left.some((e) => REMOVED.includes(e))) lost.push(`still needs ${left}`);
  if (lost.length) throw new CookError(`${name}: something was lost or changed. ${lost.slice(0, 10).join('; ')}`);
  const poses = comparePoses(source, new Poser(written));
  if (!(poses.millimetres <= TOLERANCE_MM)) {
    throw new CookError(`${name}: a vertex moved ${poses.millimetres.toFixed(3)} mm (${poses.where}); at most ${TOLERANCE_MM} mm is allowed`);
  }

  // Last, because other programs can't follow links to compressed files.
  if (surfaces) for (const [file, format] of [[gltf, 'bc7'], [astc, 'astc']]) outputs.set(file, linkSurfaces(outputs.get(file), surfaces, format));

  const sum = (key) => textures.reduce((total, t) => total + t[key], 0);
  const report = {
    name,
    source: { file: basename(recipe.source), bytes: fileSize, unzippedBytes: unzippedSize, ...before, lines: before.lines || undefined },
    cooked: Object.fromEntries([...outputs].map(([file, bytes]) => [file, { bytes: bytes.length, sha256: createHash('sha256').update(bytes).digest('hex') }])),
    kept: 'every node, vertex and its data, triangle, material, texture link, skin, animation key and face shape',
    largestMove: { millimetres: +poses.millimetres.toFixed(6), where: poses.where, posesCompared: poses.poses, allowed: TOLERANCE_MM },
    detailLevels: lods.map((l) => ({ nodes: l.nodes.length, triangles: trianglesOf(written, l.nodes), minScreenHeight: l.min_screen_height })),
    textureMemory: { bytes: sum('gpuBytes'), bytesUncompressed: sum('gpuBytesUncompressed') },
    textures,
    ...(surfaces && { surfaces: surfaces.used }),
    ...(ship && { ship: rounded(ship.report) }),
    ...(still && { collisionShapes: still.length }),
    ...(ground && { ground: recipe.ground }),
    warnings,
  };
  if (writePoses) {
    outputs.set(`${name}.poses.json`, new TextEncoder().encode(expectedPoses(source, { ...before, allowed: TOLERANCE_MM, textures: textures.map((t) => ({ srgb: t.kind === 'color', levels: t.levels })) })));
  }
  outputs.set(`${name}.report.json`, new TextEncoder().encode(`${JSON.stringify(report, null, 2)}\n`));
  mkdirSync(out, { recursive: true });
  for (const file of outputs.keys()) protect(join(out, file), recipe.source);
  for (const [file, bytes] of outputs) {
    writeFileSync(join(out, file), bytes);
  }
  return { report, seconds: (performance.now() - started) / 1000, outputs };
}
