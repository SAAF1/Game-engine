use crate::AssetError;
use eng_core::Pose;
use eng_physics::HeightGround;
use image::{ColorType, ImageBuffer, ImageDecoder, ImageReader, Luma};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Ground whose heights are in a picture beside the manifest, one pixel for each crossing of the grid.
///
/// The picture is a PNG with 16 bits of grey. Black is `low` and white is `high`. Columns run towards +X and rows
/// towards +Z, so the top left pixel is the corner with the lowest x and z.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GroundFile {
    /// Relative to the manifest.
    pub file: PathBuf,
    /// Metres between crossings.
    pub spacing: f32,
    /// Height of black, metres.
    pub low: f32,
    /// Height of white, metres.
    pub high: f32,
    /// Where the middle of the ground is in the model.
    pub pose: Pose,
}

/// Pixels each way. A full square of this size takes 1 GB while it loads. Collisions keep
/// 245 MB of it, and the heights another 256 MB for as long as the model is kept.
const MOST: u32 = 8192;

fn small_enough(columns: u32, rows: u32) -> Result<(), String> {
    if columns.max(rows) > MOST {
        return Err(format!("is {columns} x {rows} pixels; ground can have at most {MOST} each way"));
    }
    Ok(())
}

impl GroundFile {
    /// `manifest` is the file that names this picture.
    pub fn read(&self, manifest: &Path) -> Result<HeightGround, AssetError> {
        let path = manifest.parent().unwrap_or(Path::new("")).join(&self.file);
        let fail = |message: String| AssetError { path: path.clone(), message };
        let reader = ImageReader::open(&path).and_then(ImageReader::with_guessed_format);
        let decoder = reader.map_err(|e| fail(e.to_string()))?.into_decoder().map_err(|e| fail(e.to_string()))?;
        // From the first bytes, before anything is unpacked.
        let (columns, rows) = decoder.dimensions();
        small_enough(columns, rows).map_err(fail)?;
        if decoder.color_type() != ColorType::L16 {
            return Err(fail(format!("has {:?} pixels; heights need 16 bits of grey (L16)", decoder.color_type())));
        }
        let mut grey = vec![0; decoder.total_bytes() as usize];
        decoder.read_image(&mut grey).map_err(|e| fail(e.to_string()))?;
        let (low, range) = (f64::from(self.low), f64::from(self.high) - f64::from(self.low));
        let height = |two: &[u8]| (low + f64::from(u16::from_ne_bytes([two[0], two[1]])) / 65_535.0 * range) as f32;
        let heights = grey.chunks_exact(2).map(height).collect();
        drop(grey);
        let ground = HeightGround { columns, rows, spacing: self.spacing, heights };
        ground.check().map_err(|e| fail(e.to_string()))?;
        Ok(ground)
    }

    /// Writes `ground` as such a picture in the folder of `manifest`, and returns what the manifest should say.
    pub fn write(ground: &HeightGround, pose: Pose, manifest: &Path, file: &str) -> Result<Self, AssetError> {
        let path = manifest.parent().unwrap_or(Path::new("")).join(file);
        let fail = |message: String| AssetError { path: path.clone(), message };
        crate::check::inside("the picture", Path::new(file)).map_err(fail)?;
        ground.check().map_err(|e| fail(e.to_string()))?;
        small_enough(ground.columns, ground.rows).map_err(fail)?;
        let (low, high) = ground.heights.iter().fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(*v), h.max(*v)));
        // Flat ground still needs a range.
        let high = high.max(low + 1.0);
        let grey = |height: &f32| {
            ((f64::from(*height) - f64::from(low)) / (f64::from(high) - f64::from(low)) * 65_535.0).round() as u16
        };
        let pixels = ground.heights.iter().map(grey).collect();
        let picture: ImageBuffer<Luma<u16>, Vec<u16>> =
            ImageBuffer::from_vec(ground.columns, ground.rows, pixels).ok_or_else(|| fail("wrong size".into()))?;
        picture.save(&path).map_err(|e| fail(e.to_string()))?;
        Ok(Self { file: file.into(), spacing: ground.spacing, low, high, pose })
    }
}
