//! Anthropometric 17-segment humanoid skeleton, forward kinematics, CoM, and momentum.
//! Follows **Winter (2009), Table 4.1 & Fig. 4.1** in right-handed Y-up SI coordinates.

use crate::error::{BiomechError, check_positive, check_range, check_vec3_finite};
use crate::math::{quat_from_euler_xyz, quat_normalize, quat_slerp, quat_to_euler_xyz, world_inertia_mul, wrap_pi};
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
    pub const COUNT: usize = 17;
    pub const ALL: [BoneId; Self::COUNT] = [
        Self::Pelvis,
        Self::Lumbar,
        Self::Thorax,
        Self::Neck,
        Self::Head,
        Self::LeftUpperArm,
        Self::LeftForearm,
        Self::LeftHand,
        Self::RightUpperArm,
        Self::RightForearm,
        Self::RightHand,
        Self::LeftThigh,
        Self::LeftShin,
        Self::LeftFoot,
        Self::RightThigh,
        Self::RightShin,
        Self::RightFoot,
    ];
    #[inline]
    pub const fn index(self) -> usize {
        self as usize
    }
    #[inline]
    pub const fn parent(self) -> Option<BoneId> {
        use BoneId::*;
        match self {
            Pelvis => None,
            Lumbar | LeftThigh | RightThigh => Some(Pelvis),
            Thorax => Some(Lumbar),
            Neck | LeftUpperArm | RightUpperArm => Some(Thorax),
            Head => Some(Neck),
            LeftForearm => Some(LeftUpperArm),
            LeftHand => Some(LeftForearm),
            RightForearm => Some(RightUpperArm),
            RightHand => Some(RightForearm),
            LeftShin => Some(LeftThigh),
            LeftFoot => Some(LeftShin),
            RightShin => Some(RightThigh),
            RightFoot => Some(RightShin),
        }
    }
}

/// Parent-local X-Y-Z Euler angular limits (radians).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct JointLimit {
    pub min_rad: DVec3,
    pub max_rad: DVec3,
}

impl JointLimit {
    pub const fn new(x: (f64, f64), y: (f64, f64), z: (f64, f64)) -> Self {
        Self { min_rad: DVec3::new(x.0, y.0, z.0), max_rad: DVec3::new(x.1, y.1, z.1) }
    }
    pub fn validate(&self, bone: BoneId) -> Result<(), BiomechError> {
        check_vec3_finite("joint_limit.min_rad", self.min_rad)?;
        check_vec3_finite("joint_limit.max_rad", self.max_rad)?;
        for (axis, min, max) in [
            ("x", self.min_rad.x, self.max_rad.x),
            ("y", self.min_rad.y, self.max_rad.y),
            ("z", self.min_rad.z, self.max_rad.z),
        ] {
            if min > max || min < -PI - 1e-6 || max > PI + 1e-6 {
                return Err(BiomechError::InvalidJointLimit { bone, axis, min, max });
            }
        }
        Ok(())
    }
    #[inline]
    pub fn clamp_euler(&self, angles: DVec3) -> DVec3 {
        DVec3::new(
            angles.x.clamp(self.min_rad.x, self.max_rad.x),
            angles.y.clamp(self.min_rad.y, self.max_rad.y),
            angles.z.clamp(self.min_rad.z, self.max_rad.z),
        )
    }
    /// Clamps a local quaternion by evaluating both equivalent ZYX Euler branches and picking the
    /// closest clamped orientation, preventing sudden branch-aliasing snaps near `|y| = PI/2`.
    #[inline]
    pub fn clamp_quat(&self, q: DQuat) -> DQuat {
        let q = quat_normalize(q);
        let e1 = quat_to_euler_xyz(q);
        let e2 = DVec3::new(wrap_pi(e1.x + PI), wrap_pi(PI - e1.y), wrap_pi(e1.z + PI));
        let (q1, q2) = (quat_from_euler_xyz(self.clamp_euler(e1)), quat_from_euler_xyz(self.clamp_euler(e2)));
        if q.dot(q2).abs() > q.dot(q1).abs() { q2 } else { q1 }
    }
}

/// Physical and geometric properties of a single anatomical body segment.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SegmentSpec {
    pub id: BoneId,
    pub parent: Option<BoneId>,
    pub mass_kg: f64,
    pub mass_fraction: f64,
    pub length_m: f64,
    pub joint_offset_in_parent: DVec3,
    pub distal_offset_local: DVec3,
    pub com_offset_local: DVec3,
    pub com_ratio: f64,
    pub inertia_principal: DVec3,
    pub joint_limit: JointLimit,
}

impl SegmentSpec {
    pub fn validate(&self) -> Result<(), BiomechError> {
        check_positive("segment.mass_kg", self.mass_kg)?;
        check_positive("segment.mass_fraction", self.mass_fraction)?;
        check_positive("segment.length_m", self.length_m)?;
        check_vec3_finite("segment.joint_offset_in_parent", self.joint_offset_in_parent)?;
        check_vec3_finite("segment.distal_offset_local", self.distal_offset_local)?;
        check_vec3_finite("segment.com_offset_local", self.com_offset_local)?;
        check_range("segment.com_ratio", self.com_ratio, 0.0, 1.0)?;
        check_positive("segment.inertia_principal.x", self.inertia_principal.x)?;
        check_positive("segment.inertia_principal.y", self.inertia_principal.y)?;
        check_positive("segment.inertia_principal.z", self.inertia_principal.z)?;
        self.joint_limit.validate(self.id)
    }
}

/// Full 17-segment anthropometric humanoid skeleton specification.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SkeletonSpec {
    pub height_m: f64,
    pub total_mass_kg: f64,
    pub standing_pelvis_height_m: f64,
    pub segments: [SegmentSpec; BoneId::COUNT],
}

/// Winter (2009) Table 4.1 mass fractions (sum = 1.0000).
const MASS_FRACTIONS: [f64; BoneId::COUNT] = [
    0.1420, 0.1390, 0.2160, 0.0120, 0.0690, 0.0280, 0.0160, 0.0060, 0.0280, 0.0160, 0.0060, 0.1000, 0.0465, 0.0145,
    0.1000, 0.0465, 0.0145,
];

impl SkeletonSpec {
    /// Default adult humanoid (Winter 2009): height 1.75 m, mass 75.0 kg.
    pub fn adult_default() -> Self {
        Self::scaled(1.75, 75.0).expect("default adult Winter skeleton is valid")
    }

    /// Builds a dynamically similar skeleton (`L ~ H`, `m ~ M`, `I ~ M * H^2`).
    pub fn scaled(height_m: f64, mass_kg: f64) -> Result<Self, BiomechError> {
        check_range("height_m", height_m, 0.4, 3.0)?;
        check_range("mass_kg", mass_kg, 5.0, 400.0)?;
        let (h, m) = (height_m, mass_kg);
        let (l_p, l_l, l_t, l_n, l_hd) = (0.055 * h, 0.095 * h, 0.138 * h, 0.052 * h, 0.130 * h);
        let (l_ua, l_fa, l_ha) = (0.186 * h, 0.146 * h, 0.108 * h);
        let (l_th, l_sh, l_ft, ah) = (0.245 * h, 0.246 * h, 0.152 * h, 0.039 * h);
        let (hhw, shw) = (0.0955 * h, 0.129 * h);
        let pelvis_h = ah + l_sh + l_th;

        let mf = |b: BoneId| MASS_FRACTIONS[b.index()];
        let seg =
            |id: BoneId, len: f64, joff: DVec3, dist: DVec3, com: DVec3, cr: f64, ip: DVec3, l: [(f64, f64); 3]| {
                SegmentSpec {
                    id,
                    parent: id.parent(),
                    mass_kg: m * mf(id),
                    mass_fraction: mf(id),
                    length_m: len,
                    joint_offset_in_parent: joff,
                    distal_offset_local: dist,
                    com_offset_local: com,
                    com_ratio: cr,
                    inertia_principal: ip,
                    joint_limit: JointLimit::new(l[0], l[1], l[2]),
                }
            };
        let (v, z) = (|y| DVec3::new(0.0, y, 0.0), DVec3::ZERO);
        let cyl_y = |id: BoneId, len: f64, rp: f64, rl: f64| {
            let sm = m * mf(id);
            let (ip, il) = (sm * (rp * len) * (rp * len), sm * (rl * len) * (rl * len));
            DVec3::new(ip, il, ip)
        };
        let trk = |id: BoneId, len: f64, joff: DVec3, cr: f64, r: [f64; 3], l: [(f64, f64); 3]| {
            let sm = m * mf(id);
            let ip =
                DVec3::new(sm * (r[0] * h) * (r[0] * h), sm * (r[1] * h) * (r[1] * h), sm * (r[2] * h) * (r[2] * h));
            seg(id, len, joff, v(len), v(cr * len), cr, ip, l)
        };
        let up = |id: BoneId, len: f64, joff: DVec3, rp: f64, rl: f64, l: [(f64, f64); 3]| {
            seg(id, len, joff, v(len), v(0.50 * len), 0.50, cyl_y(id, len, rp, rl), l)
        };
        let dn = |id: BoneId, len: f64, joff: DVec3, cr: f64, rp: f64, rl: f64, l: [(f64, f64); 3]| {
            seg(id, len, joff, v(-len), v(-cr * len), cr, cyl_y(id, len, rp, rl), l)
        };
        let ft = |id: BoneId, l: [(f64, f64); 3]| {
            let sm = m * mf(id);
            let (ip, il) = (sm * (0.475 * l_ft) * (0.475 * l_ft), sm * (0.190 * l_ft) * (0.190 * l_ft));
            let (dist, com) = (DVec3::new(0.0, -ah, -0.75 * l_ft), DVec3::new(0.0, -0.5 * ah, -0.25 * l_ft));
            seg(id, l_ft, v(-l_sh), dist, com, 0.500, DVec3::new(ip, ip, il), l)
        };
        const L: [[(f64, f64); 3]; BoneId::COUNT] = [
            [(-PI, PI), (-PI, PI), (-PI, PI)],
            [(-0.95, 0.45), (-0.52, 0.52), (-0.45, 0.45)],
            [(-0.55, 0.35), (-0.65, 0.65), (-0.40, 0.40)],
            [(-0.70, 0.65), (-0.90, 0.90), (-0.55, 0.55)],
            [(-0.45, 0.45), (-0.55, 0.55), (-0.35, 0.35)],
            [(-0.90, 2.95), (-1.40, 1.40), (-2.80, 0.55)],
            [(0.0, 2.53), (-1.45, 1.45), (-0.08, 0.08)],
            [(-1.25, 1.35), (-0.20, 0.20), (-0.55, 0.40)],
            [(-0.90, 2.95), (-1.40, 1.40), (-0.55, 2.80)],
            [(0.0, 2.53), (-1.45, 1.45), (-0.08, 0.08)],
            [(-1.25, 1.35), (-0.20, 0.20), (-0.40, 0.55)],
            [(-0.52, 2.18), (-0.78, 0.78), (-0.80, 0.45)],
            [(-2.44, 0.0), (-0.18, 0.18), (-0.05, 0.05)],
            [(-0.85, 0.45), (-0.25, 0.25), (-0.40, 0.40)],
            [(-0.52, 2.18), (-0.78, 0.78), (-0.45, 0.80)],
            [(-2.44, 0.0), (-0.18, 0.18), (-0.05, 0.05)],
            [(-0.85, 0.45), (-0.25, 0.25), (-0.40, 0.40)],
        ];
        use BoneId::*;
        let segments = [
            trk(Pelvis, l_p, z, 0.20, [0.105, 0.120, 0.095], L[0]),
            trk(Lumbar, l_l, v(l_p), 0.50, [0.105, 0.115, 0.095], L[1]),
            trk(Thorax, l_t, v(l_l), 0.50, [0.125, 0.130, 0.110], L[2]),
            up(Neck, l_n, v(l_t), 0.36, 0.28, L[3]),
            up(Head, l_hd, v(l_n), 0.37, 0.32, L[4]),
            dn(LeftUpperArm, l_ua, DVec3::new(-shw, l_t, 0.0), 0.436, 0.322, 0.140, L[5]),
            dn(LeftForearm, l_fa, v(-l_ua), 0.430, 0.303, 0.125, L[6]),
            dn(LeftHand, l_ha, v(-l_fa), 0.506, 0.297, 0.180, L[7]),
            dn(RightUpperArm, l_ua, DVec3::new(shw, l_t, 0.0), 0.436, 0.322, 0.140, L[8]),
            dn(RightForearm, l_fa, v(-l_ua), 0.430, 0.303, 0.125, L[9]),
            dn(RightHand, l_ha, v(-l_fa), 0.506, 0.297, 0.180, L[10]),
            dn(LeftThigh, l_th, DVec3::new(-hhw, 0.0, 0.0), 0.433, 0.323, 0.160, L[11]),
            dn(LeftShin, l_sh, v(-l_th), 0.433, 0.302, 0.125, L[12]),
            ft(LeftFoot, L[13]),
            dn(RightThigh, l_th, DVec3::new(hhw, 0.0, 0.0), 0.433, 0.323, 0.160, L[14]),
            dn(RightShin, l_sh, v(-l_th), 0.433, 0.302, 0.125, L[15]),
            ft(RightFoot, L[16]),
        ];
        let spec = Self { height_m, total_mass_kg: mass_kg, standing_pelvis_height_m: pelvis_h, segments };
        spec.validate()?;
        Ok(spec)
    }

    pub fn from_ron(source: &str) -> Result<Self, BiomechError> {
        let spec: Self = ron::from_str(source)?;
        spec.validate()?;
        Ok(spec)
    }

    pub fn to_ron(&self) -> Result<String, BiomechError> {
        Ok(ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())?)
    }

    pub fn validate(&self) -> Result<(), BiomechError> {
        check_positive("height_m", self.height_m)?;
        check_positive("total_mass_kg", self.total_mass_kg)?;
        check_positive("standing_pelvis_height_m", self.standing_pelvis_height_m)?;
        let (mut mass_sum, mut frac_sum) = (0.0, 0.0);
        for (idx, expected) in BoneId::ALL.iter().enumerate() {
            let seg = &self.segments[idx];
            if seg.id != *expected {
                return Err(BiomechError::MissingSegment(*expected));
            }
            if seg.parent != expected.parent() {
                return Err(BiomechError::InvalidHierarchy(format!(
                    "{:?} expected parent {:?}, got {:?}",
                    seg.id,
                    expected.parent(),
                    seg.parent
                )));
            }
            seg.validate()?;
            mass_sum += seg.mass_kg;
            frac_sum += seg.mass_fraction;
        }
        if libm::fabs(mass_sum - self.total_mass_kg) > 1e-4 * self.total_mass_kg {
            return Err(BiomechError::MassSumMismatch { sum: mass_sum, expected: self.total_mass_kg });
        }
        for seg in &self.segments {
            let expected_frac = seg.mass_kg / self.total_mass_kg;
            if libm::fabs(seg.mass_fraction - expected_frac) > 1e-4 {
                return Err(BiomechError::InvalidParameter {
                    field: "segment.mass_fraction",
                    reason: format!(
                        "{:?} fraction {:.6} != mass/total {:.6}",
                        seg.id, seg.mass_fraction, expected_frac
                    ),
                });
            }
        }
        if libm::fabs(frac_sum - 1.0) > 1e-4 {
            return Err(BiomechError::InvalidParameter {
                field: "segments.mass_fraction",
                reason: format!("mass fractions sum to {frac_sum:.6}, expected 1.0"),
            });
        }
        Ok(())
    }

    #[inline]
    pub fn segment(&self, bone: BoneId) -> &SegmentSpec {
        &self.segments[bone.index()]
    }
    pub fn segment_mass_sum(&self) -> f64 {
        self.segments.iter().map(|s| s.mass_kg).sum()
    }
}

/// Articulated humanoid pose and generalized joint velocities.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pose {
    pub root_position: DVec3,
    pub root_rotation: DQuat,
    pub root_linear_velocity: DVec3,
    pub root_angular_velocity: DVec3,
    pub local_rotations: [DQuat; BoneId::COUNT],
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
    pub fn set_joint_euler(&mut self, bone: BoneId, euler_rad: DVec3) {
        let q = quat_from_euler_xyz(euler_rad);
        if bone == BoneId::Pelvis { self.root_rotation = q } else { self.local_rotations[bone.index()] = q }
    }
    pub fn clamped_to_limits(&self, spec: &SkeletonSpec) -> Self {
        let mut out = self.clone();
        out.root_rotation = quat_normalize(out.root_rotation);
        for i in 1..BoneId::COUNT {
            out.local_rotations[i] = spec.segments[i].joint_limit.clamp_quat(out.local_rotations[i]);
        }
        out
    }
    pub fn blend(&self, other: &Self, alpha: f64) -> Self {
        let t = if alpha.is_finite() { alpha.clamp(0.0, 1.0) } else { 0.0 };
        let local_rotations = std::array::from_fn(|i| quat_slerp(self.local_rotations[i], other.local_rotations[i], t));
        let joint_angular_velocities =
            std::array::from_fn(|i| self.joint_angular_velocities[i].lerp(other.joint_angular_velocities[i], t));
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldTransforms {
    pub segments: [SegmentWorldState; BoneId::COUNT],
}
impl WorldTransforms {
    #[inline]
    pub fn get(&self, bone: BoneId) -> &SegmentWorldState {
        &self.segments[bone.index()]
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WholeBodyCoM {
    pub position: DVec3,
    pub velocity: DVec3,
    pub total_mass_kg: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WholeBodyMomentum {
    pub linear_kg_m_s: DVec3,
    pub angular_about_com_kg_m2_s: DVec3,
    pub kinetic_energy_j: f64,
}

/// Evaluates deterministic rigid-body forward kinematics for all 17 segments.
pub fn compute_fk(spec: &SkeletonSpec, pose: &Pose) -> WorldTransforms {
    let mut segments = [SegmentWorldState::default(); BoneId::COUNT];
    for idx in 0..BoneId::COUNT {
        let seg = &spec.segments[idx];
        let (joint_pos, rotation, joint_velocity, angular_velocity) = match seg.parent {
            None => (
                pose.root_position,
                quat_normalize(pose.root_rotation),
                pose.root_linear_velocity,
                pose.root_angular_velocity,
            ),
            Some(parent_id) => {
                let p = segments[parent_id.index()];
                let r_off = p.rotation * seg.joint_offset_in_parent;
                (
                    p.joint_pos + r_off,
                    quat_normalize(p.rotation * quat_normalize(pose.local_rotations[idx])),
                    p.joint_velocity + p.angular_velocity.cross(r_off),
                    p.angular_velocity + p.rotation * pose.joint_angular_velocities[idx],
                )
            }
        };
        let r_com = rotation * seg.com_offset_local;
        segments[idx] = SegmentWorldState {
            joint_pos,
            end_pos: joint_pos + rotation * seg.distal_offset_local,
            com_pos: joint_pos + r_com,
            rotation,
            joint_velocity,
            com_velocity: joint_velocity + angular_velocity.cross(r_com),
            angular_velocity,
        };
    }
    WorldTransforms { segments }
}

pub fn whole_body_com(spec: &SkeletonSpec, transforms: &WorldTransforms) -> WholeBodyCoM {
    let (mut wp, mut wv, mut tm) = (DVec3::ZERO, DVec3::ZERO, 0.0);
    for idx in 0..BoneId::COUNT {
        let (m, s) = (spec.segments[idx].mass_kg, &transforms.segments[idx]);
        wp += s.com_pos * m;
        wv += s.com_velocity * m;
        tm += m;
    }
    let inv_m = if tm > 0.0 { 1.0 / tm } else { 0.0 };
    WholeBodyCoM { position: wp * inv_m, velocity: wv * inv_m, total_mass_kg: tm }
}

pub fn whole_body_momentum(spec: &SkeletonSpec, transforms: &WorldTransforms) -> WholeBodyMomentum {
    let com = whole_body_com(spec, transforms);
    let (mut linear, mut angular, mut ke) = (DVec3::ZERO, DVec3::ZERO, 0.0);
    for idx in 0..BoneId::COUNT {
        let (seg, s) = (&spec.segments[idx], &transforms.segments[idx]);
        let p_i = s.com_velocity * seg.mass_kg;
        let i_omega = world_inertia_mul(s.rotation, seg.inertia_principal, s.angular_velocity);
        linear += p_i;
        angular += (s.com_pos - com.position).cross(p_i) + i_omega;
        ke += 0.5 * seg.mass_kg * s.com_velocity.length_squared() + 0.5 * s.angular_velocity.dot(i_omega);
    }
    WholeBodyMomentum { linear_kg_m_s: linear, angular_about_com_kg_m2_s: angular, kinetic_energy_j: ke }
}
