// The shared library of surfaces: scans with a text file each, cooked once and used by many models.
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import sharp from 'sharp';
import { CookError } from './read.mjs';
import { Pool, packImage } from './textures.mjs';

export const number = (low, high) => ({ ok: (v) => typeof v === 'number' && v >= low && v <= high, want: `a number from ${low} to ${high}` });
export const three = (low, high) => ({ ok: (v) => Array.isArray(v) && v.length === 3 && v.every(number(low, high).ok), want: `three numbers from ${low} to ${high}` });
const rising = (v) => Array.isArray(v) && v.length === 2 && v.every(number(0, 1).ok) && v[0] < v[1];
export const text = { ok: (v) => typeof v === 'string' && v.length > 0, want: 'some text' }, share = number(0, 1);
/** Every setting, what it may be, and whether it can be left out. A list of settings inside a setting is checked the same way. */
const SURFACE = {
  about: [text], scan: [{ ok: (v) => /^\w+$/.test(v), want: 'the name of a scan' }], size: [number(0.01, 100)],
  grain: [{ ok: (v) => v === 'u' || v === 'v', want: '"u" or "v"' }, true],
  boards: [{ ok: (v) => Array.isArray(v) && v.length > 0 && v.every(rising), want: 'a list of [from, to], each from 0 to 1 and rising' }, true],
  textureSize: [{ ok: (v) => Number.isInteger(v) && v >= 4 && v <= 4096 && v % 4 === 0, want: 'a multiple of 4 from 4 to 4096' }, true],
  color: [{ tint: [three(0, 10), true], saturation: [number(0, 4), true] }, true],
  roughness: [{ ok: rising, want: 'two rising numbers from 0 to 1' }, true], metal: [share, true],
  look: [{ variation: [share], wear: [share], wearColor: [three(0, 1)], grime: [share], soak: [share], patina: [share], patinaColor: [three(0, 1)], translucent: [share], untile: [{ ok: (v) => typeof v === 'boolean', want: 'true or false' }] }],
  variants: [{ ok: (v) => v !== null && typeof v === 'object' && !Array.isArray(v) && Object.keys(v).every((k) => /^\w+$/.test(k)), want: 'names, each with some settings of `look`' }, true],
};

/** Refuses, with `fail`, a value that breaks a rule. */
export function check(value, rules, at, fail) {
  if (value === null || typeof value !== 'object' || Array.isArray(value)) fail(`${at || 'the file'} must hold settings in { }`);
  const inside = (key) => (at ? `${at}.${key}` : key);
  for (const key of Object.keys(value)) if (!Object.hasOwn(rules, key)) fail(`unknown setting \`${inside(key)}\`. Use ${Object.keys(rules).join(', ')}`);
  for (const [key, [rule, optional]] of Object.entries(rules)) {
    if (value[key] === undefined) { if (!optional) fail(`\`${inside(key)}\` is missing`); continue; }
    if (!rule.want) check(value[key], rule, inside(key), fail);
    else if (!rule.ok(value[key])) fail(`\`${inside(key)}\` is ${JSON.stringify(value[key])}; it must be ${rule.want}`);
  }
}

/** Image, how it is stored, and where a model uses it. */
const MAPS = { color: 'color', normal: 'normal', orm: 'data' };

export function readSurface(folder, name) {
  const path = join(folder, `${name}.surface.json`), fail = (m) => { throw new CookError(`${path}: ${m}`); };
  if (!existsSync(path)) fail(`no such surface. There are: ${listSurfaces(folder).join(', ')}`);
  let surface;
  try { surface = JSON.parse(readFileSync(path, 'utf8')); } catch (error) { fail(error.message); }
  check(surface, SURFACE, '', fail);
  // What a variant leaves out is the surface's own.
  for (const [variant, look] of Object.entries(surface.variants ?? {})) check(look, Object.fromEntries(Object.entries(SURFACE.look[0]).map(([key, [rule]]) => [key, [rule, true]])), `variants.${variant}`, fail);
  return surface;
}

export const listSurfaces = (folder) => readdirSync(folder).filter((f) => f.endsWith('.surface.json')).map((f) => f.replace('.surface.json', '')).sort();

const linear = (v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
const srgb = (v) => (v <= 0.0031308 ? v * 12.92 : 1.055 * v ** (1 / 2.4) - 0.055);
const LINEAR = Float32Array.from({ length: 256 }, (_, i) => linear(i / 255));

/** Tint and saturation in linear light. */
function grade(data, { tint = [1, 1, 1], saturation = 1 } = {}) {
  for (let i = 0; i < data.length; i += 4) {
    const c = [LINEAR[data[i]], LINEAR[data[i + 1]], LINEAR[data[i + 2]]], gray = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    for (let k = 0; k < 3; k++) data[i + k] = Math.max(0, Math.min(255, Math.round(255 * srgb(Math.max(0, Math.min(1, (gray + (c[k] - gray) * saturation) * tint[k]))))));
  }
}

/** Cooks every surface in `folder` into `out` and returns a report with the memory of the whole set. */
export async function cookSurfaces(folder, out, { only, zstd = true } = {}) {
  mkdirSync(out, { recursive: true });
  const pool = new Pool(), report = { surfaces: {} }, kept = join(out, 'surfaces.report.json');
  // Compressing takes a minute or two, so a surface that hasn't changed is left as it is.
  let before = {};
  try { before = JSON.parse(readFileSync(kept, 'utf8')).surfaces; } catch { /* first time */ }
  try {
    for (const name of only ?? listSurfaces(folder)) {
      const surface = readSurface(folder, name), size = surface.textureSize ?? 1024;
      const hash = createHash('sha256').update(JSON.stringify([{ ...surface, about: null, look: null, variants: null }, zstd, 1]));
      for (const map of ['diff', 'nor', 'arm']) hash.update(existsSync(join(folder, 'scans', `${surface.scan}_${map}.webp`)) ? readFileSync(join(folder, 'scans', `${surface.scan}_${map}.webp`)) : '');
      const made = hash.digest('hex');
      if (before[name]?.made === made && Object.keys(MAPS).every((map) => ['bc7', 'astc'].every((f) => existsSync(join(out, `${name}_${map}.${f}.ktx2`))))) {
        report.surfaces[name] = before[name];
        continue;
      }
      const entry = report.surfaces[name] = { made, size, bytes: 0, bytesUncompressed: 0, files: 0 };
      const load = async (map, isColor) => {
        const path = join(folder, 'scans', `${surface.scan}_${map}.webp`);
        if (!existsSync(path)) throw new CookError(`${name}: no scan ${path}`);
        const { data, info } = await sharp(path, { ignoreIcc: !isColor }).toColourspace('srgb').ensureAlpha().raw().toBuffer({ resolveWithObject: true });
        for (let i = 3; i < data.length; i += 4) data[i] = 255;
        return { width: info.width, height: info.height, data: new Uint8Array(data) };
      };
      const [color, normal, orm] = await Promise.all([load('diff', true), load('nor'), load('arm')]);
      grade(color.data, surface.color);
      const [low, high] = surface.roughness ?? [0, 1];
      for (let i = 0; i < orm.data.length; i += 4) {
        orm.data[i + 1] = Math.round(255 * (low + (high - low) * (orm.data[i + 1] / 255)));
        if (surface.metal !== undefined) orm.data[i + 2] = Math.round(255 * surface.metal);
      }
      for (const [map, image] of Object.entries({ color, normal, orm })) {
        const packed = await packImage(pool, image, { kind: MAPS[map], size: [size, size], zstd });
        for (const format of ['bc7', 'astc']) writeFileSync(join(out, `${name}_${map}.${format}.ktx2`), packed[format]);
        entry.bytes += packed.report.gpuBytes;
        entry.bytesUncompressed += packed.report.gpuBytesUncompressed;
        entry.files += packed.bc7.length;
      }
    }
  } finally { await pool.close(); }
  for (const key of ['bytes', 'bytesUncompressed', 'files']) report[key] = Object.values(report.surfaces).reduce((sum, s) => sum + s[key], 0);
  writeFileSync(join(out, 'surfaces.report.json'), `${JSON.stringify(report, null, 2)}\n`);
  return report;
}

/** What the engine needs to know: the look, and how many metres one repeat runs along the grain in each texture direction. */
export const lookOf = ({ look, grain, size, variants }, variant) => ({ ...look, ...variants?.[variant], grain: grain === 'v' ? [0, size] : grain === 'u' ? [size, 0] : [0, 0] });

/**
 * Materials called `surface:<name>`, or `surface:<name>/<variant>`, take their pictures from the library.
 * The recipe says where that is: `{ "from": "../surfaces", "link": "surfaces" }`, the second as seen from the cooked model.
 */
export function surfaceUses(document, { surfaces, folder }) {
  const uses = [];
  document.getRoot().listMaterials().forEach((material, index) => {
    const match = /^surface:([\w-]+)(?:\/([\w-]+))?/.exec(material.getName());
    if (match) uses.push({ index, name: match[1], variant: match[2] });
  });
  if (!uses.length) return null;
  if (!surfaces?.from || !surfaces?.link) throw new CookError('materials named `surface:...` need `"surfaces": { "from": folder, "link": path from the cooked model }` in the recipe');
  const library = join(folder, surfaces.from), used = [...new Set(uses.map((u) => u.name))].sort();
  for (const use of uses) use.look = lookOf(readSurface(library, use.name), use.variant);
  return { uses, used, link: surfaces.link };
}

/** Writes links to the library's files into a finished .glb, which keeps its other pictures inside. */
export function linkSurfaces(glb, { uses, used, link }, format) {
  const view = new DataView(glb.buffer, glb.byteOffset), length = view.getUint32(12, true), json = JSON.parse(new TextDecoder().decode(glb.subarray(20, 20 + length)));
  for (const key of ['images', 'textures', 'samplers']) json[key] ??= [];
  const sampler = json.samplers.push({ magFilter: 9729, minFilter: 9987, wrapS: 10497, wrapT: 10497 }) - 1, texture = {};
  for (const name of used) for (const map of Object.keys(MAPS)) {
    const source = json.images.push({ uri: `${link}/${name}_${map}.${format}.ktx2`, mimeType: 'image/ktx2' }) - 1;
    texture[`${name}_${map}`] = json.textures.push({ source, sampler }) - 1;
  }
  for (const { index, name, look } of uses) {
    const material = json.materials[index], pbr = material.pbrMetallicRoughness ??= {};
    pbr.baseColorTexture = { index: texture[`${name}_color`] };
    pbr.metallicRoughnessTexture = { index: texture[`${name}_orm`] };
    delete pbr.metallicFactor;
    delete pbr.roughnessFactor;
    material.normalTexture = { index: texture[`${name}_normal`], scale: material.extras?.normalScale ?? 1 };
    material.occlusionTexture = { index: texture[`${name}_orm`] };
    // The renderer reads this: how the surface wears, gets dirty and gets wet.
    material.extras = { ...material.extras, surface: look };
  }
  const text = Buffer.from(JSON.stringify(json)), padded = Buffer.concat([text, Buffer.alloc((4 - (text.length % 4)) % 4, 0x20)]);
  const rest = glb.subarray(20 + length), head = Buffer.alloc(20);
  [0x46546c67, 2, 20 + padded.length + rest.length, padded.length, 0x4e4f534a].forEach((v, i) => head.writeUInt32LE(v, i * 4));
  return new Uint8Array(Buffer.concat([head, padded, rest]));
}
