use crate::error::MaterialError;
use crate::impact::{ContactShape, Impact};
use crate::profile::{EffectiveProperties, EnvironmentState, MaterialClass, MaterialProfile};
use glam::{DVec2, DVec3};
use std::f64::consts::{PI, TAU};

/// Permanent plastic dent/crater record (for GPU shader displacement without dynamic Jolt trimeshes).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DentPocket {
    pub position: DVec3,
    pub normal: DVec3,
    pub depth_m: f64,
    pub radius_m: f64,
    pub plastic_energy_j: f64,
    pub rebound_energy_j: f64,
}

/// Strictly convex 2D polygon shard produced when a brittle panel shatters.
#[derive(Clone, Debug, PartialEq)]
pub struct BrittleFragment {
    pub polygon_uv: Vec<DVec2>,
    pub thickness_m: f64,
    pub centroid_uv: DVec2,
    pub mass_kg: f64,
    pub ejection_velocity: DVec3,
}

/// Unified physical outcome for an impact against a plate, panel, masonry wall, or ground patch.
#[derive(Clone, Debug, PartialEq)]
pub enum SurfaceOutcome {
    ElasticRebound { peak_pressure_pa: f64, rebound_energy_j: f64 },
    PlasticDent(DentPocket),
    DuctilePerforation { hole_radius_m: f64, residual_energy_j: f64 },
    BrittleChip { chip_depth_m: f64, chip_mass_kg: f64 },
    BrittleShatter { total_fracture_area_m2: f64, fragments: Vec<BrittleFragment> },
    GranularCrater { depth_m: f64, radius_m: f64, displaced_mass_kg: f64 },
    WovenResponse { torn: bool, peak_tension_n_m: f64 },
}

/// Evaluates a physical impact against a flat panel/plate/surface of given `thickness_m`
/// and nominal extent `panel_size_uv`, returning the material-specific physics response.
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
    env.validate()?;
    if !thickness_m.is_finite() || thickness_m <= 0.0 {
        return Err(MaterialError::InvalidGeometry("thickness_m must be finite and > 0"));
    }
    if !panel_size_uv.is_finite() || panel_size_uv.x <= 0.0 || panel_size_uv.y <= 0.0 {
        return Err(MaterialError::InvalidGeometry("panel_size_uv must be finite and > 0"));
    }
    if !impact_uv.is_finite() {
        return Err(MaterialError::InvalidImpact("impact_uv must be finite"));
    }

    let eff = profile.effective(env);
    let e_in = impact.normal_kinetic_energy_j();
    let e_reb = e_in * profile.restitution * profile.restitution;
    if e_in <= 1e-12 {
        return Ok(SurfaceOutcome::ElasticRebound { peak_pressure_pa: 0.0, rebound_energy_j: 0.0 });
    }

    match profile.class {
        MaterialClass::Ductile => {
            Ok(eval_ductile(profile, eff, eff.youngs_modulus_pa, impact, e_in, e_reb, thickness_m))
        }
        MaterialClass::AnisotropicFibrous => {
            Ok(eval_ductile(profile, eff, eff.transverse_modulus_pa, impact, e_in, e_reb, thickness_m))
        }
        MaterialClass::Brittle => Ok(eval_brittle(eff, impact, e_in, e_reb, thickness_m, panel_size_uv, impact_uv)),
        MaterialClass::GranularSoft => {
            let depth_m = solve_depth(impact.shape, e_in, eff.hardness_pa).min(thickness_m);
            let (vol, radius_m) = indent_vol_radius(impact.shape, depth_m);
            Ok(SurfaceOutcome::GranularCrater { depth_m, radius_m, displaced_mass_kg: vol * eff.density_kg_m3 })
        }
        MaterialClass::WovenTensile => {
            let len = match impact.shape {
                ContactShape::SharpEdge { blade_length_m, .. } => blade_length_m,
                ContactShape::BluntSphere { radius_m } => TAU * radius_m,
                ContactShape::FlatFace { area_m2 } => 4.0 * libm::sqrt(area_m2),
            };
            let peak = (e_in / 0.05_f64.max(thickness_m)) / len.max(1e-3);
            Ok(SurfaceOutcome::WovenResponse {
                torn: peak >= eff.ultimate_strength_pa * thickness_m,
                peak_tension_n_m: peak,
            })
        }
    }
}

fn eval_ductile(
    profile: &MaterialProfile,
    eff: EffectiveProperties,
    e_mod: f64,
    impact: &Impact,
    e_in: f64,
    e_reb: f64,
    t: f64,
) -> SurfaceOutcome {
    let p_y = 1.6 * eff.yield_strength_pa;
    let p0 = hertz_peak_pressure(e_mod, impact.shape, e_in);
    if p0 < p_y {
        return SurfaceOutcome::ElasticRebound { peak_pressure_pa: p0, rebound_energy_j: e_reb };
    }

    let e_y = elastic_threshold_energy(e_mod, p_y, impact.shape);
    let e2 = profile.restitution * profile.restitution;
    let plastic_energy_j = (e_in - e_y).max(0.0) * (1.0 - 0.5 * e2);
    let rebound_energy_j = (e_in - plastic_energy_j).min(e_reb).max(0.0);

    let depth_m = solve_depth(impact.shape, plastic_energy_j, eff.hardness_pa);
    let radius_m = indent_vol_radius(impact.shape, depth_m).1;

    // Screen perforation before the 50um micro-dent cutoff so thin foils perforate cleanly.
    let punch_r = match impact.shape {
        ContactShape::BluntSphere { radius_m: r } => radius_m.max(r),
        ContactShape::FlatFace { area_m2 } => radius_m.max(libm::sqrt(area_m2 / PI)),
        ContactShape::SharpEdge { blade_length_m, wedge_half_angle_rad, .. } => {
            (depth_m.min(t) * libm::tan(wedge_half_angle_rad)).max(0.5 * blade_length_m)
        }
    };
    let e_plug = PI * punch_r * t * t * eff.shear_strength_pa + 0.5 * eff.hardness_pa * PI * punch_r * punch_r * t;

    if depth_m >= t || e_in >= e_plug {
        return SurfaceOutcome::DuctilePerforation {
            hole_radius_m: punch_r,
            residual_energy_j: (e_in - e_plug).max(0.0),
        };
    }
    if depth_m < 5.0e-5 {
        return SurfaceOutcome::ElasticRebound { peak_pressure_pa: p0, rebound_energy_j: e_reb };
    }

    SurfaceOutcome::PlasticDent(DentPocket {
        position: impact.contact_point,
        normal: impact.surface_normal.normalize_or(DVec3::Y),
        depth_m,
        radius_m,
        plastic_energy_j,
        rebound_energy_j,
    })
}

fn eval_brittle(
    eff: EffectiveProperties,
    impact: &Impact,
    e_in: f64,
    e_reb: f64,
    t: f64,
    panel: DVec2,
    impact_uv: DVec2,
) -> SurfaceOutcome {
    let p0 = hertz_peak_pressure(eff.youngs_modulus_pa, impact.shape, e_in);
    let e_min = 2.0 * eff.fracture_energy_j_m2 * t * panel.x.min(panel.y);
    if 0.15 * p0 < eff.ultimate_strength_pa && e_in < e_min {
        return SurfaceOutcome::ElasticRebound { peak_pressure_pa: p0, rebound_energy_j: e_reb };
    }
    if e_in < e_min {
        let vol = (e_in / eff.hardness_pa).min(0.25 * t * impact.shape.initial_contact_area_m2());
        return SurfaceOutcome::BrittleChip {
            chip_depth_m: libm::cbrt(vol).min(0.5 * t),
            chip_mass_kg: vol * eff.density_kg_m3,
        };
    }

    let ln_ex = libm::log((e_in / e_min).max(1.0));
    let spokes = libm::round(4.0 + 1.8 * ln_ex).clamp(4.0, 20.0) as usize;
    let rings = libm::floor(1.0 + 0.35 * ln_ex).clamp(1.0, 4.0) as usize;
    let (hw, hh) = (0.5 * panel.x, 0.5 * panel.y);
    let c = DVec2::new(impact_uv.x.clamp(-0.9 * hw, 0.9 * hw), impact_uv.y.clamp(-0.9 * hh, 0.9 * hh));
    let p_area = panel.x * panel.y;
    let eps2 = (1e-12 * p_area).max(1e-30);

    let mut angles: Vec<f64> = (0..spokes)
        .map(|i| {
            let step = TAU / spokes as f64;
            (step * i as f64 + 0.18 * libm::sin((i as f64 + 1.0) * 2.399_963_229_728_653) * step).rem_euclid(TAU)
        })
        .collect();
    angles.sort_by(f64::total_cmp);

    let corners = [DVec2::new(hw, hh), DVec2::new(-hw, hh), DVec2::new(-hw, -hh), DVec2::new(hw, -hh)]
        .map(|pt| (libm::atan2(pt.y - c.y, pt.x - c.x).rem_euclid(TAU), pt));

    let mut fragments = Vec::with_capacity(spokes * rings);
    let mut crack_len = 0.0;
    let v_base = (0.4 * impact.normal_speed_m_s()).clamp(0.5, 25.0);

    for i in 0..spokes {
        let (a0, a1_raw) = (angles[i], angles[(i + 1) % spokes]);
        let a1 = if i + 1 == spokes { a1_raw + TAU } else { a1_raw };
        let (d0, d1) = (DVec2::new(libm::cos(a0), libm::sin(a0)), DVec2::new(libm::cos(a1_raw), libm::sin(a1_raw)));
        let (rm0, rm1) = (ray_box_dist(c, d0, hw, hh), ray_box_dist(c, d1, hw, hh));
        crack_len += rm0;

        let mut sec_corners: Vec<(f64, DVec2)> = corners
            .iter()
            .filter_map(|&(ca, pt)| {
                let s = if ca < a0 { ca + TAU } else { ca };
                (s > a0 + 1e-9 && s < a1 - 1e-9).then_some((s, pt))
            })
            .collect();
        sec_corners.sort_by(|x, y| x.0.total_cmp(&y.0));

        for r in 0..rings {
            let (fi, fo) = (r as f64 / rings as f64, (r + 1) as f64 / rings as f64);
            let (p0o, p1o) = (c + d0 * (rm0 * fo), c + d1 * (rm1 * fo));
            let mut poly = if r == 0 {
                vec![c, p0o]
            } else {
                let (p0i, p1i) = (c + d0 * (rm0 * fi), c + d1 * (rm1 * fi));
                crack_len += (p0i - p1i).length();
                vec![p0i, p0o]
            };
            if r + 1 == rings {
                poly.extend(sec_corners.iter().map(|&(_, pt)| pt));
            }
            poly.push(p1o);
            if r > 0 {
                poly.push(c + d1 * (rm1 * fi));
            }

            poly.dedup_by(|a, b| (*a - *b).length_squared() < eps2);
            if poly.len() > 2 && (poly[0] - poly[poly.len() - 1]).length_squared() < eps2 {
                poly.pop();
            }
            let area = polygon_area(&poly);
            if area <= 1e-12 * p_area {
                continue;
            }
            let centroid_uv = poly.iter().copied().sum::<DVec2>() / poly.len() as f64;
            let out = (centroid_uv - c).normalize_or_zero();
            let v = v_base * (1.0 - 0.25 * fi);
            fragments.push(BrittleFragment {
                polygon_uv: poly,
                thickness_m: t,
                centroid_uv,
                mass_kg: area * t * eff.density_kg_m3,
                ejection_velocity: DVec3::new(out.x * 0.4 * v, out.y * 0.4 * v, -v),
            });
        }
    }

    // Enforce Griffith energy conservation: E_shards + E_fracture <= E_impact.
    let total_fracture_area_m2 = 2.0 * crack_len * t;
    let e_avail = (e_in - eff.fracture_energy_j_m2 * total_fracture_area_m2).max(0.0);
    let e_kin: f64 = fragments.iter().map(|f| 0.5 * f.mass_kg * f.ejection_velocity.length_squared()).sum();
    if e_kin > e_avail && e_kin > 0.0 {
        let s = libm::sqrt(e_avail / e_kin);
        for f in &mut fragments {
            f.ejection_velocity *= s;
        }
    }
    SurfaceOutcome::BrittleShatter { total_fracture_area_m2, fragments }
}

fn hertz_peak_pressure(e_mod: f64, shape: ContactShape, e_in: f64) -> f64 {
    let e_star = e_mod / 1.82;
    match shape {
        ContactShape::BluntSphere { radius_m: r } => {
            let d = libm::pow(15.0 * e_in / (8.0 * e_star * libm::sqrt(r)), 0.4);
            (2.0 / PI) * e_star * libm::sqrt((d / r).max(0.0))
        }
        ContactShape::SharpEdge { blade_length_m: l, edge_radius_m: r, .. } => {
            libm::sqrt((libm::sqrt(2.0 * e_star * l * e_in) * e_star) / (PI * l * r))
        }
        ContactShape::FlatFace { area_m2: a } => libm::sqrt(2.0 * e_star * e_in / (a * libm::sqrt(a))),
    }
}

fn elastic_threshold_energy(e_mod: f64, p_y: f64, shape: ContactShape) -> f64 {
    let e_star = e_mod / 1.82;
    match shape {
        ContactShape::BluntSphere { radius_m: r } => {
            let ratio = PI * p_y / (2.0 * e_star);
            (8.0 / 15.0) * e_star * libm::sqrt(r) * libm::pow(r * ratio * ratio, 2.5)
        }
        ContactShape::SharpEdge { blade_length_m: l, edge_radius_m: r, .. } => {
            let f_y = PI * l * r * p_y * p_y / e_star;
            0.5 * f_y * f_y / (e_star * l)
        }
        ContactShape::FlatFace { area_m2: a } => 0.5 * p_y * p_y * a * libm::sqrt(a) / e_star,
    }
}

fn indent_vol_radius(shape: ContactShape, depth_m: f64) -> (f64, f64) {
    let h = depth_m.max(0.0);
    match shape {
        ContactShape::BluntSphere { radius_m: r } if h >= r => ((2.0 / 3.0) * PI * r * r * r + PI * r * r * (h - r), r),
        ContactShape::BluntSphere { radius_m: r } => {
            (PI * h * h * (r - h / 3.0), libm::sqrt((2.0 * r * h - h * h).max(0.0)))
        }
        ContactShape::FlatFace { area_m2: a } => (a * h, libm::sqrt(a / PI)),
        ContactShape::SharpEdge { blade_length_m: l, wedge_half_angle_rad, .. } => {
            let t = libm::tan(wedge_half_angle_rad);
            (l * h * h * t, (h * t).max(0.5 * l))
        }
    }
}

fn solve_depth(shape: ContactShape, e_in: f64, hardness: f64) -> f64 {
    let vol = (e_in / hardness).max(0.0);
    match shape {
        ContactShape::BluntSphere { radius_m: r } => {
            let hemi = (2.0 / 3.0) * PI * r * r * r;
            if vol >= hemi {
                return r + (vol - hemi) / (PI * r * r);
            }
            let (mut lo, mut hi) = (0.0, r);
            for _ in 0..48 {
                let mid = 0.5 * (lo + hi);
                if PI * mid * mid * (r - mid / 3.0) < vol {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            0.5 * (lo + hi)
        }
        ContactShape::FlatFace { area_m2 } => vol / area_m2,
        ContactShape::SharpEdge { blade_length_m, wedge_half_angle_rad, .. } => {
            libm::sqrt(vol / (blade_length_m * libm::tan(wedge_half_angle_rad)))
        }
    }
}

fn ray_box_dist(o: DVec2, d: DVec2, hw: f64, hh: f64) -> f64 {
    let axis = |oc: f64, dc: f64, h: f64| {
        if dc > 1e-12 {
            (h - oc) / dc
        } else if dc < -1e-12 {
            (-h - oc) / dc
        } else {
            f64::INFINITY
        }
    };
    axis(o.x, d.x, hw).min(axis(o.y, d.y, hh)).max(0.0)
}

fn polygon_area(v: &[DVec2]) -> f64 {
    if v.len() < 3 {
        return 0.0;
    }
    let s: f64 = (0..v.len()).map(|i| v[i].x * v[(i + 1) % v.len()].y - v[(i + 1) % v.len()].x * v[i].y).sum();
    0.5 * libm::fabs(s)
}
