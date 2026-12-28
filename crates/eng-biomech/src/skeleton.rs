//! Anthropometric 17-segment humanoid skeleton, forward kinematics, whole-body CoM, and momentum.
//!
//! Default adult body segment parameters follow **David A. Winter, *Biomechanics and Motor Control
//! of Human Movement* (4th ed., 2009, Table 4.1 & Fig. 4.1)** for a 1.75 m, 75.0 kg adult,
//! using right-handed Y-up coordinates (`+X` right, `+Y` up, `-Z` forward/north) and SI units.

use crate::error::{BiomechError, check_finite, check_positive, check_vec3_finite};
use crate::math::{quat_from_euler_xyz, quat_normalize, quat_slerp, quat_to_euler_xyz, world_inertia_mul};
use glam::{DQuat, DVec3};
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

/// Anatomical segments of the 17-bone humanoid hierarchy, ordered topologically (parent before child).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum BoneId {
    Pelvis = 0,
    Lumbar = 1,
    Thorax = 2,
    Neck = 3,
    Head = 4,
    LeftUpperArm = 5,
    LeftForearm = 6,
    LeftHand = 7,
    RightUpperArm = 8,
    RightForearm = 9,
    RightHand = 10,
    LeftThigh = 11,
    LeftShin = 12,
    LeftFoot = 13,
    RightThigh = 14,
    RightShin = 15,
    RightFoot = 16,
}

impl BoneId {
    /// Total number of anatomical segments.
    pub const COUNT: usize = 17;

    /// All 17 segments in strict topological order (every parent appears before all descendants).
    pub const ALL: [BoneId; Self::COUNT] = [
        BoneId::Pelvis,
        BoneId::Lumbar,
        BoneId::Thorax,
        BoneId::Neck,
        BoneId::Head,
        BoneId::LeftUpperArm,
        BoneId::LeftForearm,
        BoneId::LeftHand,
        BoneId::RightUpperArm,
        BoneId::RightForearm,
        BoneId::RightHand,
        BoneId::LeftThigh,
        BoneId::LeftShin,
        BoneId::LeftFoot,
        BoneId::RightThigh,
        BoneId::RightShin,
        BoneId::RightFoot,
    ];

    /// Zero-based topological array index (`0..17`).
    #[inline]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Anatomical parent bone (`None` only for [`BoneId::Pelvis`]).
    #[inline]
    pub const fn parent(self) -> Option<BoneId> {
        match self {
            BoneId::Pelvis => None,
            BoneId::Lumbar => Some(BoneId::Pelvis),
            BoneId::Thorax => Some(BoneId::Lumbar),
            BoneId::Neck => Some(BoneId::Thorax),
            BoneId::Head => Some(BoneId::Neck),
            BoneId::LeftUpperArm => Some(BoneId::Thorax),
            BoneId::LeftForearm => Some(BoneId::LeftUpperArm),
            BoneId::LeftHand => Some(BoneId::LeftForearm),
            BoneId::RightUpperArm => Some(BoneId::Thorax),
            BoneId::RightForearm => Some(BoneId::RightUpperArm),
            BoneId::RightHand => Some(BoneId::RightForearm),
            BoneId::LeftThigh => Some(BoneId::Pelvis),
            BoneId::LeftShin => Some(BoneId::LeftThigh),
            BoneId::LeftFoot => Some(BoneId::LeftShin),
            BoneId::RightThigh => Some(BoneId::Pelvis),
            BoneId::RightShin => Some(BoneId::RightThigh),
            BoneId::RightFoot => Some(BoneId::RightShin),
        }
    }
}

/// Anatomical joint angular limits in parent-local X-Y-Z Euler angles (radians).
///
/// Right-handed Y-up convention (`+X` right, `+Y` up, `-Z` forward):
/// - `x`: sagittal flexion/extension (positive swings hanging limbs forward toward `-Z`, leans spine back).
/// - `y`: axial twist (positive turns left around `+Y`).
/// - `z`: frontal abduction/adduction / lateral bend.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct JointLimit {
    pub min_rad: DVec3,
    pub max_rad: DVec3,
}

impl JointLimit {
    /// Creates an anatomical joint limit from `(min_x, max_x)`, `(min_y, max_y)`, `(min_z, max_z)` in radians.
    pub const fn new(x: (f64, f64), y: (f64, f64), z: (f64, f64)) -> Self {
        Self { min_rad: DVec3::new(x.0, y.0, z.0), max_rad: DVec3::new(x.1, y.1, z.1) }
    }

    /// Validates that all bounds are finite, `min <= max`, and within `[-PI, PI]`.
    pub fn validate(&self, bone: BoneId) -> Result<(), BiomechError> {
        check_vec3_finite("joint_limit.min_rad", self.min_rad)?;
        check_vec3_finite("joint_limit.max_rad", self.max_rad)?;
        let checks = [
            ("x", self.min_rad.x, self.max_rad.x),
            ("y", self.min_rad.y, self.max_rad.y),
            ("z", self.min_rad.z, self.max_rad.z),
        ];
        for (axis, min, max) in checks {
            if min > max || min < -PI - 1e-6 || max > PI + 1e-6 {
                return Err(BiomechError::InvalidJointLimit { bone, axis, min, max });
            }
        }
        Ok(())
    }

    /// Clamps a local Euler angle vector to this joint's anatomical range of motion.
    #[inline]
    pub fn clamp_euler(&self, angles: DVec3) -> DVec3 {
        DVec3::new(
            angles.x.clamp(self.min_rad.x, self.max_rad.x),
            angles.y.clamp(self.min_rad.y, self.max_rad.y),
            angles.z.clamp(self.min_rad.z, self.max_rad.z),
        )
    }

    /// Clamps a local joint quaternion to this joint's anatomical range of motion.
    #[inline]
    pub fn clamp_quat(&self, q: DQuat) -> DQuat {
        quat_from_euler_xyz(self.clamp_euler(quat_to_euler_xyz(q)))
    }
}

/// Physical and geometric properties of a single anatomical body segment.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SegmentSpec {
    pub id: BoneId,
    pub parent: Option<BoneId>,
    /// Segment mass in kg.
    pub mass_kg: f64,
    /// Anthropometric mass fraction (`mass_kg / total_mass_kg`).
    pub mass_fraction: f64,
    /// Characteristic anatomical segment length in metres.
    pub length_m: f64,
    /// Proximal joint offset expressed in the parent segment's local frame (metres).
    pub joint_offset_in_parent: DVec3,
    /// Distal endpoint vector from proximal joint in this segment's local frame (metres).
    pub distal_offset_local: DVec3,
    /// Segment center of mass offset from proximal joint in this segment's local frame (metres).
    pub com_offset_local: DVec3,
    /// Winter proximal CoM ratio (`|com_offset_local| / length_m` along segment axis).
    pub com_ratio: f64,
    /// Principal moments of inertia about segment CoM `(Ixx, Iyy, Izz)` in kg·m².
    pub inertia_principal: DVec3,
    /// Anatomical joint range of motion (ignored for root `Pelvis`).
    pub joint_limit: JointLimit,
}

impl SegmentSpec {
    /// Validates physical invariants of this segment.
    pub fn validate(&self) -> Result<(), BiomechError> {
        check_positive("segment.mass_kg", self.mass_kg)?;
        check_positive("segment.mass_fraction", self.mass_fraction)?;
        check_positive("segment.length_m", self.length_m)?;
        check_vec3_finite("segment.joint_offset_in_parent", self.joint_offset_in_parent)?;
        check_vec3_finite("segment.distal_offset_local", self.distal_offset_local)?;
        check_vec3_finite("segment.com_offset_local", self.com_offset_local)?;
        check_finite("segment.com_ratio", self.com_ratio)?;
        if !(0.0..=1.0).contains(&self.com_ratio) {
            return Err(BiomechError::InvalidParameter {
                field: "segment.com_ratio",
                reason: format!("must be in [0, 1], got {}", self.com_ratio),
            });
        }
        check_positive("segment.inertia_principal.x", self.inertia_principal.x)?;
        check_positive("segment.inertia_principal.y", self.inertia_principal.y)?;
        check_positive("segment.inertia_principal.z", self.inertia_principal.z)?;
        self.joint_limit.validate(self.id)?;
        Ok(())
    }
}

/// Full 17-segment anthropometric humanoid skeleton specification.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SkeletonSpec {
    /// Standing stature (sole to vertex), metres.
    pub height_m: f64,
    /// Total whole-body mass, kg.
    pub total_mass_kg: f64,
    /// Standing pelvis height above ground (`y = 0`), metres.
    pub standing_pelvis_height_m: f64,
    /// All 17 segments indexed by [`BoneId::index`].
    pub segments: [SegmentSpec; BoneId::COUNT],
}

/// Winter (2009) Table 4.1 exact adult anthropometric mass fractions (sum = 1.0000).
const MASS_FRACTIONS: [f64; BoneId::COUNT] = [
    0.1420, // Pelvis
    0.1390, // Lumbar (abdomen)
    0.2160, // Thorax  -> Trunk total = 0.4970
    0.0120, // Neck
    0.0690, // Head    -> Head+Neck total = 0.0810
    0.0280, // LeftUpperArm
    0.0160, // LeftForearm
    0.0060, // LeftHand -> Left arm = 0.0500
    0.0280, // RightUpperArm
    0.0160, // RightForearm
    0.0060, // RightHand -> Right arm = 0.0500
    0.1000, // LeftThigh
    0.0465, // LeftShin
    0.0145, // LeftFoot -> Left leg = 0.1610
    0.1000, // RightThigh
    0.0465, // RightShin
    0.0145, // RightFoot -> Right leg = 0.1610
];

impl SkeletonSpec {
    /// Default adult humanoid calibrated to Winter (2009): height 1.75 m, mass 75.0 kg.
    pub fn adult_default() -> Self {
        Self::scaled(1.75, 75.0).expect("default adult Winter skeleton is valid")
    }

    /// Builds a dynamically similar anthropometric skeleton scaled to arbitrary stature (`height_m`)
    /// and body mass (`mass_kg`), with segment lengths proportional to `H`, masses proportional to
    /// `M`, and principal moments of inertia scaling rigorously as `M * H^2`.
    pub fn scaled(height_m: f64, mass_kg: f64) -> Result<Self, BiomechError> {
        check_positive("height_m", height_m)?;
        check_positive("mass_kg", mass_kg)?;
        if !(0.4..=3.0).contains(&height_m) {
            return Err(BiomechError::InvalidParameter {
                field: "height_m",
                reason: format!("expected human stature in [0.4, 3.0] m, got {height_m}"),
            });
        }
        if !(5.0..=400.0).contains(&mass_kg) {
            return Err(BiomechError::InvalidParameter {
                field: "mass_kg",
                reason: format!("expected human mass in [5.0, 400.0] kg, got {mass_kg}"),
            });
        }

        let h = height_m;
        let m = mass_kg;

        // Winter Fig. 4.1 segment length fractions of stature H:
        let l_pelvis = 0.055 * h;
        let l_lumbar = 0.095 * h;
        let l_thorax = 0.138 * h;
        let l_neck = 0.052 * h;
        let l_head = 0.130 * h;
        let l_upper_arm = 0.186 * h;
        let l_forearm = 0.146 * h;
        let l_hand = 0.108 * h;
        let l_thigh = 0.245 * h;
        let l_shin = 0.246 * h;
        let l_foot = 0.152 * h;
        let ankle_height = 0.039 * h;

        let hip_half_w = 0.0955 * h; // bi-trochanteric width = 0.191 H
        let shoulder_half_w = 0.129 * h; // biacromial breadth = 0.258 H
        let standing_pelvis_height_m = ankle_height + l_shin + l_thigh; // 0.530 H

        // Helper for cylindrical/ellipsoidal segment principal inertias using Winter radius of gyration
        // (rg_perp = transverse gyration ratio about CoM, rg_long = longitudinal axial ratio).
        let inertia_y_axis = |seg_m: f64, len: f64, rg_perp: f64, rg_long: f64| -> DVec3 {
            let i_perp = seg_m * (rg_perp * len) * (rg_perp * len);
            let i_long = seg_m * (rg_long * len) * (rg_long * len);
            DVec3::new(i_perp, i_long, i_perp)
        };
        // Foot primary axis runs along -Z (forward), so longitudinal axis is Z.
        let inertia_z_axis = |seg_m: f64, len: f64, rg_perp: f64, rg_long: f64| -> DVec3 {
            let i_perp = seg_m * (rg_perp * len) * (rg_perp * len);
            let i_long = seg_m * (rg_long * len) * (rg_long * len);
            DVec3::new(i_perp, i_perp, i_long)
        };

        let make = |id: BoneId,
                    length_m: f64,
                    joint_offset_in_parent: DVec3,
                    distal_offset_local: DVec3,
                    com_offset_local: DVec3,
                    com_ratio: f64,
                    inertia_principal: DVec3,
                    joint_limit: JointLimit| {
            let mf = MASS_FRACTIONS[id.index()];
            SegmentSpec {
                id,
                parent: id.parent(),
                mass_kg: m * mf,
                mass_fraction: mf,
                length_m,
                joint_offset_in_parent,
                distal_offset_local,
                com_offset_local,
                com_ratio,
                inertia_principal,
                joint_limit,
            }
        };

        // Note on Pelvis CoM: slightly above hip axis (+0.20 * l_pelvis) matching Winter/de Leva
        // sacral center so standing whole-body CoM lands right at ~56.5% of stature.
        let segments = [
            // 0: Pelvis (root)
            make(
                BoneId::Pelvis,
                l_pelvis,
                DVec3::ZERO,
                DVec3::new(0.0, l_pelvis, 0.0),
                DVec3::new(0.0, 0.20 * l_pelvis, 0.0),
                0.20,
                DVec3::new(
                    m * MASS_FRACTIONS[0] * (0.105 * h) * (0.105 * h),
                    m * MASS_FRACTIONS[0] * (0.120 * h) * (0.120 * h),
                    m * MASS_FRACTIONS[0] * (0.095 * h) * (0.095 * h),
                ),
                JointLimit::new((-PI, PI), (-PI, PI), (-PI, PI)),
            ),
            // 1: Lumbar (L5/S1 -> T12/L1)
            make(
                BoneId::Lumbar,
                l_lumbar,
                DVec3::new(0.0, l_pelvis, 0.0),
                DVec3::new(0.0, l_lumbar, 0.0),
                DVec3::new(0.0, 0.50 * l_lumbar, 0.0),
                0.50,
                DVec3::new(
                    m * MASS_FRACTIONS[1] * (0.105 * h) * (0.105 * h),
                    m * MASS_FRACTIONS[1] * (0.115 * h) * (0.115 * h),
                    m * MASS_FRACTIONS[1] * (0.095 * h) * (0.095 * h),
                ),
                JointLimit::new((-0.95, 0.45), (-0.52, 0.52), (-0.45, 0.45)),
            ),
            // 2: Thorax (T12/L1 -> C7/T1)
            make(
                BoneId::Thorax,
                l_thorax,
                DVec3::new(0.0, l_lumbar, 0.0),
                DVec3::new(0.0, l_thorax, 0.0),
                DVec3::new(0.0, 0.50 * l_thorax, 0.0),
                0.50,
                DVec3::new(
                    m * MASS_FRACTIONS[2] * (0.125 * h) * (0.125 * h),
                    m * MASS_FRACTIONS[2] * (0.130 * h) * (0.130 * h),
                    m * MASS_FRACTIONS[2] * (0.110 * h) * (0.110 * h),
                ),
                JointLimit::new((-0.55, 0.35), (-0.65, 0.65), (-0.40, 0.40)),
            ),
            // 3: Neck
            make(
                BoneId::Neck,
                l_neck,
                DVec3::new(0.0, l_thorax, 0.0),
                DVec3::new(0.0, l_neck, 0.0),
                DVec3::new(0.0, 0.50 * l_neck, 0.0),
                0.50,
                inertia_y_axis(m * MASS_FRACTIONS[3], l_neck, 0.36, 0.28),
                JointLimit::new((-0.70, 0.65), (-0.90, 0.90), (-0.55, 0.55)),
            ),
            // 4: Head
            make(
                BoneId::Head,
                l_head,
                DVec3::new(0.0, l_neck, 0.0),
                DVec3::new(0.0, l_head, 0.0),
                DVec3::new(0.0, 0.50 * l_head, 0.0),
                0.50,
                inertia_y_axis(m * MASS_FRACTIONS[4], l_head, 0.37, 0.32),
                JointLimit::new((-0.45, 0.45), (-0.55, 0.55), (-0.35, 0.35)),
            ),
            // 5: LeftUpperArm (Winter: com_ratio = 0.436, rg_cg = 0.322)
            make(
                BoneId::LeftUpperArm,
                l_upper_arm,
                DVec3::new(-shoulder_half_w, l_thorax, 0.0),
                DVec3::new(0.0, -l_upper_arm, 0.0),
                DVec3::new(0.0, -0.436 * l_upper_arm, 0.0),
                0.436,
                inertia_y_axis(m * MASS_FRACTIONS[5], l_upper_arm, 0.322, 0.140),
                JointLimit::new((-0.90, 2.95), (-1.40, 1.40), (-2.80, 0.55)),
            ),
            // 6: LeftForearm (Winter: com_ratio = 0.430, rg_cg = 0.303)
            make(
                BoneId::LeftForearm,
                l_forearm,
                DVec3::new(0.0, -l_upper_arm, 0.0),
                DVec3::new(0.0, -l_forearm, 0.0),
                DVec3::new(0.0, -0.430 * l_forearm, 0.0),
                0.430,
                inertia_y_axis(m * MASS_FRACTIONS[6], l_forearm, 0.303, 0.125),
                JointLimit::new((0.0, 2.53), (-1.45, 1.45), (-0.08, 0.08)),
            ),
            // 7: LeftHand (Winter: com_ratio = 0.506, rg_cg = 0.297)
            make(
                BoneId::LeftHand,
                l_hand,
                DVec3::new(0.0, -l_forearm, 0.0),
                DVec3::new(0.0, -l_hand, 0.0),
                DVec3::new(0.0, -0.506 * l_hand, 0.0),
                0.506,
                inertia_y_axis(m * MASS_FRACTIONS[7], l_hand, 0.297, 0.180),
                JointLimit::new((-1.25, 1.35), (-0.20, 0.20), (-0.55, 0.40)),
            ),
            // 8: RightUpperArm
            make(
                BoneId::RightUpperArm,
                l_upper_arm,
                DVec3::new(shoulder_half_w, l_thorax, 0.0),
                DVec3::new(0.0, -l_upper_arm, 0.0),
                DVec3::new(0.0, -0.436 * l_upper_arm, 0.0),
                0.436,
                inertia_y_axis(m * MASS_FRACTIONS[8], l_upper_arm, 0.322, 0.140),
                JointLimit::new((-0.90, 2.95), (-1.40, 1.40), (-0.55, 2.80)),
            ),
            // 9: RightForearm
            make(
                BoneId::RightForearm,
                l_forearm,
                DVec3::new(0.0, -l_upper_arm, 0.0),
                DVec3::new(0.0, -l_forearm, 0.0),
                DVec3::new(0.0, -0.430 * l_forearm, 0.0),
                0.430,
                inertia_y_axis(m * MASS_FRACTIONS[9], l_forearm, 0.303, 0.125),
                JointLimit::new((0.0, 2.53), (-1.45, 1.45), (-0.08, 0.08)),
            ),
            // 10: RightHand
            make(
                BoneId::RightHand,
                l_hand,
                DVec3::new(0.0, -l_forearm, 0.0),
                DVec3::new(0.0, -l_hand, 0.0),
                DVec3::new(0.0, -0.506 * l_hand, 0.0),
                0.506,
                inertia_y_axis(m * MASS_FRACTIONS[10], l_hand, 0.297, 0.180),
                JointLimit::new((-1.25, 1.35), (-0.20, 0.20), (-0.40, 0.55)),
            ),
            // 11: LeftThigh (Winter: com_ratio = 0.433, rg_cg = 0.323)
            make(
                BoneId::LeftThigh,
                l_thigh,
                DVec3::new(-hip_half_w, 0.0, 0.0),
                DVec3::new(0.0, -l_thigh, 0.0),
                DVec3::new(0.0, -0.433 * l_thigh, 0.0),
                0.433,
                inertia_y_axis(m * MASS_FRACTIONS[11], l_thigh, 0.323, 0.160),
                JointLimit::new((-0.52, 2.18), (-0.78, 0.78), (-0.80, 0.45)),
            ),
            // 12: LeftShin (Winter: com_ratio = 0.433, rg_cg = 0.302)
            make(
                BoneId::LeftShin,
                l_shin,
                DVec3::new(0.0, -l_thigh, 0.0),
                DVec3::new(0.0, -l_shin, 0.0),
                DVec3::new(0.0, -0.433 * l_shin, 0.0),
                0.433,
                inertia_y_axis(m * MASS_FRACTIONS[12], l_shin, 0.302, 0.125),
                JointLimit::new((-2.44, 0.0), (-0.18, 0.18), (-0.05, 0.05)),
            ),
            // 13: LeftFoot (Winter: com_ratio = 0.500 from heel to toe -> 0.25*L ahead of ankle; sole at -ankle_height)
            make(
                BoneId::LeftFoot,
                l_foot,
                DVec3::new(0.0, -l_shin, 0.0),
                DVec3::new(0.0, -ankle_height, -0.75 * l_foot),
                DVec3::new(0.0, -0.5 * ankle_height, -0.25 * l_foot),
                0.500,
                inertia_z_axis(m * MASS_FRACTIONS[13], l_foot, 0.475, 0.190),
                JointLimit::new((-0.85, 0.45), (-0.25, 0.25), (-0.40, 0.40)),
            ),
            // 14: RightThigh
            make(
                BoneId::RightThigh,
                l_thigh,
                DVec3::new(hip_half_w, 0.0, 0.0),
                DVec3::new(0.0, -l_thigh, 0.0),
                DVec3::new(0.0, -0.433 * l_thigh, 0.0),
                0.433,
                inertia_y_axis(m * MASS_FRACTIONS[14], l_thigh, 0.323, 0.160),
                JointLimit::new((-0.52, 2.18), (-0.78, 0.78), (-0.45, 0.80)),
            ),
            // 15: RightShin
            make(
                BoneId::RightShin,
                l_shin,
                DVec3::new(0.0, -l_thigh, 0.0),
                DVec3::new(0.0, -l_shin, 0.0),
                DVec3::new(0.0, -0.433 * l_shin, 0.0),
                0.433,
                inertia_y_axis(m * MASS_FRACTIONS[15], l_shin, 0.302, 0.125),
                JointLimit::new((-2.44, 0.0), (-0.18, 0.18), (-0.05, 0.05)),
            ),
            // 16: RightFoot
            make(
                BoneId::RightFoot,
                l_foot,
                DVec3::new(0.0, -l_shin, 0.0),
                DVec3::new(0.0, -ankle_height, -0.75 * l_foot),
                DVec3::new(0.0, -0.5 * ankle_height, -0.25 * l_foot),
                0.500,
                inertia_z_axis(m * MASS_FRACTIONS[16], l_foot, 0.475, 0.190),
                JointLimit::new((-0.85, 0.45), (-0.25, 0.25), (-0.40, 0.40)),
            ),
        ];

        let spec = Self { height_m, total_mass_kg: mass_kg, standing_pelvis_height_m, segments };
        spec.validate()?;
        Ok(spec)
    }

    /// Parses and validates a `SkeletonSpec` from RON text.
    pub fn from_ron(source: &str) -> Result<Self, BiomechError> {
        let spec: Self = ron::from_str(source)?;
        spec.validate()?;
        Ok(spec)
    }

    /// Serializes this `SkeletonSpec` to pretty RON text.
    pub fn to_ron(&self) -> Result<String, BiomechError> {
        Ok(ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())?)
    }

    /// Validates all anatomical, geometric, and mass conservation invariants.
    pub fn validate(&self) -> Result<(), BiomechError> {
        check_positive("height_m", self.height_m)?;
        check_positive("total_mass_kg", self.total_mass_kg)?;
        check_positive("standing_pelvis_height_m", self.standing_pelvis_height_m)?;

        let mut mass_sum = 0.0;
        let mut frac_sum = 0.0;
        for (idx, expected_bone) in BoneId::ALL.iter().enumerate() {
            let seg = &self.segments[idx];
            if seg.id != *expected_bone {
                return Err(BiomechError::MissingSegment(*expected_bone));
            }
            if seg.parent != expected_bone.parent() {
                return Err(BiomechError::InvalidHierarchy(format!(
                    "{:?} expected parent {:?}, got {:?}",
                    seg.id,
                    expected_bone.parent(),
                    seg.parent
                )));
            }
            if let Some(p) = seg.parent
                && p.index() >= idx
            {
                return Err(BiomechError::InvalidHierarchy(format!("parent {:?} must precede child {:?}", p, seg.id)));
            }
            seg.validate()?;
            mass_sum += seg.mass_kg;
            frac_sum += seg.mass_fraction;
        }

        if libm::fabs(mass_sum - self.total_mass_kg) > 1e-4 * self.total_mass_kg {
            return Err(BiomechError::MassSumMismatch { sum: mass_sum, expected: self.total_mass_kg });
        }
        if libm::fabs(frac_sum - 1.0) > 1e-4 {
            return Err(BiomechError::InvalidParameter {
                field: "segments.mass_fraction",
                reason: format!("mass fractions sum to {frac_sum:.6}, expected 1.0"),
            });
        }
        Ok(())
    }

    /// Returns the segment specification for `bone`.
    #[inline]
    pub fn segment(&self, bone: BoneId) -> &SegmentSpec {
        &self.segments[bone.index()]
    }

    /// Exact sum of all 17 segment masses (kg).
    pub fn segment_mass_sum(&self) -> f64 {
        self.segments.iter().map(|s| s.mass_kg).sum()
    }
}

/// Articulated humanoid pose and generalized joint velocities.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pose {
    /// World position of the root (`Pelvis`) proximal joint (metres).
    pub root_position: DVec3,
    /// World orientation of the root (`Pelvis`).
    pub root_rotation: DQuat,
    /// World linear velocity of the root (`Pelvis`) proximal joint (m/s).
    pub root_linear_velocity: DVec3,
    /// World angular velocity of the root (`Pelvis`) (rad/s).
    pub root_angular_velocity: DVec3,
    /// Local joint rotations relative to parent segment (`Pelvis` slot is identity).
    pub local_rotations: [DQuat; BoneId::COUNT],
    /// Local joint angular velocities in parent segment's frame (rad/s; `Pelvis` slot is zero).
    pub joint_angular_velocities: [DVec3; BoneId::COUNT],
}

impl Pose {
    /// Neutral upright standing pose with feet resting on `y = 0.0`, facing `-Z`.
    pub fn standing(spec: &SkeletonSpec) -> Self {
        Self {
            root_position: DVec3::new(0.0, spec.standing_pelvis_height_m, 0.0),
            root_rotation: DQuat::IDENTITY,
            root_linear_velocity: DVec3::ZERO,
            root_angular_velocity: DVec3::ZERO,
            local_rotations: [DQuat::IDENTITY; BoneId::COUNT],
            joint_angular_velocities: [DVec3::ZERO; BoneId::COUNT],
        }
    }

    /// Sets a joint's local rotation from parent-local `(x, y, z)` Euler angles in radians.
    pub fn set_joint_euler(&mut self, bone: BoneId, euler_rad: DVec3) {
        if bone == BoneId::Pelvis {
            self.root_rotation = quat_from_euler_xyz(euler_rad);
        } else {
            self.local_rotations[bone.index()] = quat_from_euler_xyz(euler_rad);
        }
    }

    /// Returns a copy of this pose with all non-root joint rotations clamped to anatomical limits.
    pub fn clamped_to_limits(&self, spec: &SkeletonSpec) -> Self {
        let mut out = self.clone();
        out.root_rotation = quat_normalize(out.root_rotation);
        for bone in BoneId::ALL {
            if bone != BoneId::Pelvis {
                let idx = bone.index();
                out.local_rotations[idx] = spec.segments[idx].joint_limit.clamp_quat(out.local_rotations[idx]);
            }
        }
        out
    }

    /// Blends deterministically between `self` and `other` at `alpha` in `[0, 1]`.
    pub fn blend(&self, other: &Self, alpha: f64) -> Self {
        let t = alpha.clamp(0.0, 1.0);
        let mut local_rotations = [DQuat::IDENTITY; BoneId::COUNT];
        let mut joint_angular_velocities = [DVec3::ZERO; BoneId::COUNT];
        for i in 0..BoneId::COUNT {
            local_rotations[i] = quat_slerp(self.local_rotations[i], other.local_rotations[i], t);
            joint_angular_velocities[i] = self.joint_angular_velocities[i].lerp(other.joint_angular_velocities[i], t);
        }
        Self {
            root_position: self.root_position.lerp(other.root_position, t),
            root_rotation: quat_slerp(self.root_rotation, other.root_rotation, t),
            root_linear_velocity: self.root_linear_velocity.lerp(other.root_linear_velocity, t),
            root_angular_velocity: self.root_angular_velocity.lerp(other.root_angular_velocity, t),
            local_rotations,
            joint_angular_velocities,
        }
    }
}

/// World-space kinematics of a single segment produced by forward kinematics.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SegmentWorldState {
    pub joint_pos: DVec3,
    pub end_pos: DVec3,
    pub com_pos: DVec3,
    pub rotation: DQuat,
    pub joint_velocity: DVec3,
    pub com_velocity: DVec3,
    pub angular_velocity: DVec3,
}

impl Default for SegmentWorldState {
    fn default() -> Self {
        Self {
            joint_pos: DVec3::ZERO,
            end_pos: DVec3::ZERO,
            com_pos: DVec3::ZERO,
            rotation: DQuat::IDENTITY,
            joint_velocity: DVec3::ZERO,
            com_velocity: DVec3::ZERO,
            angular_velocity: DVec3::ZERO,
        }
    }
}

/// World-space transforms and velocities of all 17 segments.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldTransforms {
    pub segments: [SegmentWorldState; BoneId::COUNT],
}

impl WorldTransforms {
    /// Returns the world-space state of `bone`.
    #[inline]
    pub fn get(&self, bone: BoneId) -> &SegmentWorldState {
        &self.segments[bone.index()]
    }
}

/// Whole-body center of mass position and velocity in world space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WholeBodyCoM {
    pub position: DVec3,
    pub velocity: DVec3,
    pub total_mass_kg: f64,
}

/// Whole-body linear momentum, centroidal angular momentum, and total kinetic energy.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WholeBodyMomentum {
    /// Total linear momentum `P = sum(m_i * v_com_i)`, kg·m/s.
    pub linear_kg_m_s: DVec3,
    /// Centroidal angular momentum about whole-body CoM, kg·m²/s.
    pub angular_about_com_kg_m2_s: DVec3,
    /// Total mechanical kinetic energy (translational + rotational), Joules.
    pub kinetic_energy_j: f64,
}

/// Evaluates exact rigid-body forward kinematics (positions, orientations, linear & angular
/// velocities) for all 17 anatomical segments using deterministic `libm` math.
pub fn compute_fk(spec: &SkeletonSpec, pose: &Pose) -> WorldTransforms {
    let mut segments = [SegmentWorldState::default(); BoneId::COUNT];

    for bone in BoneId::ALL {
        let idx = bone.index();
        let seg = &spec.segments[idx];

        let (joint_pos, rotation, joint_velocity, angular_velocity) = match seg.parent {
            None => {
                let rot = quat_normalize(pose.root_rotation);
                (pose.root_position, rot, pose.root_linear_velocity, pose.root_angular_velocity)
            }
            Some(parent_id) => {
                let p = segments[parent_id.index()];
                let r_offset = p.rotation * seg.joint_offset_in_parent;
                let j_pos = p.joint_pos + r_offset;
                let rot = quat_normalize(p.rotation * quat_normalize(pose.local_rotations[idx]));
                let j_vel = p.joint_velocity + p.angular_velocity.cross(r_offset);
                let omega = p.angular_velocity + p.rotation * pose.joint_angular_velocities[idx];
                (j_pos, rot, j_vel, omega)
            }
        };

        let r_com = rotation * seg.com_offset_local;
        let com_pos = joint_pos + r_com;
        let end_pos = joint_pos + rotation * seg.distal_offset_local;
        let com_velocity = joint_velocity + angular_velocity.cross(r_com);

        segments[idx] =
            SegmentWorldState { joint_pos, end_pos, com_pos, rotation, joint_velocity, com_velocity, angular_velocity };
    }

    WorldTransforms { segments }
}

/// Computes exact whole-body center of mass position and velocity from FK segment transforms.
pub fn whole_body_com(spec: &SkeletonSpec, transforms: &WorldTransforms) -> WholeBodyCoM {
    let mut weighted_pos = DVec3::ZERO;
    let mut weighted_vel = DVec3::ZERO;
    let mut total_mass = 0.0;

    for idx in 0..BoneId::COUNT {
        let m = spec.segments[idx].mass_kg;
        let s = &transforms.segments[idx];
        weighted_pos += s.com_pos * m;
        weighted_vel += s.com_velocity * m;
        total_mass += m;
    }

    let inv_m = if total_mass > 0.0 { 1.0 / total_mass } else { 0.0 };
    WholeBodyCoM { position: weighted_pos * inv_m, velocity: weighted_vel * inv_m, total_mass_kg: total_mass }
}

/// Computes exact whole-body linear momentum, centroidal angular momentum about CoM, and kinetic energy.
pub fn whole_body_momentum(spec: &SkeletonSpec, transforms: &WorldTransforms) -> WholeBodyMomentum {
    let com = whole_body_com(spec, transforms);
    let mut linear = DVec3::ZERO;
    let mut angular = DVec3::ZERO;
    let mut kinetic_energy = 0.0;

    for idx in 0..BoneId::COUNT {
        let seg = &spec.segments[idx];
        let s = &transforms.segments[idx];
        let p_i = s.com_velocity * seg.mass_kg;
        linear += p_i;

        let r_i = s.com_pos - com.position;
        let i_omega = world_inertia_mul(s.rotation, seg.inertia_principal, s.angular_velocity);
        angular += r_i.cross(p_i) + i_omega;

        let trans_ke = 0.5 * seg.mass_kg * s.com_velocity.length_squared();
        let rot_ke = 0.5 * s.angular_velocity.dot(i_omega);
        kinetic_energy += trans_ke + rot_ke;
    }

    WholeBodyMomentum { linear_kg_m_s: linear, angular_about_com_kg_m2_s: angular, kinetic_energy_j: kinetic_energy }
}
