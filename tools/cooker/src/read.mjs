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
