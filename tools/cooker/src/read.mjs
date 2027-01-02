// Reads .glb and .glb.gz. Stops early, with advice, on anything the cooker or Bevy can't handle.
import { readFileSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';
import { NodeIO } from '@gltf-transform/core';
import { ALL_EXTENSIONS } from '@gltf-transform/extensions';
import { MeshoptDecoder, MeshoptEncoder } from 'meshoptimizer';

/** Bevy 0.20.1 reads these itself. See the table in bevy_gltf's lib.rs. */
const BEVY_READS = new Set([
  'KHR_lights_punctual', 'KHR_materials_anisotropy', 'KHR_materials_clearcoat', 'KHR_materials_emissive_strength',
  'KHR_materials_ior', 'KHR_materials_specular', 'KHR_materials_transmission', 'KHR_materials_unlit',
  'KHR_materials_volume', 'KHR_texture_transform',
]);
/** The cooker turns these into plain glTF. */
const COOKER_REMOVES = new Set(['EXT_meshopt_compression', 'KHR_mesh_quantization', 'EXT_texture_webp']);
const IMAGES = new Set(['image/png', 'image/jpeg', 'image/webp']);
const ADVICE = {
  KHR_draco_mesh_compression: 'export it without Draco, or with meshopt',
  KHR_texture_basisu: 'its textures are already compressed for a different use; export PNG or WebP',
  KHR_meshopt_compression: 'export it with EXT_meshopt_compression',
};

export class CookError extends Error {}

export async function newIO() {
  await Promise.all([MeshoptDecoder.ready, MeshoptEncoder.ready]);
  return new NodeIO()
    .registerExtensions(ALL_EXTENSIONS)
    .registerDependencies({ 'meshopt.decoder': MeshoptDecoder, 'meshopt.encoder': MeshoptEncoder });
}

/** The JSON part of a .glb, without decoding the rest. */
export function glbJson(bytes) {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  if (bytes.length < 20 || view.getUint32(0, true) !== 0x46546c67) throw new CookError('not a .glb file');
  return JSON.parse(new TextDecoder().decode(bytes.subarray(20, 20 + view.getUint32(12, true))));
}

export function unzipped(bytes) {
  return bytes[0] === 0x1f && bytes[1] === 0x8b ? new Uint8Array(gunzipSync(bytes)) : bytes;
}

/** Returns the decoded document, its JSON and any warnings. */
export async function readModel(path) {
  const file = new Uint8Array(readFileSync(path));
  const bytes = unzipped(file);
  const fail = (message) => { throw new CookError(`${path}: ${message}`); };
  let json;
  try { json = glbJson(bytes); } catch (error) { fail(error.message); }

  for (const image of json.images ?? []) {
    if (image.uri !== undefined) fail(`image "${image.uri}" is outside the file; export with images inside`);
    if (!IMAGES.has(image.mimeType)) {
      fail(`image "${image.name ?? ''}" is ${image.mimeType}, which the cooker can't read; export PNG or WebP`);
    }
  }
  const warnings = [];
  const required = new Set(json.extensionsRequired);
  for (const name of new Set([...(json.extensionsUsed ?? []), ...required])) {
    if (BEVY_READS.has(name) || COOKER_REMOVES.has(name)) continue;
    if (required.has(name) || ADVICE[name]) fail(`uses ${name}, which Bevy 0.20.1 can't load; ${ADVICE[name] ?? 'export it without'}`);
    warnings.push(`${name} is kept, but Bevy 0.20.1 ignores it`);
  }
  const document = await (await newIO()).readBinary(bytes);
  return { document, fileSize: file.length, unzippedSize: bytes.length, warnings };
}

/** A .glb with another JSON part. */
function withJson(bytes, json) {
  const text = new TextEncoder().encode(JSON.stringify(json)), long = Math.ceil(text.length / 4) * 4, rest = bytes.subarray(20 + new DataView(bytes.buffer, bytes.byteOffset).getUint32(12, true));
  const made = new Uint8Array(20 + long + rest.length).fill(0x20), view = new DataView(made.buffer);
  made.set(bytes.subarray(0, 20));
  view.setUint32(8, made.length, true);
  view.setUint32(12, long, true);
  made.set(text, 20);
  made.set(rest, 20 + long);
  return made;
}

/** All triangles of a model where they stand in it, their corners one after the other: nine numbers each. */
export async function shapeIn(path) {
  const bytes = unzipped(new Uint8Array(readFileSync(path))), all = [];
  let json;
  try { json = glbJson(bytes); } catch (error) { throw new CookError(`${path}: ${error.message}`); }
  // Its looks are never read, so they may be anything.
  for (const key of ['images', 'textures', 'samplers', 'materials']) delete json[key];
  for (const mesh of json.meshes ?? []) for (const primitive of mesh.primitives) delete primitive.material;
  const document = await (await newIO()).readBinary(withJson(bytes, json));
  for (const node of document.getRoot().listNodes()) {
    const m = node.getWorldMatrix();
    for (const primitive of node.getMesh()?.listPrimitives() ?? []) {
      if (primitive.getMode() !== 4) continue;
      const places = primitive.getAttribute('POSITION'), order = primitive.getIndices()?.getArray(), count = order?.length ?? places.getCount(), p = [];
      for (let i = 0; i < count - (count % 3); i++) {
        places.getElement(order ? order[i] : i, p);
        for (const k of [0, 1, 2]) all.push(m[k] * p[0] + m[4 + k] * p[1] + m[8 + k] * p[2] + m[12 + k]);
      }
    }
  }
  return new Float64Array(all);
}
