//! Reading, comparing, labelling and joining pictures.

use font8x8::UnicodeFonts;
use image::{Rgb, RgbImage, imageops};
use std::path::{Path, PathBuf};

pub fn open(path: &Path) -> Result<RgbImage, String> {
    Ok(image::open(path).map_err(|e| format!("{}: {e}", path.display()))?.to_rgb8())
}

pub fn save(picture: &RgbImage, path: &Path) -> Result<(), String> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    }
    picture.save(path).map_err(|e| format!("{}: {e}", path.display()))?;
    println!("wrote {}", path.display());
    Ok(())
}

/// The PNG files in a folder, by name.
pub fn list(folder: &Path) -> Result<Vec<PathBuf>, String> {
    let entries = std::fs::read_dir(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let mut files: Vec<_> =
        entries.filter_map(|e| Some(e.ok()?.path())).filter(|p| p.extension().is_some_and(|e| e == "png")).collect();
    files.sort();
    Ok(files)
}

/// A pixel counts as changed when a color channel moves by more than this, of 255.
pub const PIXEL_TOLERANCE: u8 = 6;
/// A picture counts as changed when more than this share of its pixels did.
pub const PICTURE_TOLERANCE: f64 = 0.0005;
/// Far fewer pixels are enough if they changed by more than [`STRONG`], such as a distant sailor.
pub const STRONG_TOLERANCE: f64 = 0.00005;
const STRONG: u8 = 40;

pub struct Difference {
    /// Pixels that aren't exactly the same.
    pub different: u64,
    /// Share of changed pixels, 0 to 1.
    pub changed: f64,
    /// Share of pixels that changed by more than [`STRONG`].
    pub strong: f64,
    pub largest: u8,
    /// Changed pixels in bright red over a dim copy of the new picture.
    pub map: RgbImage,
}

impl Difference {
    pub fn matches(&self) -> bool {
        self.changed <= PICTURE_TOLERANCE && self.strong <= STRONG_TOLERANCE
    }
}

pub fn difference(before: &RgbImage, after: &RgbImage) -> Result<Difference, String> {
    if before.dimensions() != after.dimensions() {
        return Err(format!("different sizes: {:?} and {:?}", before.dimensions(), after.dimensions()));
    }
    let mut different = 0;
    let (mut changed, mut strong, mut largest) = (0u64, 0u64, 0);
    let mut map = after.clone();
    for ((old, new), out) in before.pixels().zip(after.pixels()).zip(map.pixels_mut()) {
        let by = (0..3).map(|i| old[i].abs_diff(new[i])).max().unwrap_or(0);
        largest = largest.max(by);
        different += (by > 0) as u64;
        if by > PIXEL_TOLERANCE {
            changed += 1;
            strong += (by > STRONG) as u64;
            *out = Rgb([255, 128u8.saturating_sub(by), 0]);
        } else {
            let grey = (new[0] as u16 + new[1] as u16 + new[2] as u16) / 9;
            *out = Rgb([grey as u8; 3]);
        }
    }
    let share = |count: u64| count as f64 / (before.width() as f64 * before.height() as f64).max(1.0);
    Ok(Difference { different, changed: share(changed), strong: share(strong), largest, map })
}

/// Height of the bar that [`grid`] puts above each picture.
const BAR: u32 = 24;

/// Labelled pictures in rows of `columns`. Each is shrunk to at most `width` pixels wide.
pub fn grid(pictures: &[(String, RgbImage)], columns: u32, width: u32) -> RgbImage {
    let small: Vec<_> = pictures
        .iter()
        .map(|(label, picture)| {
            if picture.width() <= width {
                return (label, picture.clone());
            }
            let height = (picture.height() as u64 * width as u64 / picture.width() as u64).max(1) as u32;
            (label, imageops::resize(picture, width, height, imageops::FilterType::Triangle))
        })
        .collect();
    let columns = columns.clamp(1, small.len().max(1) as u32);
    let cell_width = small.iter().map(|(_, p)| p.width()).max().unwrap_or(1);
    let cell_height = small.iter().map(|(_, p)| p.height()).max().unwrap_or(1) + BAR;
    let rows = (small.len() as u32).div_ceil(columns).max(1);
    let mut sheet = RgbImage::from_pixel(cell_width * columns, cell_height * rows, Rgb([24, 24, 28]));
    for (i, (label, picture)) in small.iter().enumerate() {
        let (x, y) = (i as u32 % columns * cell_width, i as u32 / columns * cell_height);
        write(&mut sheet, x + 4, y + 4, cell_width - 4, label);
        imageops::replace(&mut sheet, picture, x as i64, (y + BAR) as i64);
    }
    sheet
}

/// Letters are 16 pixels high. What doesn't fit in `width` is left out.
fn write(picture: &mut RgbImage, x: u32, y: u32, width: u32, text: &str) {
    for (i, letter) in text.chars().take((width / 16) as usize).enumerate() {
        let rows = font8x8::BASIC_FONTS.get(letter).unwrap_or([0xff; 8]);
        for (row, bits) in rows.iter().enumerate() {
            for column in (0..8).filter(|column| bits >> column & 1 == 1) {
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let at = (x + i as u32 * 16 + column * 2 + dx, y + row as u32 * 2 + dy);
                    if let Some(pixel) = picture.get_pixel_mut_checked(at.0, at.1) {
                        *pixel = Rgb([240, 240, 240]);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(color: [u8; 3]) -> RgbImage {
        RgbImage::from_pixel(100, 100, Rgb(color))
    }

    #[test]
    fn small_noise_passes_and_a_small_colored_object_does_not() {
        let before = plain([100, 100, 100]);
        let slight = difference(&before, &plain([104, 98, 100])).unwrap();
        assert!(slight.matches() && slight.different == 10_000, "a slight change must still be reported");
        let mut after = before.clone();
        (0..6).for_each(|x| after.put_pixel(x, 0, Rgb([130, 100, 100])));
        let found = difference(&before, &after).unwrap();
        assert!(!found.matches());
        assert_eq!((found.changed, found.largest), (0.0006, 30));
    }

    #[test]
    fn a_few_strongly_changed_pixels_are_enough() {
        let mut after = plain([100, 100, 100]);
        after.put_pixel(5, 5, Rgb([100, 100, 200]));
        assert!(!difference(&plain([100, 100, 100]), &after).unwrap().matches());
    }

    #[test]
    fn different_sizes_are_an_error() {
        assert!(difference(&plain([0; 3]), &RgbImage::new(50, 100)).is_err());
    }

    #[test]
    fn a_grid_has_room_for_everything_and_its_labels() {
        let pictures = vec![("a".to_owned(), plain([9; 3])), ("b".into(), plain([9; 3])), ("c".into(), plain([9; 3]))];
        let sheet = grid(&pictures, 2, 50);
        assert_eq!(sheet.dimensions(), (100, 2 * (50 + BAR)));
        assert!(sheet.enumerate_pixels().any(|(x, y, p)| x < 50 && y < BAR && p[0] > 200), "no label was drawn");
    }
}
