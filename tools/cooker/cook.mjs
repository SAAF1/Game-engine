#!/usr/bin/env node
import { parseArgs } from 'node:util';

const [major, minor] = process.versions.node.split('.').map(Number);
if (major < 22 || (major === 22 && minor < 15)) {
  console.error(`error: the cooker needs Node 22.15 or newer, and this is ${process.versions.node}. Get it from https://nodejs.org or with \`nvm install 22\`.`);
  process.exit(1);
}
// Loaded only now, because older versions can't even read these files.
const { cook, cookPieces, readRecipe } = await import('./src/cook.mjs');
const { CookError } = await import('./src/read.mjs');

const HELP = `node tools/cooker/cook.mjs <model.glb | model.glb.gz | recipe.cook.json | pieces.build.json>... [--out folder]
Writes <name>.glb, <name>.model.ron and <name>.report.json, plus <name>.astc.glb if the model has textures.
A .build.json gives <name>.pieces.ron too: the list of its pieces.
--poses also writes <name>.poses.json: where the source's vertices are, for the check in Bevy.`;

const { values, positionals } = parseArgs({
  allowPositionals: true,
  options: { out: { type: 'string', default: 'out/cooked' }, poses: { type: 'boolean' }, help: { type: 'boolean', short: 'h' } },
});
if (values.help || !positionals.length) {
  console.log(HELP);
  process.exit(values.help ? 0 : 1);
}
const mb = (bytes) => `${(bytes / 1e6).toFixed(1)} MB`;
for (const input of positionals) {
  try {
    if (input.endsWith('.build.json')) {
      const { name, pieces, fastenings, mass, said, picture, file } = await cookPieces(input, values.out), groups = Map.groupBy(pieces, (piece) => `${piece.name.split('/')[0]}, ${piece.of}`);
      console.log(`${name}: ${pieces.length} pieces, ${fastenings.length} fastenings, ${mass.toFixed(1)} kg -> ${file}`);
      for (const [group, { length }] of groups) console.log(`  ${length} ${group}`);
      said.forEach((line) => console.log(`  ${line}`));
      console.log(`  drawn: ${picture.levels.map((_, i) => `${picture.triangles[i]} triangles in ${picture.draws[i]} draw(s)`).join(', then ')}`);
      continue;
    }
    const { report: r, seconds } = await cook(readRecipe(input), values.out, { poses: values.poses });
    const files = Object.entries(r.cooked).filter(([f]) => f.endsWith('.glb')).map(([f, { bytes }]) => `${f} ${mb(bytes)}`);
    console.log(`${r.name}: ${mb(r.source.bytes)} -> ${files.join(', ')} in ${seconds.toFixed(1)} s`);
    console.log(`  ${r.source.vertices} vertices, ${r.source.triangles} triangles, ${r.source.lines ? `${r.source.lines} lines, ` : ''}${r.source.joints} joints, ${r.source.animations} animations, ${r.source.faceShapes} face shapes, ${r.detailLevels.length || 1} detail level(s)`);
    console.log(`  largest move ${r.largestMove.millimetres} mm over ${r.largestMove.posesCompared} poses (${r.largestMove.where})`);
    if (r.textures.length) console.log(`  ${r.textures.length} textures: ${mb(r.textureMemory.bytes)} of graphics memory, ${mb(r.textureMemory.bytesUncompressed)} if uncompressed`);
    if (r.ship) {
      const { shapes, massTonnes, tonnesAtDrawnWaterline, waterline, rightingArmMetres } = r.ship;
      console.log(`  ship: ${shapes.total} collision shapes (${shapes.walls} walls, ${shapes.decks} decks, ${shapes.ladders} ladder steps, ${shapes.posts} posts, ${shapes.ready} ready-made)`);
      console.log(`  ${massTonnes} t floats at y = ${waterline}; the drawn waterline needs ${tonnesAtDrawnWaterline} t; righting arm at 20 degrees ${rightingArmMetres[20]} m`);
    }
    r.warnings.forEach((w) => console.log(`  note: ${w}`));
  } catch (error) {
    console.error(error instanceof CookError ? `error: ${error.message}` : error);
    process.exitCode = 1;
  }
}
