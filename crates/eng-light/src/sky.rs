//! Reading the sky the engine draws, blurred enough to light with.

use glam::Vec3;
use std::path::Path;

/// A small cube of colors around the world.
pub struct Sky {
    side: usize,
    texels: Vec<Vec3>,
}

/// Face directions of a cubemap file: which way its middle, its right and its bottom point.
const SIDES: [[Vec3; 3]; 6] = [
    [Vec3::X, Vec3::NEG_Z, Vec3::NEG_Y],
    [Vec3::NEG_X, Vec3::Z, Vec3::NEG_Y],
    [Vec3::Y, Vec3::X, Vec3::Z],
    [Vec3::NEG_Y, Vec3::X, Vec3::NEG_Z],
    [Vec3::Z, Vec3::X, Vec3::NEG_Y],
    [Vec3::NEG_Z, Vec3::NEG_X, Vec3::NEG_Y],
];

impl Sky {
    /// `file` is a `.reflections.ktx2` from the sky cooker. Takes the version `level` times halved.
    pub fn load(file: &Path, level: usize) -> Result<Self, String> {
        let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
        let long = |at: usize| u64::from_le_bytes(bytes[at..at + 8].try_into().unwrap()) as usize;
        // Three colors with one exponent, six faces, zstd.
        if (word(12), word(36), word(44)) != (123, 6, 2) {
            return Err(format!("{}: unexpected kind of file", file.display()));
        }
        let (side, at) = (word(20) >> level, 80 + level * 24);
        let data = zstd::decode_all(&bytes[long(at)..long(at) + long(at + 8)]).map_err(|e| e.to_string())?;
        let color = |word: &[u8]| from_shared(u32::from_le_bytes(word.try_into().unwrap()));
        Ok(Self { side, texels: data.chunks_exact(4).map(color).collect() })
    }

    pub fn at(&self, look: Vec3) -> Vec3 {
        // Cubemaps are left-handed.
        let look = Vec3::new(look.x, look.y, -look.z);
        let best = SIDES.iter().enumerate().max_by(|a, b| a.1[0].dot(look).total_cmp(&b.1[0].dot(look)));
        let (face, [middle, right, down]) = best.unwrap();
        let look = look / middle.dot(look);
        let cell = |along: &Vec3| {
            (((along.dot(look) + 1.0) / 2.0 * self.side as f32) as usize).min(self.side - 1)
        };
        self.texels[(face * self.side + cell(down)) * self.side + cell(right)]
    }
}

/// Three colors with one exponent (E5B9G9R9).
fn from_shared(bits: u32) -> Vec3 {
    let scale = 2f32.powi((bits >> 27) as i32 - 15 - 9);
    Vec3::new((bits & 511) as f32, (bits >> 9 & 511) as f32, (bits >> 18 & 511) as f32) * scale
}
