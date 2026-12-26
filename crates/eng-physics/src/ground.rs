//! Ground made of heights on a grid of square cells.

use crate::*;

/// Heights in metres at the crossings of a grid of square cells, centred on the body's origin.
/// Between them the ground is flat triangles: each cell is cut from its low-x, low-z corner to the opposite one.
/// It is a surface, not a solid: nothing holds up what gets below it or past its border.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeightGround {
    /// Crossings along X, at least 4.
    pub columns: u32,
    /// Crossings along Z, at least 4.
    pub rows: u32,
    /// Metres between crossings.
    pub spacing: f32,
    /// Row by row: `heights[z * columns + x]`, x and z growing towards +X and +Z.
    pub heights: Vec<f32>,
}

/// Jolt's shapes reach at most 2000 m from their middle, and it adds a little to grids.
const REACH: f64 = 1950.0;
/// Finer than this the triangles are smaller than what Jolt can tell apart, metres.
const CLOSEST: f32 = 0.01;

impl Shape {
    /// Whether it is, or contains, the ground of a map.
    pub(crate) fn has_ground(&self) -> bool {
        match self {
            Shape::Ground(_) => true,
            Shape::Compound { parts } => parts.iter().any(|(_, part)| part.has_ground()),
            _ => false,
        }
    }
}

impl HeightGround {
    /// A square one. Asks `height` for every crossing, by its x and z in the body's space.
    pub fn from_fn(side: u32, spacing: f32, height: impl Fn(f64, f64) -> f64) -> Self {
        Self::rectangle(side, side, spacing, height)
    }

    /// Like [`HeightGround::from_fn`], but not square.
    pub fn rectangle(columns: u32, rows: u32, spacing: f32, height: impl Fn(f64, f64) -> f64) -> Self {
        let empty = Self { columns, rows, spacing, heights: Vec::new() };
        let [half_x, half_z] = empty.half();
        let at = |i: u32, half: f64| f64::from(i) * f64::from(spacing) - half;
        let places = (0..rows).flat_map(|z| (0..columns).map(move |x| (x, z)));
        Self { heights: places.map(|(x, z)| height(at(x, half_x), at(z, half_z)) as f32).collect(), ..empty }
    }

    /// From the middle to the border along X and Z, metres.
    pub fn half(&self) -> [f64; 2] {
        [self.columns, self.rows].map(|n| f64::from(n.saturating_sub(1)) * f64::from(self.spacing) / 2.0)
    }

    /// Height of the ground at x and z in the body's space, or `None` past the border.
    /// Jolt rounds heights to 1/65,000 of the difference between the highest and lowest.
    pub fn height(&self, x: f64, z: f64) -> Option<f64> {
        let [half_x, half_z] = self.half();
        if !(x.abs() <= half_x && z.abs() <= half_z) {
            return None;
        }
        let columns = self.columns as usize;
        let cell = |v: f64, half: f64, crossings: usize| {
            let v = (v + half) / f64::from(self.spacing);
            let i = (v as usize).min(crossings - 2);
            (i, v - i as f64)
        };
        let ((i, u), (j, v)) = (cell(x, half_x, columns), cell(z, half_z, self.rows as usize));
        let at = |i: usize, j: usize| f64::from(self.heights[j * columns + i]);
        let (near, far) = (at(i, j), at(i + 1, j + 1));
        Some(if u >= v {
            near + (at(i + 1, j) - near) * u + (far - at(i + 1, j)) * v
        } else {
            near + (at(i, j + 1) - near) * v + (far - at(i, j + 1)) * u
        })
    }

    /// Refuses holes, missing or impossible heights, and grids that Jolt can't take.
    pub fn check(&self) -> Result<(), PhysicsError> {
        let refuse = |message: String| Err(PhysicsError::Invalid(format!("height ground: {message}")));
        let Self { columns, rows, spacing, .. } = *self;
        if columns < 4 || rows < 4 {
            return refuse(format!("{columns} columns and {rows} rows; there must be at least 4 of each"));
        }
        if spacing.is_nan() || spacing < CLOSEST {
            return refuse(format!("spacing is {spacing} m; it must be at least {CLOSEST}"));
        }
        if self.half().iter().any(|half| *half > REACH) {
            return refuse(format!(
                "{columns} x {rows} crossings {spacing} m apart; the ground can be at most 3.9 km wide"
            ));
        }
        let wanted = u64::from(columns) * u64::from(rows);
        if self.heights.len() as u64 != wanted {
            return refuse(format!("{} heights; {columns} x {rows} needs {wanted}", self.heights.len()));
        }
        // NaN fails this too. Jolt would take its largest number for a hole.
        if let Some(i) = self.heights.iter().position(|h| h.is_nan() || f64::from(h.abs()) > REACH) {
            let (x, z) = (i as u32 % columns, i as u32 / columns);
            return refuse(format!("the height at x {x}, z {z} is {}; it must be within 1950 m of 0", self.heights[i]));
        }
        Ok(())
    }

    pub(crate) fn build(&self) -> Result<oxijolt::Shape, PhysicsError> {
        self.check()?;
        // Jolt only takes squares. The rest of the square is a hole, which it marks with its largest number. The holes
        // go evenly on both sides, or a long strip would reach further from the middle than Jolt allows.
        let side = self.columns.max(self.rows);
        let before = [side - self.columns, side - self.rows].map(|missing| missing / 2);
        let [half_x, half_z] = self.half();
        let start = |half: f64, before: u32| -(half + f64::from(before) * f64::from(self.spacing)) as f32;
        let settings = oxijolt::HeightFieldSettings::default()
            .offset(Vec3::new(start(half_x, before[0]), 0.0, start(half_z, before[1])).into())
            .scale(Vec3::new(self.spacing, 1.0, self.spacing).into())
            // With Jolt's default of 8 a steep place can be 1 cm off.
            .bits_per_sample(16);
        if self.columns == self.rows {
            // Without a copy: the largest square is 256 MB.
            return oxijolt::Shape::new_height_field(side, &self.heights, &settings).map_err(units::invalid);
        }
        let mut square = vec![f32::MAX; side as usize * side as usize];
        for (z, row) in self.heights.chunks(self.columns as usize).enumerate() {
            let first = (z + before[1] as usize) * side as usize + before[0] as usize;
            square[first..first + row.len()].copy_from_slice(row);
        }
        oxijolt::Shape::new_height_field(side, &square, &settings).map_err(units::invalid)
    }
}
