use crate::error::MaterialError;
use crate::impact::{ContactShape, Impact};
use crate::profile::{EnvironmentState, MaterialClass, MaterialProfile};
use glam::{DVec2, DVec3};

/// Permanent plastic dent or crater recorded on a surface (used to drive visual vertex/displacement
/// updates without rebuilding dynamic Jolt triangle-mesh colliders).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DentPocket {
    pub position: DVec3,
    pub normal: DVec3,
    /// Permanent indentation depth into the surface, metres.
    pub depth_m: f64,
    /// Surface radius of the dent/crater rim, metres.
    pub radius_m: f64,
    /// Energy absorbed into permanent plastic deformation, Joules.
    pub plastic_energy_j: f64,
    /// Elastic rebound energy returned to the striker, Joules.
    pub rebound_energy_j: f64,
}

/// A single convex 2D polygon shard produced when a brittle panel (stone, brick, glass, ice) shatters.
///
/// Each shard is convex by construction (radial-ring sector), so it extrudes directly into a
/// Jolt convex hull collider with zero dynamic triangle-mesh dependency.
#[derive(Clone, Debug, PartialEq)]
pub struct BrittleFragment {
    /// Counter-clockwise convex 2D polygon vertices in panel local `(u, v)` coordinates, metres.
    pub polygon_uv: Vec<DVec2>,
    /// Panel thickness, metres.
    pub thickness_m: f64,
    /// Area centroid in local `(u, v)`, metres.
    pub centroid_uv: DVec2,
    /// Physical shard mass, kg.
    pub mass_kg: f64,
    /// Initial outward ejection velocity in local `(u, v, normal)` space, m/s.
    pub ejection_velocity: DVec3,
}

/// Unified physical outcome for an impact against a plate, panel, armor sheet, masonry wall, or ground patch.
#[derive(Clone, Debug, PartialEq)]
pub enum SurfaceOutcome {
    /// Below yield / fracture threshold: zero permanent deformation.
    ElasticRebound { peak_pressure_pa: f64, rebound_energy_j: f64 },
    /// Ductile metal plate plastically dented without tearing through.
    PlasticDent(DentPocket),
    /// Ductile metal plate perforated / torn through (`dent_depth >= thickness` or punch shear exceeded).
    DuctilePerforation { hole_radius_m: f64, residual_energy_j: f64 },
    /// Brittle stone/glass/ceramic suffered a localized surface chip without full panel shatter.
    BrittleChip { chip_depth_m: f64, chip_mass_kg: f64 },
    /// Brittle panel shattered into energy-scaled convex fragments centered on the impact point.
    BrittleShatter { total_fracture_area_m2: f64, fragments: Vec<BrittleFragment> },
    /// Granular/soft ground (mud, sand, snow) indented into a footprint/crater with displaced scatter.
    GranularCrater { depth_m: f64, radius_m: f64, displaced_mass_kg: f64 },
    /// Woven/tensile surface response summary (use `eng-cloth` for full membrane dynamics).
    WovenResponse { torn: bool, peak_tension_n_m: f64 },
}

/// Evaluates a physical impact against a flat panel/plate/surface of given `thickness_m`
/// and nominal panel extent `panel_size_uv` (`(width_m, height_m)`), returning the material-specific
/// real-physics response.
pub fn evaluate_surface_impact(
    profile: &MaterialProfile,
    env: EnvironmentState,
    impact: &Impact,
    thickness_m: f64,
    panel_size_uv: DVec2,
    impact_uv: DVec2,
) -> Result<SurfaceOutcome, MaterialError> {
    profile.validate()?;
    impact.validate()?;
    if !thickness_m.is_finite() || thickness_m <= 0.0 {
        return Err(MaterialError::InvalidGeometry("thickness_m must be finite and > 0"));
    }
    if !panel_size_uv.is_finite() || panel_size_uv.x <= 0.0 || panel_size_uv.y <= 0.0 {
        return Err(MaterialError::InvalidGeometry("panel_size_uv must be finite and > 0"));
    }
    if !impact_uv.is_finite() {
        return Err(MaterialError::InvalidImpact("impact_uv must be finite"));
    }
    if !env.wetness.is_finite() || !env.temperature_c.is_finite() {
        return Err(MaterialError::InvalidImpact("environment wetness and temperature_c must be finite"));
    }

    let eff = profile.effective(env);
    let energy_j = impact.normal_kinetic_energy_j();
    let e_rebound_max = energy_j * profile.restitution * profile.restitution;

    if energy_j <= 1e-12 {
        return Ok(SurfaceOutcome::ElasticRebound { peak_pressure_pa: 0.0, rebound_energy_j: 0.0 });
    }

    match profile.class {
        MaterialClass::Ductile => evaluate_ductile(profile, eff, impact, energy_j, e_rebound_max, thickness_m),
        MaterialClass::AnisotropicFibrous => {
            // For a broad wood plank/hull panel, use hardness indentation / punch-through when not modeled as a beam.
            evaluate_ductile(profile, eff, impact, energy_j, e_rebound_max, thickness_m)
        }
        MaterialClass::Brittle => {
            evaluate_brittle(eff, impact, energy_j, e_rebound_max, thickness_m, panel_size_uv, impact_uv)
        }
        MaterialClass::GranularSoft => evaluate_granular(eff, impact, energy_j, thickness_m),
        MaterialClass::WovenTensile => {
            let contact_len = match impact.shape {
                ContactShape::SharpEdge { blade_length_m, .. } => blade_length_m,
                ContactShape::BluntSphere { radius_m } => 2.0 * std::f64::consts::PI * radius_m,
                ContactShape::FlatFace { area_m2 } => 4.0 * libm::sqrt(area_m2),
            };
            let approx_force = energy_j / (0.05_f64.max(thickness_m));
            let peak_tension_n_m = approx_force / contact_len.max(1e-3);
            let limit_n_m = eff.ultimate_strength_pa * thickness_m;
            Ok(SurfaceOutcome::WovenResponse { torn: peak_tension_n_m >= limit_n_m, peak_tension_n_m })
        }
    }
}

fn evaluate_ductile(
    profile: &MaterialProfile,
    eff: crate::profile::EffectiveProperties,
    impact: &Impact,
    energy_j: f64,
    e_rebound_max: f64,
    thickness_m: f64,
) -> Result<SurfaceOutcome, MaterialError> {
    // Hertzian elastic peak pressure screening (for blunt sphere) or nominal impact pressure.
    // Yield begins when peak contact pressure reaches ~1.6 * sigma_y (Tabor / Johnson Contact Mechanics).
    let yield_pressure = 1.6 * eff.yield_strength_pa;
    let peak_pressure = estimate_hertz_peak_pressure(eff.youngs_modulus_pa, impact, energy_j);

    if peak_pressure < yield_pressure {
        return Ok(SurfaceOutcome::ElasticRebound { peak_pressure_pa: peak_pressure, rebound_energy_j: e_rebound_max });
    }

    // Energy available for permanent plastic work after elastic rebound.
    let elastic_limit_energy = elastic_threshold_energy(eff.youngs_modulus_pa, yield_pressure, impact.shape);
    let plastic_energy_j =
        (energy_j - elastic_limit_energy).max(0.0) * (1.0 - 0.5 * profile.restitution * profile.restitution);
    let rebound_energy_j = (energy_j - plastic_energy_j).max(0.0);

    // Solve Brinell/Meyer indentation volume: E_plastic = H * V_indent(h).
    let (depth_m, radius_m) = solve_indentation_geometry(impact.shape, plastic_energy_j, eff.hardness_pa);

    // Imperceptible micron-scale Hertzian micro-yielding (< 0.05 mm) is treated as elastic rebound
    // so gentle contact does not emit spurious dent pockets.
    if depth_m < 5.0e-5 {
        return Ok(SurfaceOutcome::ElasticRebound { peak_pressure_pa: peak_pressure, rebound_energy_j: e_rebound_max });
    }

    // Punch-through / perforation check: either indentation reaches thickness or shear plug energy is exceeded.
    // Textbook plate perforation energy (de Marre / shear-plug): E_perf = pi * d * t^2 * tau_u / 2 + H * pi * r^2 * t.
    let punch_r = radius_m.max(match impact.shape {
        ContactShape::BluntSphere { radius_m } => radius_m,
        ContactShape::FlatFace { area_m2 } => libm::sqrt(area_m2 / std::f64::consts::PI),
        ContactShape::SharpEdge { blade_length_m, .. } => 0.5 * blade_length_m,
    });
    let shear_plug_energy = std::f64::consts::PI * punch_r * thickness_m * thickness_m * eff.shear_strength_pa
        + 0.5 * eff.hardness_pa * std::f64::consts::PI * punch_r * punch_r * thickness_m;

    if depth_m >= thickness_m || energy_j >= shear_plug_energy {
        return Ok(SurfaceOutcome::DuctilePerforation {
            hole_radius_m: punch_r,
            residual_energy_j: (energy_j - shear_plug_energy).max(0.0),
        });
    }

    Ok(SurfaceOutcome::PlasticDent(DentPocket {
        position: impact.contact_point,
        normal: impact.surface_normal.normalize_or(DVec3::Y),
        depth_m,
        radius_m,
        plastic_energy_j,
        rebound_energy_j,
    }))
}

fn evaluate_brittle(
    eff: crate::profile::EffectiveProperties,
    impact: &Impact,
    energy_j: f64,
    e_rebound_max: f64,
    thickness_m: f64,
    panel_size_uv: DVec2,
    impact_uv: DVec2,
) -> Result<SurfaceOutcome, MaterialError> {
    let peak_pressure = estimate_hertz_peak_pressure(eff.youngs_modulus_pa, impact, energy_j);
    // Tensile ring stress around Hertzian contact is roughly `0.15 * p_max` (for nu ~ 0.25).
    let ring_tensile_stress = 0.15 * peak_pressure;

    // Minimum Griffith fracture energy to drive a through-thickness crack across a minimal 2-piece split.
    let min_crack_len = panel_size_uv.x.min(panel_size_uv.y);
    // Two newly created fracture faces per crack -> factor of 2 * G_c.
    let min_shatter_energy = 2.0 * eff.fracture_energy_j_m2 * thickness_m * min_crack_len;

    if ring_tensile_stress < eff.ultimate_strength_pa && energy_j < min_shatter_energy {
        return Ok(SurfaceOutcome::ElasticRebound { peak_pressure_pa: peak_pressure, rebound_energy_j: e_rebound_max });
    }

    // Localized surface chip if tensile stress exceeds strength but total energy is too small to split the panel.
    if energy_j < min_shatter_energy {
        let chip_vol = (energy_j / eff.hardness_pa).min(0.25 * thickness_m * impact.shape.initial_contact_area_m2());
        let chip_depth_m = libm::cbrt(chip_vol).min(0.5 * thickness_m);
        return Ok(SurfaceOutcome::BrittleChip { chip_depth_m, chip_mass_kg: chip_vol * eff.density_kg_m3 });
    }

    // Full Griffith-scaled radial + concentric ring shatter into convex polygon shards.
    // Logarithmic scaling keeps shard counts well-behaved across 3+ orders of magnitude of impact energy.
    let excess_ratio = (energy_j / min_shatter_energy).max(1.0);
    let ln_excess = libm::log(excess_ratio);
    let radial_spokes = libm::round(4.0 + 1.8 * ln_excess).clamp(4.0, 20.0) as usize;
    let ring_count = libm::floor(1.0 + 0.35 * ln_excess).clamp(1.0, 4.0) as usize;

    let half_w = 0.5 * panel_size_uv.x;
    let half_h = 0.5 * panel_size_uv.y;
    let center =
        DVec2::new(impact_uv.x.clamp(-0.9 * half_w, 0.9 * half_w), impact_uv.y.clamp(-0.9 * half_h, 0.9 * half_h));

    // Deterministic spoke angles (mild golden-ratio angular jitter, strictly increasing in [0, TAU)).
    let mut angles = Vec::with_capacity(radial_spokes);
    for i in 0..radial_spokes {
        let base = std::f64::consts::TAU * (i as f64) / (radial_spokes as f64);
        let jitter =
            0.18 * libm::sin((i as f64 + 1.0) * 2.399_963_229_728_653) * (std::f64::consts::TAU / radial_spokes as f64);
        let mut a = (base + jitter) % std::f64::consts::TAU;
        if a < 0.0 {
            a += std::f64::consts::TAU;
        }
        angles.push(a);
    }
    angles.sort_by(f64::total_cmp);

    // Panel corners with their polar angles from `center`, so the outermost ring covers 100% of the slab.
    let corners: Vec<(f64, DVec2)> = [
        DVec2::new(half_w, half_h),
        DVec2::new(-half_w, half_h),
        DVec2::new(-half_w, -half_h),
        DVec2::new(half_w, -half_h),
    ]
    .into_iter()
    .map(|pt| {
        let rel = pt - center;
        let mut a = libm::atan2(rel.y, rel.x);
        if a < 0.0 {
            a += std::f64::consts::TAU;
        }
        (a, pt)
    })
    .collect();

    let mut fragments = Vec::with_capacity(radial_spokes * ring_count);
    let mut total_crack_length = 0.0;
    let base_eject = (0.4 * impact.normal_speed_m_s()).clamp(0.5, 25.0);

    for i in 0..radial_spokes {
        let a0 = angles[i];
        let a1_raw = angles[(i + 1) % radial_spokes];
        let a1 = if i + 1 == radial_spokes { a1_raw + std::f64::consts::TAU } else { a1_raw };
        let d0 = DVec2::new(libm::cos(a0), libm::sin(a0));
        let d1 = DVec2::new(libm::cos(a1_raw), libm::sin(a1_raw));

        let r_max0 = ray_box_distance(center, d0, half_w, half_h);
        let r_max1 = ray_box_distance(center, d1, half_w, half_h);
        total_crack_length += r_max0;

        let mut sector_corners: Vec<(f64, DVec2)> = corners
            .iter()
            .filter_map(|&(ca, pt)| {
                let shifted = if ca < a0 { ca + std::f64::consts::TAU } else { ca };
                if shifted > a0 + 1e-9 && shifted < a1 - 1e-9 { Some((shifted, pt)) } else { None }
            })
            .collect();
        sector_corners.sort_by(|x, y| x.0.total_cmp(&y.0));

        for ring in 0..ring_count {
            let f_in = (ring as f64) / (ring_count as f64);
            let f_out = ((ring + 1) as f64) / (ring_count as f64);
            let r0_in = r_max0 * f_in;
            let r0_out = r_max0 * f_out;
            let r1_in = r_max1 * f_in;
            let r1_out = r_max1 * f_out;
            let is_outer = ring + 1 == ring_count;

            let mut polygon_uv = if ring == 0 {
                let mut v = vec![center, center + d0 * r0_out];
                if is_outer {
                    v.extend(sector_corners.iter().map(|&(_, pt)| pt));
                }
                v.push(center + d1 * r1_out);
                v
            } else {
                total_crack_length += ((center + d0 * r0_in) - (center + d1 * r1_in)).length();
                let mut v = vec![center + d0 * r0_in, center + d0 * r0_out];
                if is_outer {
                    v.extend(sector_corners.iter().map(|&(_, pt)| pt));
                }
                v.push(center + d1 * r1_out);
                v.push(center + d1 * r1_in);
                v
            };

            polygon_uv.dedup_by(|a, b| (*a - *b).length_squared() < 1e-12);
            if polygon_uv.len() > 2 && (polygon_uv[0] - polygon_uv[polygon_uv.len() - 1]).length_squared() < 1e-12 {
                polygon_uv.pop();
            }

            let area = polygon_area(&polygon_uv);
            if area <= 1e-9 {
                continue;
            }
            let centroid_uv = polygon_uv.iter().copied().sum::<DVec2>() / (polygon_uv.len() as f64);
            let mass_kg = area * thickness_m * eff.density_kg_m3;
            let outward_uv = (centroid_uv - center).normalize_or_zero();
            let ring_scale = 1.0 - 0.25 * (ring as f64 / ring_count as f64);
            let ejection_velocity = DVec3::new(
                outward_uv.x * 0.4 * base_eject * ring_scale,
                outward_uv.y * 0.4 * base_eject * ring_scale,
                -base_eject * ring_scale, // pushed forward along strike direction
            );
            fragments.push(BrittleFragment { polygon_uv, thickness_m, centroid_uv, mass_kg, ejection_velocity });
        }
    }

    let total_fracture_area_m2 = 2.0 * total_crack_length * thickness_m;
    Ok(SurfaceOutcome::BrittleShatter { total_fracture_area_m2, fragments })
}

fn evaluate_granular(
    eff: crate::profile::EffectiveProperties,
    impact: &Impact,
    energy_j: f64,
    thickness_m: f64,
) -> Result<SurfaceOutcome, MaterialError> {
    let (raw_depth, radius_m) = solve_indentation_geometry(impact.shape, energy_j, eff.hardness_pa);
    let depth_m = raw_depth.min(thickness_m);
    let volume_m3 = match impact.shape {
        ContactShape::BluntSphere { radius_m: r } => {
            std::f64::consts::PI * depth_m * depth_m * (r - depth_m / 3.0).max(0.01 * r)
        }
        ContactShape::FlatFace { area_m2 } => area_m2 * depth_m,
        ContactShape::SharpEdge { blade_length_m, wedge_half_angle_rad, .. } => {
            blade_length_m * depth_m * depth_m * libm::tan(wedge_half_angle_rad)
        }
    };
    Ok(SurfaceOutcome::GranularCrater { depth_m, radius_m, displaced_mass_kg: volume_m3 * eff.density_kg_m3 })
}

/// Estimates Hertzian elastic peak contact pressure `p_0`, Pa, for a given impact energy.
fn estimate_hertz_peak_pressure(youngs_modulus_pa: f64, impact: &Impact, energy_j: f64) -> f64 {
    // Mutual two-body contact modulus 1/E* = 2*(1 - nu^2)/E with nu ~ 0.3 -> E* = E / 1.82.
    let e_star = youngs_modulus_pa / 1.82;
    match impact.shape {
        ContactShape::BluntSphere { radius_m } => {
            // Exact Hertz elastic impact (Johnson, Contact Mechanics eq. 11.4):
            // delta_max = (15 * E_k / (8 * E* * sqrt(R)))^(2/5),
            // p_0 = (2 / pi) * E* * sqrt(delta_max / R).
            let delta = libm::pow(15.0 * energy_j / (8.0 * e_star * libm::sqrt(radius_m)), 0.4);
            (2.0 / std::f64::consts::PI) * e_star * libm::sqrt((delta / radius_m).max(0.0))
        }
        ContactShape::SharpEdge { blade_length_m, edge_radius_m, .. } => {
            // Line-contact Hertz estimate over cylinder of radius `edge_radius_m`.
            let f_est = libm::sqrt(2.0 * e_star * blade_length_m * energy_j);
            libm::sqrt((f_est * e_star) / (std::f64::consts::PI * blade_length_m * edge_radius_m))
        }
        ContactShape::FlatFace { area_m2 } => {
            // Nominal uniaxial stress pulse: sigma = sqrt(2 * E * E_k / (A * l_eff)) with l_eff = sqrt(A).
            let l_eff = libm::sqrt(area_m2);
            libm::sqrt(2.0 * e_star * energy_j / (area_m2 * l_eff))
        }
    }
}

/// Exact elastic energy threshold at onset of yielding (`p_0 = yield_pressure`).
fn elastic_threshold_energy(youngs_modulus_pa: f64, yield_pressure: f64, shape: ContactShape) -> f64 {
    let e_star = youngs_modulus_pa / 1.82;
    match shape {
        ContactShape::BluntSphere { radius_m } => {
            // Invert Hertz p_0 formula: delta_y = R * (pi * p_y / (2 * E*))^2; E_y = (8/15) * E* * R^0.5 * delta_y^2.5.
            let ratio = std::f64::consts::PI * yield_pressure / (2.0 * e_star);
            let delta_y = radius_m * ratio * ratio;
            (8.0 / 15.0) * e_star * libm::sqrt(radius_m) * libm::pow(delta_y, 2.5)
        }
        ContactShape::SharpEdge { blade_length_m, edge_radius_m, .. } => {
            let f_y = std::f64::consts::PI * blade_length_m * edge_radius_m * yield_pressure * yield_pressure / e_star;
            0.5 * f_y * f_y / (e_star * blade_length_m)
        }
        ContactShape::FlatFace { area_m2 } => {
            let l_eff = libm::sqrt(area_m2);
            0.5 * yield_pressure * yield_pressure * area_m2 * l_eff / e_star
        }
    }
}

/// Solves indentation depth `h` and surface footprint radius `r` from plastic work `E = H * V(h)`.
fn solve_indentation_geometry(shape: ContactShape, energy_j: f64, hardness_pa: f64) -> (f64, f64) {
    let target_vol = (energy_j / hardness_pa).max(0.0);
    match shape {
        ContactShape::BluntSphere { radius_m } => {
            // Exact spherical cap volume V(h) = pi * h^2 * (R - h/3), solved monotonically via bisection.
            let max_hemisphere_vol = (2.0 / 3.0) * std::f64::consts::PI * radius_m.powi(3);
            if target_vol >= max_hemisphere_vol {
                // Beyond hemisphere: cylindrical penetration continues at area pi * R^2.
                let extra_h = (target_vol - max_hemisphere_vol) / (std::f64::consts::PI * radius_m * radius_m);
                return (radius_m + extra_h, radius_m);
            }
            let mut lo = 0.0;
            let mut hi = radius_m;
            for _ in 0..48 {
                let mid = 0.5 * (lo + hi);
                let vol = std::f64::consts::PI * mid * mid * (radius_m - mid / 3.0);
                if vol < target_vol {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            let h = 0.5 * (lo + hi);
            let r = libm::sqrt((2.0 * radius_m * h - h * h).max(0.0));
            (h, r)
        }
        ContactShape::FlatFace { area_m2 } => {
            let h = target_vol / area_m2;
            let r = libm::sqrt(area_m2 / std::f64::consts::PI);
            (h, r)
        }
        ContactShape::SharpEdge { blade_length_m, wedge_half_angle_rad, .. } => {
            let tan_t = libm::tan(wedge_half_angle_rad);
            let h = libm::sqrt(target_vol / (blade_length_m * tan_t));
            let r = (h * tan_t).max(0.5 * blade_length_m);
            (h, r)
        }
    }
}

/// Distance from interior point `origin` along unit ray `dir` to the axis-aligned box `[-half_w, half_w] x [-half_h, half_h]`.
fn ray_box_distance(origin: DVec2, dir: DVec2, half_w: f64, half_h: f64) -> f64 {
    let tx = if dir.x > 1e-12 {
        (half_w - origin.x) / dir.x
    } else if dir.x < -1e-12 {
        (-half_w - origin.x) / dir.x
    } else {
        f64::INFINITY
    };
    let ty = if dir.y > 1e-12 {
        (half_h - origin.y) / dir.y
    } else if dir.y < -1e-12 {
        (-half_h - origin.y) / dir.y
    } else {
        f64::INFINITY
    };
    tx.min(ty).max(1e-4)
}

fn polygon_area(verts: &[DVec2]) -> f64 {
    if verts.len() < 3 {
        return 0.0;
    }
    let mut sum = 0.0;
    for i in 0..verts.len() {
        let a = verts[i];
        let b = verts[(i + 1) % verts.len()];
        sum += a.x * b.y - b.x * a.y;
    }
    0.5 * libm::fabs(sum)
}
