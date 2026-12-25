#!/usr/bin/env node
// node tools/cooker/cook-surfaces.mjs [folder] [out]    Works from any folder.
import { fileURLToPath } from 'node:url';
import { cookSurfaces } from './src/surfaces.mjs';

const here = (path) => fileURLToPath(new URL(`../../${path}`, import.meta.url));
// `--where` only says which library would be cooked.
if (process.argv[2] === '--where') { console.log(here('assets/surfaces')); process.exit(); }
const [folder = here('assets/surfaces'), out = here('out/surfaces')] = process.argv.slice(2), started = performance.now(), mb = (b) => `${(b / 2 ** 20).toFixed(1)} MB`;
const report = await cookSurfaces(folder, out);
for (const [name, s] of Object.entries(report.surfaces)) console.log(`${name.padEnd(9)} ${s.size} px  ${mb(s.bytes)}`);
console.log(`whole set: ${mb(report.bytes)} of graphics memory, ${mb(report.bytesUncompressed)} uncompressed, ${mb(report.files)} on disk per format, ${((performance.now() - started) / 1000).toFixed(0)} s`);
