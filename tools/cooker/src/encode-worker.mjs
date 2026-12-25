// Compresses a strip of pixels once and returns it in both GPU formats.
import { dirname, join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { parentPort } from 'node:worker_threads';

const entry = fileURLToPath(import.meta.resolve('ktx2-encoder'));
const { default: load } = await import(pathToFileURL(join(dirname(entry), '../basis/basis_encoder.js')).href);
const quiet = () => {};
const basis = await load({ print: quiet, printErr: quiet });
basis.initializeBasis();
const FORMATS = basis.transcoder_texture_format;

function encode({ width, height, data, srgb, quality }) {
  const encoder = new basis.BasisEncoder();
  const packed = new Uint8Array(width * height * 2 + 65536);
  let size;
  try {
    encoder.setCreateKTX2File(true);
    encoder.setKTX2UASTCSupercompression(false);
    encoder.setUASTC(true);
    encoder.setPackUASTCFlags(quality);
    encoder.setPerceptual(srgb);
    encoder.setKTX2AndBasisSRGBTransferFunc(srgb);
    encoder.setMipGen(false);
    encoder.setStatusOutput(false);
    if (!encoder.setSliceSourceImage(0, data, width, height, basis.ldr_image_type.cRGBA32.value)) throw new Error('image refused');
    size = encoder.encode(packed);
  } finally { encoder.delete(); }
  if (!size) throw new Error('texture encoder failed');

  const file = new basis.KTX2File(packed.slice(0, size));
  try {
    if (!file.isValid() || !file.startTranscoding()) throw new Error('texture encoder wrote a bad file');
    const as = (format) => {
      const out = new Uint8Array(file.getImageTranscodedSizeInBytes(0, 0, 0, format.value));
      if (!file.transcodeImage(out, 0, 0, 0, format.value, 0, -1, -1)) throw new Error('transcoding failed');
      return out;
    };
    const bc7 = as(FORMATS.cTFBC7_RGBA), astc = as(FORMATS.cTFASTC_4x4_RGBA), back = as(FORMATS.cTFRGBA32);
    let squared = 0;
    for (let i = 0; i < back.length; i++) squared += (back[i] - data[i]) ** 2;
    return { bc7, astc, squared };
  } finally { file.close(); file.delete(); }
}

parentPort.on('message', ({ id, job }) => {
  try {
    const result = encode(job);
    parentPort.postMessage({ id, result }, [result.bc7.buffer, result.astc.buffer]);
  } catch (error) { parentPort.postMessage({ id, error: String(error.message ?? error) }); }
});
