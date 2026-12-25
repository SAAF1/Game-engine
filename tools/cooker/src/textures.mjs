// Turns every texture into KTX2 with mipmaps, once as BC7 (PC) and once as ASTC 4x4 (Mac).
import { existsSync, readFileSync } from 'node:fs';
import { availableParallelism } from 'node:os';
import { join } from 'node:path';
import { Worker } from 'node:worker_threads';
import * as zlib from 'node:zlib'; // by name, `zstdCompressSync` stops older Node versions without a clear message
import { ExtensionProperty, TextureInfo } from '@gltf-transform/core';
import { listTextureSlots } from '@gltf-transform/functions';
import * as ktx from 'ktx-parse';
import sharp from 'sharp';
import { mipmaps } from './mips.mjs';
import { CookError } from './read.mjs';

const COLOR_SLOTS = /^(baseColor|emissive|specularColor|sheenColor|diffuse)Texture$/;
const STRIP = 128;

/** Slots a recipe can fill, and how the material changes with it. */
const SLOTS = {
  baseColor: (m, t) => m.setBaseColorTexture(t),
  normal: (m, t) => m.setNormalTexture(t),
  occlusion: (m, t) => m.setOcclusionTexture(t),
  metallicRoughness: (m, t) => m.setMetallicRoughnessTexture(t).setMetallicFactor(1).setRoughnessFactor(1),
  emissive: (m, t) => m.setEmissiveTexture(t).setEmissiveFactor([1, 1, 1]),
};
const ALPHA_MODES = ['OPAQUE', 'MASK', 'BLEND'];

/** Adds separate image files to materials, as listed in the recipe. Returns `limits`, the most mipmaps for each limited texture, and `warnings`. */
export async function attachTextures(document, wanted, folder) {
  const materials = document.getRoot().listMaterials();
  const loaded = new Map(), limited = [];
  for (const [name, settings] of Object.entries(wanted ?? {})) {
    const matches = materials.filter((m) => m.getName() === name);
    const known = () => materials.map((m) => m.getName()).join(', ');
    if (!matches.length) throw new CookError(`textures: no material "${name}". The model has: ${known()}`);
    for (const [key, value] of Object.entries(settings)) {
      if (key === 'alphaMode') {
        if (!ALPHA_MODES.includes(value)) throw new CookError(`textures: ${name}.alphaMode must be one of ${ALPHA_MODES}`);
        matches.forEach((m) => m.setAlphaMode(value));
      } else if (key === 'alphaCutoff') {
        matches.forEach((m) => m.setAlphaCutoff(value));
      } else if (key === 'mipLevels') {
        if (!(Number.isInteger(value) && value >= 1)) throw new CookError(`textures: ${name}.mipLevels must be a whole number, 1 or more`);
        matches.forEach((m) => limited.push([m, value]));
      } else if (SLOTS[key]) {
        const path = join(folder, value);
        if (!existsSync(path)) throw new CookError(`textures: ${name}.${key}: no file ${path}`);
        if (!loaded.has(path)) {
          const image = new Uint8Array(readFileSync(path)), { format } = await sharp(image).metadata();
          if (!['png', 'jpeg', 'webp'].includes(format)) throw new CookError(`textures: ${path} is ${format}; use PNG, WebP or JPEG`);
          loaded.set(path, document.createTexture(value).setImage(image).setMimeType(`image/${format}`));
        }
        matches.forEach((m) => SLOTS[key](m, loaded.get(path)));
      } else {
        throw new CookError(`textures: ${name}.${key} isn't a slot. Use ${Object.keys(SLOTS).join(', ')}, alphaMode, alphaCutoff or mipLevels`);
      }
    }
    for (const mesh of document.getRoot().listMeshes()) for (const primitive of mesh.listPrimitives()) {
      if (matches.includes(primitive.getMaterial()) && !primitive.getAttribute('TEXCOORD_0')) {
        throw new CookError(`textures: mesh "${mesh.getName()}" uses material "${name}" but has no texture coordinates`);
      }
    }
  }
  // Only now, when every texture is in place. Extensions such as clearcoat hold textures of their own.
  const limits = new Map(), warnings = [], graph = document.getGraph();
  const parents = (property) => graph.listParentEdges(property).map((e) => e.getParent());
  for (const [material, levels] of limited) {
    const textures = document.getRoot().listTextures().filter((t) => parents(t).some((p) => p === material || (p instanceof ExtensionProperty && parents(p).includes(material))));
    if (!textures.length) warnings.push(`textures: ${material.getName()}.mipLevels does nothing, because the material has no textures`);
    // A shared texture gets the smallest limit of all its materials.
    for (const texture of textures) limits.set(texture, Math.min(levels, limits.get(texture) ?? Infinity));
  }
  return { limits, warnings };
}

/** A few threads that compress strips. Strips don't affect each other, so the result never depends on timing. */
export class Pool {
  #waiting = new Map(); #next = 0;
  constructor(size = availableParallelism()) {
    this.workers = Array.from({ length: size }, () => {
      const worker = new Worker(new URL('./encode-worker.mjs', import.meta.url));
      worker.on('message', ({ id, result, error }) => {
        const { resolve, reject } = this.#waiting.get(id);
        this.#waiting.delete(id);
        error ? reject(new Error(error)) : resolve(result);
      });
      worker.on('error', (error) => { for (const { reject } of this.#waiting.values()) reject(error); });
      return worker;
    });
  }
  run(job) {
    const id = this.#next++;
    return new Promise((resolve, reject) => {
      this.#waiting.set(id, { resolve, reject });
      this.workers[id % this.workers.length].postMessage({ id, job });
    });
  }
  close() { return Promise.all(this.workers.map((w) => w.terminate())); }
}

/** Repeats the edge until both sides are whole 4 x 4 blocks. */
function wholeBlocks({ width, height, data }) {
  const w = Math.ceil(width / 4) * 4, h = Math.ceil(height / 4) * 4;
  if (w === width && h === height) return { width, height, data };
  const out = new Uint8Array(w * h * 4);
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
    const from = (Math.min(y, height - 1) * width + Math.min(x, width - 1)) * 4;
    out.set(data.subarray(from, from + 4), (y * w + x) * 4);
  }
  return { width: w, height: h, data: out };
}

async function compress(pool, level, srgb, quality) {
  const { width, height, data } = wholeBlocks(level);
  const jobs = [];
  for (let y = 0; y < height; y += STRIP) {
    const rows = Math.min(STRIP, height - y);
    jobs.push(pool.run({ width, height: rows, data: data.slice(y * width * 4, (y + rows) * width * 4), srgb, quality }));
  }
  const strips = await Promise.all(jobs);
  const join = (key) => new Uint8Array(Buffer.concat(strips.map((s) => s[key])));
  return { bc7: join('bc7'), astc: join('astc'), squared: strips.reduce((sum, s) => sum + s.squared, 0), values: data.length };
}

function container(format, srgb, width, height, levels, zstd) {
  const bc7 = format === 'bc7';
  const file = ktx.createDefaultContainer();
  file.vkFormat = bc7 ? (srgb ? 146 : 145) : srgb ? 158 : 157;
  file.pixelWidth = width;
  file.pixelHeight = height;
  file.levelCount = levels.length;
  file.supercompressionScheme = zstd ? ktx.KHR_SUPERCOMPRESSION_ZSTD : ktx.KHR_SUPERCOMPRESSION_NONE;
  file.levels = levels.map((l) => ({ levelData: zstd ? new Uint8Array(zlib.zstdCompressSync(l)) : l, uncompressedByteLength: l.length }));
  const [description] = file.dataFormatDescriptor;
  Object.assign(description, {
    colorModel: bc7 ? 134 : 162, // KHR_DF_MODEL_BC7, KHR_DF_MODEL_ASTC
    transferFunction: srgb ? ktx.KHR_DF_TRANSFER_SRGB : ktx.KHR_DF_TRANSFER_LINEAR,
    texelBlockDimension: [3, 3, 0, 0],
    bytesPlane: [zstd ? 0 : 16, 0, 0, 0, 0, 0, 0, 0],
    samples: [{ channelType: 0, bitOffset: 0, bitLength: 127, samplePosition: [0, 0, 0, 0], sampleLower: 0, sampleUpper: 0xffffffff }],
  });
  file.keyValue = {};
  return ktx.write(file);
}

/** What a texture holds, decided by the materials that use it. */
function use(document, texture) {
  const slots = listTextureSlots(texture);
  const color = slots.filter((s) => COLOR_SLOTS.test(s)).length;
  if (color && color < slots.length) {
    throw new CookError(`texture "${texture.getName()}" is used both as color and as data (${slots}); split it`);
  }
  const kind = color || !slots.length ? 'color' : slots.every((s) => /normalTexture$/i.test(s)) ? 'normal' : 'data';
  const owners = document.getRoot().listMaterials().filter((m) => m.getBaseColorTexture() === texture);
  const masks = owners.filter((m) => m.getAlphaMode() === 'MASK');
  return { kind, alpha: owners.some((m) => m.getAlphaMode() !== 'OPAQUE'), cutoff: masks[0]?.getAlphaCutoff() };
}

/** Whole 4 x 4 blocks, because Bevy's graphics layer stops with an error on other sizes. */
export function cookedSize(width, height, largest = Infinity) {
  const scale = Math.min(1, largest / Math.max(width, height));
  const fit = (n) => Math.max(4, Math.round((n * scale) / 4) * 4);
  return [fit(width), fit(height)];
}

/** One image with its mipmaps, as a file for each format. */
export async function packImage(pool, image, { kind, cutoff, size, most, quality = 2, zstd = true }) {
  const srgb = kind === 'color', levels = mipmaps(image, { kind, cutoff, size, most }), [{ width, height }] = levels;
  const packed = await Promise.all(levels.map((level) => compress(pool, level, srgb, quality)));
  const file = (format) => container(format, srgb, width, height, packed.map((p) => p[format]), zstd);
  const squared = packed[0].squared / packed[0].values;
  return {
    bc7: file('bc7'), astc: file('astc'),
    report: {
      levels: levels.length,
      gpuBytes: packed.reduce((sum, p) => sum + p.bc7.length, 0),
      gpuBytesUncompressed: levels.reduce((sum, l) => sum + l.width * l.height * 4, 0),
      psnrDb: squared ? Math.round(100 * Math.log10(255 ** 2 / squared)) / 10 : null,
    },
  };
}

/**
 * Compresses all textures. Returns the files for each format and a report line for each texture.
 * The document itself still has its old images: `useTextures` swaps them.
 */
export async function cookTextures(document, { maxTextureSize, textureQuality = 2, zstd = true }, most = new Map()) {
  const textures = document.getRoot().listTextures();
  if (!textures.length) return { files: null, report: [] };
  const pool = new Pool(), files = { bc7: [], astc: [] }, report = [];
  try {
    for (const texture of textures) {
      const { kind, alpha, cutoff } = use(document, texture);
      // Normals and roughness are numbers, not colors, so a color profile must not change them.
      const source = sharp(texture.getImage(), { ignoreIcc: kind !== 'color' });
      const { width, height } = await source.metadata();
      const [w, h] = cookedSize(width, height, maxTextureSize);
      const data = new Uint8Array(await source.toColourspace('srgb').ensureAlpha().raw({ depth: 'uchar' }).toBuffer());
      if (!alpha) for (let i = 3; i < data.length; i += 4) data[i] = 255;

      const packed = await packImage(pool, { width, height, data }, { kind, cutoff, size: [w, h], most: most.get(texture), quality: textureQuality, zstd });
      for (const format of ['bc7', 'astc']) files[format].push(packed[format]);
      report.push({ name: texture.getName() || texture.getURI(), kind, source: [width, height], cooked: [w, h], ...packed.report });
    }
  } finally { await pool.close(); }

  // "Linear" without mipmaps would leave the new levels unused.
  const { MinFilter } = TextureInfo;
  for (const material of document.getRoot().listMaterials()) {
    for (const info of [material.getBaseColorTextureInfo(), material.getNormalTextureInfo(), material.getOcclusionTextureInfo(),
      material.getMetallicRoughnessTextureInfo(), material.getEmissiveTextureInfo()]) {
      if (info && info.getMinFilter() !== MinFilter.NEAREST) info.setMinFilter(MinFilter.LINEAR_MIPMAP_LINEAR);
    }
  }
  return { files, report };
}

export function useTextures(document, images) {
  document.getRoot().listTextures().forEach((t, i) => t.setImage(images[i]).setMimeType('image/ktx2').setURI(''));
}
