//! Ground made of heights on a square grid.

use crate::*;

/// Heights in metres at the crossings of a square grid, centred on the body's origin.
/// Between them the ground is flat triangles: each cell is cut from its low-x, low-z corner to the opposite one.
/// It is a surface, not a solid: nothing holds up what gets below it or past its border.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeightGround {
    /// Crossings along each side, at least 4.
    pub side: u32,
    /// Metres between crossings.
    pub spacing: f32,
    /// Row by row: `heights[z * side + x]`, x and z growing towards +X and +Z.
    pub heights: Vec<f32>,
}

/// Jolt's shapes reach at most 2000 m from their middle, and it adds a little to grids.
const REACH: f64 = 1950.0;
/// Finer than this the triangles are smaller than what Jolt can tell apart, metres.
const CLOSEST: f32 = 0.01;

impl HeightGround {
    /// Asks `height` for every crossing, by its x and z in the body's space.
    pub fn from_fn(side: u32, spacing: f32, height: impl Fn(f64, f64) -> f64) -> Self {
        let half = Self { side, spacing, heights: Vec::new() }.half();
        let at = |i: u32| f64::from(i) * f64::from(spacing) - half;
        let heights = (0..side).flat_map(|z| (0..side).map(move |x| (x, z)));
        Self { side, spacing, heights: heights.map(|(x, z)| height(at(x), at(z)) as f32).collect() }
    }

    /// From the middle to the border, metres.
    pub fn half(&self) -> f64 {
        f64::from(self.side.saturating_sub(1)) * f64::from(self.spacing) / 2.0
    }

    /// Height of the ground at x and z in the body's space, or `None` past the border.
    /// Jolt rounds heights to 1/65,000 of the difference between the highest and lowest.
    pub fn height(&self, x: f64, z: f64) -> Option<f64> {
        let half = self.half();
        if !(x.abs() <= half && z.abs() <= half) {
            return None;
        }
        let cell = |v: f64| {
            let v = (v + half) / f64::from(self.spacing);
            let i = (v as usize).min(self.side as usize - 2);
            (i, v - i as f64)
        };
        let ((i, u), (j, v)) = (cell(x), cell(z));
        let at = |i: usize, j: usize| f64::from(self.heights[j * self.side as usize + i]);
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
        let (side, spacing) = (self.side, self.spacing);
        if side < 4 {
            return refuse(format!("side is {side}; it must be at least 4"));
        }
        if spacing.is_nan() || spacing < CLOSEST {
            return refuse(format!("spacing is {spacing} m; it must be at least {CLOSEST}"));
        }
        if self.half() > REACH {
            return refuse(format!("{side} crossings {spacing} m apart; the ground can be at most 3.9 km wide"));
        }
        let wanted = u64::from(side) * u64::from(side);
        if self.heights.len() as u64 != wanted {
            return refuse(format!("{} heights; {side} x {side} needs {wanted}", self.heights.len()));
        }
        // NaN fails this too. Jolt would take its largest number for a hole.
        if let Some(i) = self.heights.iter().position(|h| h.is_nan() || f64::from(h.abs()) > REACH) {
            let (x, z) = (i as u32 % side, i as u32 / side);
            return refuse(format!("the height at x {x}, z {z} is {}; it must be within 1950 m of 0", self.heights[i]));
        }
        Ok(())
    }

    pub(crate) fn build(&self) -> Result<oxijolt::Shape, PhysicsError> {
        self.check()?;
        let half = self.half() as f32;
        let settings = oxijolt::HeightFieldSettings::default()
            .offset(Vec3::new(-half, 0.0, -half).into())
            .scale(Vec3::new(self.spacing, 1.0, self.spacing).into())
            // With Jolt's default of 8 a steep place can be 1 cm off.
            .bits_per_sample(16);
        oxijolt::Shape::new_height_field(self.side, &self.heights, &settings).map_err(units::invalid)
    }
}
