// The whole job: read, change, write, read back, compare.
import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { basename, dirname, join, resolve } from 'node:path';
import { dequantize, mergeDocuments } from '@gltf-transform/functions';
import { findLods, nameDrawnNodes } from './lods.mjs';
import { manifestText } from './manifest.mjs';
import { Poser, comparePoses, expectedPoses } from './poses.mjs';
import { CookError, glbJson, newIO, readModel } from './read.mjs';
import { buildShip } from './ship.mjs';
import { attachTextures, cookTextures, useTextures } from './textures.mjs';

/** Fixed definition in docs/specs/M1-INTERFACES.md. */
const TOLERANCE_MM = 1;
const H = Math.SQRT1_2;
/** Turns the model's forward to the engine's -Z. Up stays +Y. */
const TURNS = { '-Z': null, '+Z': [0, 1, 0, 0], '+X': [0, H, 0, H], '-X': [0, -H, 0, H] };
const REMOVED = ['EXT_meshopt_compression', 'KHR_mesh_quantization', 'EXT_texture_webp'];
const RECIPE_KEYS = ['source', 'name', 'forward', 'textures', 'maxTextureSize', 'textureQuality', 'lodScreenHeights', 'zstd', 'include', 'ship'];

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

function count(document) {
  const root = document.getRoot(), meshes = root.listMeshes(), primitives = meshes.flatMap((m) => m.listPrimitives());
  const sum = (items, value) => items.reduce((total, item) => total + value(item), 0);
  return {
    nodes: root.listNodes().length,
    meshes: meshes.length,
    vertices: sum(primitives, (p) => p.getAttribute('POSITION').getCount()),
    triangles: sum(primitives, (p) => (p.getIndices() ?? p.getAttribute('POSITION')).getCount() / 3),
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

const rounded = (value) => JSON.parse(JSON.stringify(value, (_, v) => (typeof v === 'number' ? Math.round(v * 1000) / 1000 : v)));

function checkLimits(document) {
  for (const skin of document.getRoot().listSkins()) {
    const joints = skin.listJoints().length;
    if (joints > 256) throw new CookError(`skin "${skin.getName()}" has ${joints} joints; Bevy draws at most 256`);
  }
  for (const mesh of document.getRoot().listMeshes()) for (const p of mesh.listPrimitives()) {
    const shapes = p.listTargets().length;
    if (shapes > 256) throw new CookError(`mesh "${mesh.getName()}" has ${shapes} face shapes; Bevy draws at most 256`);
    if (p.getMode() !== 4) throw new CookError(`mesh "${mesh.getName()}" isn't made of plain triangles`);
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

/** Drawn nodes at rest, as triangles in engine axes. */
function partsAtRest(document, poser) {
  const posed = poser.pose();
  return poser.parts.map((part, i) => {
    const primitive = poser.nodes[part.node].getMesh().listPrimitives()[part.primitive];
    const index = primitive.getIndices()?.getArray() ?? Uint32Array.from({ length: posed[i].length / 3 }, (_, v) => v);
    const corner = (v) => Array.from(posed[i].subarray(v * 3, v * 3 + 3));
    return { name: part.name, material: primitive.getMaterial()?.getName() ?? '', triangles: Array.from({ length: index.length / 3 }, (_, t) => [corner(index[t * 3]), corner(index[t * 3 + 1]), corner(index[t * 3 + 2])]) };
  });
}

/** Turns a recipe's point or direction, given in the source's axes. */
const turner = (forward) => ([x, y, z]) => ({ '-Z': [x, y, z], '+Z': [-x, y, -z], '+X': [z, y, -x], '-X': [-z, y, x] })[forward];

/** Cooks one model into `out` and returns its report. Nothing is written if something was lost. */
export async function cook(recipe, out, { poses: writePoses } = {}) {
  const started = performance.now();
  if (!(recipe.forward === undefined || recipe.forward in TURNS)) {
    throw new CookError(`forward must be one of ${Object.keys(TURNS).join(', ')}`);
  }
  const turn = TURNS[recipe.forward ?? '-Z'];
  const name = recipe.name ?? basename(recipe.source).replace(/\.glb(\.gz)?$/, '');
  const { document, fileSize, unzippedSize, warnings } = await readModel(recipe.source);
  for (const file of recipe.include ?? []) {
    const other = await readModel(resolve(recipe.folder, file));
    warnings.push(...other.warnings);
    addModel(document, other.document);
  }
  checkLimits(document);
  await attachTextures(document, recipe.textures, recipe.folder);
  warnings.push(...nameDrawnNodes(document).map((change) => `renamed for Bevy: ${change}`));
  const before = count(document), source = new Poser(document, turn);

  await document.transform(dequantize());
  for (const extension of document.getRoot().listExtensionsUsed()) {
    if (REMOVED.includes(extension.extensionName)) extension.dispose();
  }
  if (turn) {
    for (const scene of document.getRoot().listScenes()) {
      const top = document.createNode('to_engine_axes').setRotation(turn);
      scene.listChildren().forEach((child) => top.addChild(child));
      scene.addChild(top);
    }
  }
  const ship = recipe.ship && buildShip(recipe.ship, partsAtRest(document, source), turner(recipe.forward ?? '-Z'));
  const lods = findLods(document, recipe.lodScreenHeights);
  const { files, report: textures } = await cookTextures(document, recipe);

  const io = await newIO(), outputs = new Map();
  const [gltf, astc] = [`${name}.glb`, files && `${name}.astc.glb`];
  for (const [file, format] of files ? [[gltf, 'bc7'], [astc, 'astc']] : [[gltf]]) {
    if (format) useTextures(document, files[format]);
    outputs.set(file, await io.writeBinary(document));
  }
  outputs.set(`${name}.model.ron`, new TextEncoder().encode(manifestText({ gltf, astc, lods, ship })));

  // From here on, only what was written counts.
  const written = await io.readBinary(outputs.get(gltf));
  const after = count(written), extra = turn ? document.getRoot().listScenes().length : 0;
  after.nodes -= extra;
  const lost = Object.keys(before).filter((k) => before[k] !== after[k]).map((k) => `${k}: ${before[k]} became ${after[k]}`);
  const left = glbJson(outputs.get(gltf)).extensionsRequired ?? [];
  if (left.some((e) => REMOVED.includes(e))) lost.push(`still needs ${left}`);
  if (lost.length) throw new CookError(`${name}: something was lost. ${lost.join('; ')}`);
  const poses = comparePoses(source, new Poser(written));
  if (!(poses.millimetres <= TOLERANCE_MM)) {
    throw new CookError(`${name}: a vertex moved ${poses.millimetres.toFixed(3)} mm (${poses.where}); at most ${TOLERANCE_MM} mm is allowed`);
  }

  const sum = (key) => textures.reduce((total, t) => total + t[key], 0);
  const report = {
    name,
    source: { file: basename(recipe.source), bytes: fileSize, unzippedBytes: unzippedSize, ...before },
    cooked: Object.fromEntries([...outputs].map(([file, bytes]) => [file, { bytes: bytes.length, sha256: createHash('sha256').update(bytes).digest('hex') }])),
    kept: 'every node, mesh, vertex, material, texture, skin, joint, animation and face shape',
    largestMove: { millimetres: +poses.millimetres.toFixed(6), where: poses.where, posesCompared: poses.poses, allowed: TOLERANCE_MM },
    detailLevels: lods.map((l) => ({ nodes: l.nodes.length, minScreenHeight: l.min_screen_height })),
    textureMemory: { bytes: sum('gpuBytes'), bytesUncompressed: sum('gpuBytesUncompressed') },
    textures,
    ...(ship && { ship: rounded(ship.report) }),
    warnings,
  };
  if (writePoses) {
    outputs.set(`${name}.poses.json`, new TextEncoder().encode(expectedPoses(source, { ...before, allowed: TOLERANCE_MM })));
  }
  outputs.set(`${name}.report.json`, new TextEncoder().encode(`${JSON.stringify(report, null, 2)}\n`));
  if ([...outputs.keys()].some((file) => resolve(out, file) === resolve(recipe.source))) {
    throw new CookError(`${name}: this would overwrite the source; choose another --out`);
  }
  mkdirSync(out, { recursive: true });
  for (const [file, bytes] of outputs) {
    writeFileSync(join(out, file), bytes);
  }
  return { report, seconds: (performance.now() - started) / 1000, outputs };
}
