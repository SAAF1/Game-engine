// The whole job: read, change, write, read back, compare.
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, realpathSync, writeFileSync } from 'node:fs';
import { basename, dirname, join, resolve } from 'node:path';
import { dequantize } from '@gltf-transform/functions';
import { differences, snapshot } from './contents.mjs';
import { findLods, nameDrawnNodes } from './lods.mjs';
import { manifestText } from './manifest.mjs';
import { Poser, comparePoses, expectedPoses } from './poses.mjs';
import { CookError, glbJson, newIO, readModel } from './read.mjs';
import { attachTextures, cookTextures, useTextures } from './textures.mjs';

/** Fixed definition in docs/specs/M1-INTERFACES.md. */
const TOLERANCE_MM = 1;
const H = Math.SQRT1_2;
/** Turns the model's forward to the engine's -Z. Up stays +Y. */
const TURNS = { '-Z': null, '+Z': [0, 1, 0, 0], '+X': [0, H, 0, H], '-X': [0, -H, 0, H] };
const REMOVED = ['EXT_meshopt_compression', 'KHR_mesh_quantization', 'EXT_texture_webp'];
/** Marks our files, so that cooking never replaces anyone else's. */
const MADE_BY = 'Game-engine tools/cooker';
const RECIPE_KEYS = ['source', 'name', 'forward', 'textures', 'maxTextureSize', 'textureQuality', 'lodScreenHeights', 'zstd'];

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

/** Cooks one model into `out` and returns its report. Nothing is written if something was lost. */
export async function cook(recipe, out, { poses: writePoses } = {}) {
  const started = performance.now();
  if (!(recipe.forward === undefined || recipe.forward in TURNS)) {
    throw new CookError(`forward must be one of ${Object.keys(TURNS).join(', ')}`);
  }
  const turn = TURNS[recipe.forward ?? '-Z'];
  const name = recipe.name ?? basename(recipe.source).replace(/\.glb(\.gz)?$/, '');
  const { document, fileSize, unzippedSize, warnings } = await readModel(recipe.source);
  checkLimits(document);
  await attachTextures(document, recipe.textures, recipe.folder);
  warnings.push(...nameDrawnNodes(document).map((change) => `renamed for Bevy: ${change}`));
  const before = count(document), source = new Poser(document, turn), contents = snapshot(document);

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
  const lods = findLods(document, recipe.lodScreenHeights);
  const { files, report: textures } = await cookTextures(document, recipe);

  document.getRoot().getAsset().generator = MADE_BY;
  const io = await newIO(), outputs = new Map();
  const [gltf, astc] = [`${name}.glb`, files && `${name}.astc.glb`];
  for (const [file, format] of files ? [[gltf, 'bc7'], [astc, 'astc']] : [[gltf]]) {
    if (format) useTextures(document, files[format]);
    outputs.set(file, await io.writeBinary(document));
  }
  outputs.set(`${name}.model.ron`, new TextEncoder().encode(manifestText({ gltf, astc, lods })));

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

  const sum = (key) => textures.reduce((total, t) => total + t[key], 0);
  const report = {
    name,
    source: { file: basename(recipe.source), bytes: fileSize, unzippedBytes: unzippedSize, ...before },
    cooked: Object.fromEntries([...outputs].map(([file, bytes]) => [file, { bytes: bytes.length, sha256: createHash('sha256').update(bytes).digest('hex') }])),
    kept: 'every node, vertex and its data, triangle, material, texture link, skin, animation key and face shape',
    largestMove: { millimetres: +poses.millimetres.toFixed(6), where: poses.where, posesCompared: poses.poses, allowed: TOLERANCE_MM },
    detailLevels: lods.map((l) => ({ nodes: l.nodes.length, minScreenHeight: l.min_screen_height })),
    textureMemory: { bytes: sum('gpuBytes'), bytesUncompressed: sum('gpuBytesUncompressed') },
    textures,
    warnings,
  };
  if (writePoses) {
    outputs.set(`${name}.poses.json`, new TextEncoder().encode(expectedPoses(source, { ...before, allowed: TOLERANCE_MM, textures: textures.map((t) => ({ srgb: t.kind === 'color' })) })));
  }
  outputs.set(`${name}.report.json`, new TextEncoder().encode(`${JSON.stringify(report, null, 2)}\n`));
  mkdirSync(out, { recursive: true });
  for (const file of outputs.keys()) protect(join(out, file), recipe.source);
  for (const [file, bytes] of outputs) {
    writeFileSync(join(out, file), bytes);
  }
  return { report, seconds: (performance.now() - started) / 1000, outputs };
}
