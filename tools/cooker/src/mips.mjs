// Mipmaps, made here because Bevy makes none for PNG or WebP files.

const TO_LINEAR = Float32Array.from({ length: 256 }, (_, i) => {
  const c = i / 255;
  return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
});
const toSrgb = (c) => (c <= 0.0031308 ? c * 12.92 : 1.055 * c ** (1 / 2.4) - 0.055);
const byte = (c) => Math.max(0, Math.min(255, Math.round(c * 255)));

/** For each output pixel, which input pixels it covers and how much of each. */
function coverage(from, to) {
  return Array.from({ length: to }, (_, i) => {
    const start = (i * from) / to, end = ((i + 1) * from) / to, parts = [];
    for (let p = Math.floor(start); p < end - 1e-9; p++) {
      parts.push([p, (Math.min(end, p + 1) - Math.max(start, p)) / (end - start)]);
    }
    return parts;
  });
}

function shrink({ width, height, data }, toWidth, toHeight) {
  const across = coverage(width, toWidth), down = coverage(height, toHeight);
  const middle = new Float32Array(toWidth * height * 4), out = new Float32Array(toWidth * toHeight * 4);
  for (let y = 0; y < height; y++) for (let x = 0; x < toWidth; x++) for (const [p, w] of across[x]) {
    for (let c = 0; c < 4; c++) middle[(y * toWidth + x) * 4 + c] += data[(y * width + p) * 4 + c] * w;
  }
  for (let y = 0; y < toHeight; y++) for (const [p, w] of down[y]) for (let i = 0; i < toWidth * 4; i++) {
    out[y * toWidth * 4 + i] += middle[p * toWidth * 4 + i] * w;
  }
  return { width: toWidth, height: toHeight, data: out };
}

/** Share of pixels that a cut-out material would draw. */
function drawn(data, cutoff, scale = 1) {
  let count = 0;
  for (let i = 3; i < data.length; i += 4) if (data[i] * scale >= cutoff) count++;
  return count / (data.length / 4);
}

/**
 * All levels down to 1 x 1, as RGBA bytes.
 * - `color`: averaged in linear light and weighted by alpha, so hidden pixels don't bleed out.
 * - `normal`: unit length again at every level.
 * - `cutoff`: keeps the drawn share of a cut-out the same, so hair doesn't thin out with distance.
 * - `size`: size of the first level, if it should differ from the image.
 * - `most`: stop after this many levels. Neighbouring strands on a hair sheet merge in small ones.
 */
export function mipmaps({ width, height, data }, { kind, cutoff, size = [width, height], most = Infinity }) {
  const color = kind === 'color', normal = kind === 'normal';
  const work = new Float32Array(data.length);
  for (let i = 0; i < data.length; i += 4) {
    // The small number keeps the color of fully hidden areas.
    const alpha = data[i + 3] / 255, weight = color ? Math.max(alpha, 1e-4) : 1;
    for (let c = 0; c < 3; c++) {
      const v = data[i + c];
      work[i + c] = color ? TO_LINEAR[v] * weight : normal ? (v / 255) * 2 - 1 : v / 255;
    }
    work[i + 3] = color ? weight : alpha;
  }

  const same = size[0] === width && size[1] === height;
  const levels = same ? [{ width, height, data: new Uint8Array(data) }] : [];
  const goal = cutoff === undefined ? 0 : drawn(work, cutoff);
  let level = { width, height, data: work };
  while (!levels.length || (levels.length < most && (level.width > 1 || level.height > 1))) {
    level = levels.length
      ? shrink(level, Math.max(1, level.width >> 1), Math.max(1, level.height >> 1))
      : shrink(level, ...size);
    const from = level.data, to = new Uint8Array(from.length);
    let alphaScale = 1;
    if (cutoff !== undefined && goal > 0) {
      let low = 0, high = 16;
      for (let step = 0; step < 24; step++) {
        alphaScale = (low + high) / 2;
        if (drawn(from, cutoff, alphaScale) < goal) low = alphaScale; else high = alphaScale;
      }
      // At a few pixels it is often all or nothing. Take what is nearer, or thin hair turns into a sheet.
      const off = (scale) => Math.abs(drawn(from, cutoff, scale) - goal);
      alphaScale = off(low) < off(high) ? low : high;
    }
    for (let i = 0; i < from.length; i += 4) {
      if (normal) {
        const size = Math.hypot(from[i], from[i + 1], from[i + 2]) || 1;
        for (let c = 0; c < 3; c++) to[i + c] = byte((from[i + c] / size) * 0.5 + 0.5);
      } else {
        for (let c = 0; c < 3; c++) to[i + c] = byte(color ? toSrgb(from[i + c] / from[i + 3]) : from[i + c]);
      }
      to[i + 3] = byte(from[i + 3] * alphaScale);
    }
    levels.push({ width: level.width, height: level.height, data: to });
  }
  return levels;
}
