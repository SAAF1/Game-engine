//! General 3D thermodynamic combustion graph and fire spread solver.

use crate::error::{FireError, check_gt, check_ranges, check_vec3, dump_ron, parse_ron, validate_step};
use crate::fuel::{FuelProfile, WATER_BOILING_K, WATER_SPECIFIC_HEAT_J_KG_K};
use crate::smoke::{CELSIUS_TO_KELVIN, SmokePuffSpec, SmokeSim, SmokeSourceKind};
use eng_core::DVec3;
use eng_env::Moment;
use serde::{Deserialize, Serialize};

/// Stefan-Boltzmann constant sigma, W / (m^2 * K^4) (CODATA 2018 exact).
pub const STEFAN_BOLTZMANN: f64 = 5.670_374_419e-8;
const MIN_TEMP_K: f64 = 150.0;

/// Exact gray-body Stefan-Boltzmann radiative heat transfer from surface `a` to `b`, W.
pub fn stefan_boltzmann_flux_w(emissivity: f64, area_m2: f64, view_factor: f64, t_a_k: f64, t_b_k: f64) -> f64 {
    let (a2, b2) = (t_a_k * t_a_k, t_b_k * t_b_k);
    emissivity * STEFAN_BOLTZMANN * area_m2 * view_factor * (a2 * a2 - b2 * b2)
}

/// Mean luminous flame height `L_f` [m] via Heskestad's fire plume correlation.
pub fn heskestad_flame_height_m(heat_release_kw: f64, diameter_m: f64) -> f64 {
    if !heat_release_kw.is_finite() || heat_release_kw <= 0.0 || !diameter_m.is_finite() {
        return 0.0;
    }
    (0.235 * libm::pow(heat_release_kw, 0.4) - 1.02 * diameter_m).max(0.0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct NodeId(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FireState {
    NonCombustible,
    Unburned,
    Heating,
    Ignited,
    Smoldering,
    BurnedOut,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CombustionConfig {
    pub ambient_convection_w_m2_k: f64,
    pub wind_convection_coeff: f64,
    pub link_base_convection_w_m2_k: f64,
    pub wind_spread_coeff: f64,
    pub wind_spread_exponent: f64,
    pub upwind_suppression: f64,
    pub buoyant_upward_coeff: f64,
    pub flame_feedback_fraction: f64,
    pub critical_rain_quench_kg_m2_s: f64,
    pub rain_quench_factor: f64,
    pub smoke_puff_interval_s: f64,
    pub enable_ambient_losses: bool,
    pub enable_conduction: bool,
    pub enable_convection: bool,
    pub enable_radiation: bool,
    pub max_substep_dt: f64,
}

impl Default for CombustionConfig {
    fn default() -> Self {
        Self {
            ambient_convection_w_m2_k: 12.0,
            wind_convection_coeff: 4.5,
            link_base_convection_w_m2_k: 6.0,
            wind_spread_coeff: 2.6,
            wind_spread_exponent: 1.25,
            upwind_suppression: 0.15,
            buoyant_upward_coeff: 14.0,
            flame_feedback_fraction: 0.55,
            critical_rain_quench_kg_m2_s: 0.010,
            rain_quench_factor: 1.0,
            smoke_puff_interval_s: 0.35,
            enable_ambient_losses: true,
            enable_conduction: true,
            enable_convection: true,
            enable_radiation: true,
            max_substep_dt: 0.05,
        }
    }
}

impl CombustionConfig {
    pub fn from_ron(text: &str) -> Result<Self, FireError> {
        parse_ron(text, Self::validate)
    }
    pub fn to_ron(&self) -> Result<String, FireError> {
        dump_ron(self, Self::validate)
    }
    pub fn validate(&self) -> Result<(), FireError> {
        check_gt("critical_rain_quench_kg_m2_s", self.critical_rain_quench_kg_m2_s, 0.0)?;
        check_ranges(&[
            ("ambient_convection_w_m2_k", self.ambient_convection_w_m2_k, 0.0, 500.0),
            ("wind_convection_coeff", self.wind_convection_coeff, 0.0, 100.0),
            ("link_base_convection_w_m2_k", self.link_base_convection_w_m2_k, 0.0, 500.0),
            ("wind_spread_coeff", self.wind_spread_coeff, 0.0, 100.0),
            ("wind_spread_exponent", self.wind_spread_exponent, 0.1, 4.0),
            ("upwind_suppression", self.upwind_suppression, 0.0, 1.0),
            ("buoyant_upward_coeff", self.buoyant_upward_coeff, 0.0, 200.0),
            ("flame_feedback_fraction", self.flame_feedback_fraction, 0.0, 1.0),
            ("rain_quench_factor", self.rain_quench_factor, 0.0, 20.0),
            ("smoke_puff_interval_s", self.smoke_puff_interval_s, 0.02, 30.0),
            ("max_substep_dt", self.max_substep_dt, 1e-4, 1.0),
        ])
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FuelNodeSpec {
    pub position: DVec3,
    pub surface_area_m2: f64,
    pub fuel_kg: f64,
    pub structural_mass_kg: f64,
    pub initial_water_kg: f64,
    pub initial_temp_k: f64,
    pub profile: FuelProfile,
    pub rain_exposure: f64,
    pub wind_exposure: f64,
}

impl FuelNodeSpec {
    pub fn exposed(position: DVec3, surface_area_m2: f64, fuel_kg: f64, profile: FuelProfile) -> Self {
        let comb = profile.combustible;
        Self {
            position,
            surface_area_m2,
            fuel_kg: if comb { fuel_kg } else { 0.0 },
            structural_mass_kg: if comb { 0.0 } else { fuel_kg.max(1.0) },
            initial_water_kg: 0.0,
            initial_temp_k: 293.15,
            profile,
            rain_exposure: 1.0,
            wind_exposure: 1.0,
        }
    }

    pub fn validate(&self) -> Result<(), FireError> {
        check_vec3("position", self.position)?;
        check_gt("surface_area_m2", self.surface_area_m2, 0.0)?;
        check_ranges(&[
            ("fuel_kg", self.fuel_kg, 0.0, 1e9),
            ("structural_mass_kg", self.structural_mass_kg, 0.0, 1e9),
            ("initial_water_kg", self.initial_water_kg, 0.0, 1e9),
            ("initial_temp_k", self.initial_temp_k, MIN_TEMP_K, 5_000.0),
            ("rain_exposure", self.rain_exposure, 0.0, 1.0),
            ("wind_exposure", self.wind_exposure, 0.0, 1.0),
        ])?;
        if self.fuel_kg + self.structural_mass_kg <= 0.0 {
            return Err(FireError::InvalidConfig("fuel_kg + structural_mass_kg must be > 0".into()));
        }
        if self.initial_water_kg > 0.0 && self.initial_temp_k > WATER_BOILING_K {
            return Err(FireError::InvalidConfig("liquid water cannot start above 373.15 K".into()));
        }
        self.profile.validate()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FuelNode {
    pub id: NodeId,
    pub position: DVec3,
    pub surface_area_m2: f64,
    pub equivalent_diameter_m: f64,
    pub initial_fuel_kg: f64,
    pub fuel_kg: f64,
    pub char_kg: f64,
    pub structural_mass_kg: f64,
    pub water_kg: f64,
    pub temperature_k: f64,
    pub profile: FuelProfile,
    pub rain_exposure: f64,
    pub wind_exposure: f64,
    pub state: FireState,
    pub heat_release_kw: f64,
    pub flame_height_m: f64,
    pub char_fraction: f64,
    pub smoke_rate_kg_s: f64,
    pub wetness: f64,
    smoke_accum_s: f64,
    smoke_accum_mass_kg: f64,
}

impl FuelNode {
    pub fn solid_mass_kg(&self) -> f64 {
        (self.fuel_kg + self.char_kg + self.structural_mass_kg).max(1e-3)
    }
    pub fn dry_reference_mass_kg(&self) -> f64 {
        (self.initial_fuel_kg + self.structural_mass_kg).max(1e-3)
    }
    pub fn solid_heat_capacity_j_k(&self) -> f64 {
        self.solid_mass_kg() * self.profile.specific_heat_j_kg_k
    }
    pub fn total_heat_capacity_j_k(&self) -> f64 {
        self.solid_heat_capacity_j_k() + self.water_kg * WATER_SPECIFIC_HEAT_J_KG_K
    }
    pub fn max_absorbed_water_kg(&self) -> f64 {
        self.dry_reference_mass_kg() * self.profile.water_absorption_capacity
    }

    fn refresh_derived_state(&mut self, ambient_temp_k: f64) {
        self.wetness = self.water_kg / self.dry_reference_mass_kg();
        self.char_fraction =
            if self.initial_fuel_kg > 1e-9 { (1.0 - self.fuel_kg / self.initial_fuel_kg).clamp(0.0, 1.0) } else { 0.0 };
        if !self.profile.combustible
            || self.fuel_kg <= 1e-6
            || self.temperature_k < self.profile.ignition_temp_k
            || self.wetness >= self.profile.extinguish_wetness
        {
            (self.heat_release_kw, self.smoke_rate_kg_s) = (0.0, 0.0);
        }
        self.flame_height_m = heskestad_flame_height_m(self.heat_release_kw, self.equivalent_diameter_m);
        self.state = if !self.profile.combustible {
            FireState::NonCombustible
        } else if self.fuel_kg <= 1e-6 {
            FireState::BurnedOut
        } else if self.heat_release_kw > 1e-3 {
            FireState::Ignited
        } else if self.char_fraction > 0.01 && self.temperature_k >= self.profile.ignition_temp_k * 0.75 {
            FireState::Smoldering
        } else if self.temperature_k > ambient_temp_k + 10.0 {
            FireState::Heating
        } else {
            FireState::Unburned
        };
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct HeatLink {
    pub a: NodeId,
    pub b: NodeId,
    pub distance_m: f64,
    pub contact_area_m2: f64,
    pub radiative_area_m2: f64,
    pub view_factor: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FireMetrics {
    pub total_nodes: usize,
    pub burning_nodes: usize,
    pub burned_out_nodes: usize,
    pub total_heat_release_kw: f64,
    pub max_flame_height_m: f64,
    pub total_fuel_remaining_kg: f64,
    pub total_char_kg: f64,
    pub total_water_kg: f64,
    pub total_smoke_rate_kg_s: f64,
    pub max_temperature_k: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StepTelemetry {
    pub fuel_consumed_kg: f64,
    pub water_evaporated_kg: f64,
    pub smoke_emitted_kg: f64,
    pub puffs_spawned: usize,
    pub metrics: FireMetrics,
}

#[derive(Clone, Copy, Debug, Default)]
struct NodeScratch {
    dm_burn: f64,
    q_comb_w: f64,
    q_self_w: f64,
    net_link_j: f64,
    g_sym_sum: f64,
    plume_raw_sum: f64,
    env_temp_k: f64,
    env_wind: DVec3,
    env_wind_speed: f64,
}

/// General 3D graph-based combustion and fire-spread world.
#[derive(Clone, Debug)]
pub struct CombustionWorld {
    config: CombustionConfig,
    nodes: Vec<FuelNode>,
    links: Vec<HeatLink>,
    time_s: f64,
    node_buf: Vec<NodeScratch>,
    link_sym: Vec<(f64, f64)>,
    link_plume: Vec<(usize, usize, f64)>,
}

impl CombustionWorld {
    pub fn new(config: CombustionConfig) -> Result<Self, FireError> {
        config.validate()?;
        Ok(Self {
            config,
            nodes: Vec::new(),
            links: Vec::new(),
            time_s: 0.0,
            node_buf: Vec::new(),
            link_sym: Vec::new(),
            link_plume: Vec::new(),
        })
    }

    pub fn grid(
        nx: usize,
        nz: usize,
        spacing_m: f64,
        origin: DVec3,
        profile: &FuelProfile,
        fuel_kg_per_node: f64,
        config: CombustionConfig,
    ) -> Result<Self, FireError> {
        if nx == 0 || nz == 0 {
            return Err(FireError::InvalidConfig("grid dimensions nx and nz must be >= 1".into()));
        }
        check_gt("spacing_m", spacing_m, 0.0)?;
        check_vec3("origin", origin)?;
        profile.validate()?;
        let mut world = Self::new(config)?;
        let area = spacing_m * spacing_m;
        for iz in 0..nz {
            for ix in 0..nx {
                let pos = origin + DVec3::new(ix as f64 * spacing_m, 0.0, iz as f64 * spacing_m);
                world.add_node(FuelNodeSpec::exposed(pos, area, fuel_kg_per_node, profile.clone()))?;
            }
        }
        let (contact, rad, vf) = (0.08 * spacing_m, 0.65 * area, 0.35);
        for iz in 0..nz {
            for ix in 0..nx {
                let id = NodeId(iz * nx + ix);
                if ix + 1 < nx {
                    world.link_nodes(id, NodeId(iz * nx + ix + 1), contact, rad, vf)?;
                }
                if iz + 1 < nz {
                    world.link_nodes(id, NodeId((iz + 1) * nx + ix), contact, rad, vf)?;
                }
            }
        }
        Ok(world)
    }

    pub fn config(&self) -> &CombustionConfig {
        &self.config
    }
    pub fn time_s(&self) -> f64 {
        self.time_s
    }
    pub fn nodes(&self) -> &[FuelNode] {
        &self.nodes
    }
    pub fn links(&self) -> &[HeatLink] {
        &self.links
    }
    pub fn node(&self, id: NodeId) -> Option<&FuelNode> {
        self.nodes.get(id.0)
    }
    pub fn node_mut(&mut self, id: NodeId) -> Option<&mut FuelNode> {
        self.nodes.get_mut(id.0)
    }

    pub fn add_node(&mut self, spec: FuelNodeSpec) -> Result<NodeId, FireError> {
        spec.validate()?;
        let id = NodeId(self.nodes.len());
        let mut node = FuelNode {
            id,
            position: spec.position,
            surface_area_m2: spec.surface_area_m2,
            equivalent_diameter_m: libm::sqrt(4.0 * spec.surface_area_m2 / std::f64::consts::PI),
            initial_fuel_kg: spec.fuel_kg,
            fuel_kg: spec.fuel_kg,
            char_kg: 0.0,
            structural_mass_kg: spec.structural_mass_kg,
            water_kg: spec.initial_water_kg,
            temperature_k: spec.initial_temp_k,
            profile: spec.profile,
            rain_exposure: spec.rain_exposure,
            wind_exposure: spec.wind_exposure,
            state: FireState::Unburned,
            heat_release_kw: 0.0,
            flame_height_m: 0.0,
            char_fraction: 0.0,
            smoke_rate_kg_s: 0.0,
            wetness: 0.0,
            smoke_accum_s: 0.0,
            smoke_accum_mass_kg: 0.0,
        };
        node.refresh_derived_state(spec.initial_temp_k);
        self.nodes.push(node);
        Ok(id)
    }

    pub fn link_nodes(
        &mut self,
        a: NodeId,
        b: NodeId,
        contact: f64,
        radiative: f64,
        view_factor: f64,
    ) -> Result<(), FireError> {
        let (na, nb) = (
            self.nodes.get(a.0).ok_or(FireError::UnknownNode(a.0))?,
            self.nodes.get(b.0).ok_or(FireError::UnknownNode(b.0))?,
        );
        if a == b {
            return Err(FireError::SelfLink(a.0));
        }
        if self.links.iter().any(|l| (l.a == a && l.b == b) || (l.a == b && l.b == a)) {
            return Err(FireError::InvalidConfig(format!("duplicate heat link ({}, {})", a.0, b.0)));
        }
        check_ranges(&[
            ("contact_area_m2", contact, 0.0, 1e6),
            ("radiative_area_m2", radiative, 0.0, 1e6),
            ("view_factor", view_factor, 0.0, 1.0),
        ])?;
        let distance_m = libm::sqrt((nb.position - na.position).length_squared());
        if distance_m <= 1e-6 {
            return Err(FireError::InvalidConfig("linked nodes must have distinct 3D positions".into()));
        }
        self.links.push(HeatLink {
            a,
            b,
            distance_m,
            contact_area_m2: contact,
            radiative_area_m2: radiative,
            view_factor,
        });
        Ok(())
    }

    pub fn set_node_profile(
        &mut self,
        id: NodeId,
        profile: FuelProfile,
        fuel_kg: f64,
        structural_mass_kg: f64,
    ) -> Result<(), FireError> {
        profile.validate()?;
        check_ranges(&[("fuel_kg", fuel_kg, 0.0, 1e9), ("structural_mass_kg", structural_mass_kg, 0.0, 1e9)])?;
        if fuel_kg + structural_mass_kg <= 0.0 {
            return Err(FireError::InvalidConfig("fuel_kg + structural_mass_kg must be > 0".into()));
        }
        let node = self.nodes.get_mut(id.0).ok_or(FireError::UnknownNode(id.0))?;
        let comb = profile.combustible;
        node.profile = profile;
        node.initial_fuel_kg = if comb { fuel_kg } else { 0.0 };
        node.fuel_kg = node.initial_fuel_kg;
        node.char_kg = 0.0;
        node.structural_mass_kg = if comb { structural_mass_kg } else { structural_mass_kg.max(fuel_kg) };
        (node.heat_release_kw, node.smoke_rate_kg_s, node.smoke_accum_s, node.smoke_accum_mass_kg) =
            (0.0, 0.0, 0.0, 0.0);
        node.refresh_derived_state(293.15);
        Ok(())
    }

    pub fn ignite(&mut self, id: NodeId, target_temp_k: f64) -> Result<(), FireError> {
        check_ranges(&[("target_temp_k", target_temp_k, MIN_TEMP_K, 4_000.0)])?;
        let node = self.nodes.get_mut(id.0).ok_or(FireError::UnknownNode(id.0))?;
        if target_temp_k > node.temperature_k {
            apply_thermal_energy(node, node.solid_heat_capacity_j_k() * (target_temp_k - node.temperature_k));
        }
        node.wetness = node.water_kg / node.dry_reference_mass_kg();
        if node.profile.combustible
            && node.fuel_kg > 1e-6
            && node.temperature_k >= node.profile.ignition_temp_k
            && node.wetness < node.profile.extinguish_wetness
        {
            node.heat_release_kw =
                node.profile.burn_rate_kg_m2_s * node.surface_area_m2 * node.profile.heat_of_combustion_j_kg * 1e-3;
        }
        node.refresh_derived_state(293.15);
        Ok(())
    }

    pub fn add_heat(&mut self, id: NodeId, joules: f64) -> Result<(), FireError> {
        if !joules.is_finite() {
            return Err(FireError::InvalidStep(format!("joules must be finite, got {joules}")));
        }
        let node = self.nodes.get_mut(id.0).ok_or(FireError::UnknownNode(id.0))?;
        apply_thermal_energy(node, joules);
        node.refresh_derived_state(293.15);
        Ok(())
    }

    pub fn apply_water(&mut self, id: NodeId, water_kg: f64, water_temp_k: f64) -> Result<f64, FireError> {
        if !water_kg.is_finite() || water_kg < 0.0 {
            return Err(FireError::InvalidStep(format!("water_kg must be finite and >= 0, got {water_kg}")));
        }
        check_ranges(&[("water_temp_k", water_temp_k, 273.15, WATER_BOILING_K)])?;
        let node = self.nodes.get_mut(id.0).ok_or(FireError::UnknownNode(id.0))?;
        let flashed = mix_water(node, water_kg, water_temp_k);
        node.refresh_derived_state(water_temp_k);
        Ok(flashed)
    }

    pub fn link_radiative_flux_w(&self, a: NodeId, b: NodeId) -> Result<f64, FireError> {
        let (na, nb) = (
            self.nodes.get(a.0).ok_or(FireError::UnknownNode(a.0))?,
            self.nodes.get(b.0).ok_or(FireError::UnknownNode(b.0))?,
        );
        let link = self
            .links
            .iter()
            .find(|l| (l.a == a && l.b == b) || (l.a == b && l.b == a))
            .ok_or_else(|| FireError::InvalidStep(format!("no heat link connecting {} and {}", a.0, b.0)))?;
        let eps = 0.5 * (na.profile.emissivity + nb.profile.emissivity);
        Ok(stefan_boltzmann_flux_w(eps, link.radiative_area_m2, link.view_factor, na.temperature_k, nb.temperature_k))
    }

    pub fn step(&mut self, dt: f64, env: &Moment<'_>, surface_y: f64) -> Result<StepTelemetry, FireError> {
        self.step_internal(dt, env, surface_y, None)
    }

    pub fn step_with_smoke(
        &mut self,
        dt: f64,
        env: &Moment<'_>,
        surface_y: f64,
        smoke: &mut SmokeSim,
    ) -> Result<StepTelemetry, FireError> {
        self.step_internal(dt, env, surface_y, Some(smoke))
    }

    fn step_internal(
        &mut self,
        dt: f64,
        env: &Moment<'_>,
        surface_y: f64,
        mut smoke: Option<&mut SmokeSim>,
    ) -> Result<StepTelemetry, FireError> {
        let (substeps, sub_dt) = validate_step(dt, surface_y, self.config.max_substep_dt)?;
        let (mut total_fuel, mut total_evap, mut total_smoke, mut total_puffs) = (0.0, 0.0, 0.0, 0);
        self.node_buf.resize(self.nodes.len(), NodeScratch::default());
        self.link_sym.resize(self.links.len(), (0.0, 0.0));

        for _ in 0..substeps {
            let (f, e, sm) = self.step_combustion(sub_dt, env, surface_y, smoke.is_some());
            (total_fuel, total_evap, total_smoke) = (total_fuel + f, total_evap + e, total_smoke + sm);
            self.step_links(sub_dt);
            let (et, pt) = self.step_temperatures(sub_dt, &mut smoke)?;
            (total_evap, total_puffs) = (total_evap + et, total_puffs + pt);
            if let Some(ref mut smoke_sim) = smoke {
                smoke_sim.step(sub_dt, env, surface_y)?;
            }
            self.time_s += sub_dt;
        }
        Ok(StepTelemetry {
            fuel_consumed_kg: total_fuel,
            water_evaporated_kg: total_evap,
            smoke_emitted_kg: total_smoke,
            puffs_spawned: total_puffs,
            metrics: self.metrics(),
        })
    }

    fn step_combustion(&mut self, sub_dt: f64, env: &Moment<'_>, surface_y: f64, track_smoke: bool) -> (f64, f64, f64) {
        let (mut fuel_sum, mut evap_sum, mut smoke_sum) = (0.0, 0.0, 0.0);
        for (node, s) in self.nodes.iter_mut().zip(&mut self.node_buf) {
            let weather = env.weather(node.position, surface_y);
            let t_amb = weather.temperature_c + CELSIUS_TO_KELVIN;
            let wind = env.wind(node.position, surface_y, node.equivalent_diameter_m) * node.wind_exposure;
            *s = NodeScratch {
                env_temp_k: t_amb,
                env_wind: wind,
                env_wind_speed: libm::sqrt(wind.length_squared()),
                ..NodeScratch::default()
            };

            let rain_flux = (weather.rain_mm_h / 3_600.0) * node.rain_exposure;
            let dm_rain = rain_flux * node.surface_area_m2 * sub_dt;
            if dm_rain > 0.0 {
                evap_sum += mix_water(node, dm_rain, t_amb.clamp(273.15, WATER_BOILING_K));
            } else if weather.drying_mm_h > 0.0 && node.water_kg > 0.0 && node.temperature_k < WATER_BOILING_K {
                let dm_dry = ((weather.drying_mm_h / 3_600.0) * node.surface_area_m2 * node.wind_exposure * sub_dt)
                    .min(node.water_kg);
                node.water_kg -= dm_dry;
                evap_sum += dm_dry;
            }
            let max_abs = node.max_absorbed_water_kg();
            if node.water_kg > max_abs {
                node.water_kg -= (node.water_kg - max_abs) * (1.0 - libm::exp(-sub_dt));
            }

            node.wetness = node.water_kg / node.dry_reference_mass_kg();
            let can_burn = node.profile.combustible
                && node.fuel_kg > 1e-6
                && node.temperature_k >= node.profile.ignition_temp_k
                && node.wetness < node.profile.extinguish_wetness;
            if !can_burn {
                (node.heat_release_kw, node.smoke_rate_kg_s) = (0.0, 0.0);
                continue;
            }

            let wet_scale = (1.0 - node.wetness / node.profile.extinguish_wetness).clamp(0.0, 1.0);
            let fuel_taper = if node.initial_fuel_kg > 1e-6 {
                (node.fuel_kg / (0.05 * node.initial_fuel_kg)).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let rain_supp = if rain_flux > 0.0 && self.config.rain_quench_factor > 0.0 {
                libm::exp(-self.config.rain_quench_factor * rain_flux / self.config.critical_rain_quench_kg_m2_s)
            } else {
                1.0
            };
            let dm_burn =
                (node.profile.burn_rate_kg_m2_s * node.surface_area_m2 * wet_scale * fuel_taper * rain_supp * sub_dt)
                    .min(node.fuel_kg);
            s.dm_burn = dm_burn;
            fuel_sum += dm_burn;

            let burn_rate = dm_burn / sub_dt;
            let q_w = burn_rate * node.profile.heat_of_combustion_j_kg;
            let dm_smoke = dm_burn * node.profile.smoke_yield;
            s.q_comb_w = q_w;
            (node.heat_release_kw, node.smoke_rate_kg_s) = (q_w * 1e-3, burn_rate * node.profile.smoke_yield);
            smoke_sum += dm_smoke;
            let headroom = ((node.profile.flame_temperature_k - node.temperature_k) / 150.0).clamp(0.0, 1.0);
            s.q_self_w = q_w * self.config.flame_feedback_fraction * headroom;
            if track_smoke && dm_smoke > 0.0 {
                node.smoke_accum_s += sub_dt;
                node.smoke_accum_mass_kg += dm_smoke;
            }
        }
        (fuel_sum, evap_sum, smoke_sum)
    }

    fn step_links(&mut self, sub_dt: f64) {
        self.link_plume.clear();
        for (li, link) in self.links.iter().enumerate() {
            let (ia, ib) = (link.a.0, link.b.0);
            let (na, nb) = (&self.nodes[ia], &self.nodes[ib]);
            let dt_ab = na.temperature_k - nb.temperature_k;
            let mut q_sym = 0.0;
            if self.config.enable_radiation && link.radiative_area_m2 > 0.0 && link.view_factor > 0.0 {
                let eps = 0.5 * (na.profile.emissivity + nb.profile.emissivity);
                q_sym += stefan_boltzmann_flux_w(
                    eps,
                    link.radiative_area_m2,
                    link.view_factor,
                    na.temperature_k,
                    nb.temperature_k,
                );
            }
            if self.config.enable_conduction && link.contact_area_m2 > 0.0 {
                let (ka, kb) = (na.profile.thermal_conductivity_w_m_k, nb.profile.thermal_conductivity_w_m_k);
                q_sym += (2.0 * ka * kb / (ka + kb)) * (link.contact_area_m2 / link.distance_m) * dt_ab;
            }
            if self.config.enable_convection && dt_ab.abs() > 1e-6 {
                let (hot, cool) = if dt_ab > 0.0 { (ia, ib) } else { (ib, ia) };
                let area = link.radiative_area_m2.max(link.contact_area_m2);
                if self.node_buf[hot].q_comb_w > 1.0 {
                    let (nh, nc) = (&self.nodes[hot], &self.nodes[cool]);
                    let u = (nc.position - nh.position) / link.distance_m;
                    let v_along = ((self.node_buf[hot].env_wind + self.node_buf[cool].env_wind) * 0.5).dot(u);
                    let wind_f = if v_along >= 0.0 {
                        1.0 + self.config.wind_spread_coeff * libm::pow(v_along, self.config.wind_spread_exponent)
                            / (1.0 + 0.5 * link.distance_m)
                    } else {
                        self.config.upwind_suppression / (1.0 + 0.25 * (-v_along))
                    };
                    let t_mid = 0.5 * (self.node_buf[hot].env_temp_k + self.node_buf[cool].env_temp_k);
                    let buoy_f = if u.y > 0.0 {
                        self.config.buoyant_upward_coeff * u.y * ((nh.temperature_k - t_mid).max(0.0) / t_mid).min(3.0)
                    } else {
                        0.0
                    };
                    let raw_q = self.config.link_base_convection_w_m2_k
                        * (wind_f + buoy_f)
                        * area
                        * (nh.temperature_k - nc.temperature_k);
                    self.node_buf[hot].plume_raw_sum += raw_q;
                    self.link_plume.push((hot, cool, raw_q));
                } else {
                    q_sym += self.config.link_base_convection_w_m2_k * area * dt_ab;
                }
            }
            let g_sym = if dt_ab.abs() > 1e-12 { (q_sym / dt_ab).max(0.0) } else { 0.0 };
            self.link_sym[li] = (q_sym, g_sym);
            self.node_buf[ia].g_sym_sum += g_sym;
            self.node_buf[ib].g_sym_sum += g_sym;
        }

        // Pairwise exponential relaxation for symmetric links: strictly energy-conserving and overshoot-free.
        for (li, link) in self.links.iter().enumerate() {
            let (q_sym, g) = self.link_sym[li];
            if g <= 0.0 {
                continue;
            }
            let (ia, ib) = (link.a.0, link.b.0);
            let ca = self.nodes[ia].total_heat_capacity_j_k() * (g / self.node_buf[ia].g_sym_sum);
            let cb = self.nodes[ib].total_heat_capacity_j_k() * (g / self.node_buf[ib].g_sym_sum);
            let x = (g * (ca + cb) / (ca * cb)) * sub_dt;
            let alpha = if x > 1e-9 { (1.0 - libm::exp(-x)) / x } else { 1.0 - 0.5 * x };
            let e_j = q_sym * sub_dt * alpha;
            self.node_buf[ia].net_link_j -= e_j;
            self.node_buf[ib].net_link_j += e_j;
        }

        let plume_frac = (1.0 - self.config.flame_feedback_fraction).max(0.0);
        for &(hot, cool, raw_q) in &self.link_plume {
            let budget = plume_frac * self.node_buf[hot].q_comb_w;
            let sum = self.node_buf[hot].plume_raw_sum;
            let scale = if sum > budget && sum > 0.0 { budget / sum } else { 1.0 };
            self.node_buf[cool].net_link_j += raw_q * scale * sub_dt;
        }
    }

    fn step_temperatures(&mut self, sub_dt: f64, smoke: &mut Option<&mut SmokeSim>) -> Result<(f64, usize), FireError> {
        let (mut evap, mut puffs) = (0.0, 0);
        for (node, s) in self.nodes.iter_mut().zip(&self.node_buf) {
            let (t_amb, t, c_total) = (s.env_temp_k, node.temperature_k, node.total_heat_capacity_j_k());
            let e_loss_j = if self.config.enable_ambient_losses {
                let h_amb =
                    self.config.ambient_convection_w_m2_k + self.config.wind_convection_coeff * s.env_wind_speed;
                let q_loss = h_amb * node.surface_area_m2 * (t - t_amb)
                    + stefan_boltzmann_flux_w(node.profile.emissivity, node.surface_area_m2, 1.0, t, t_amb);
                let dq_dt = h_amb * node.surface_area_m2
                    + 4.0 * node.profile.emissivity * STEFAN_BOLTZMANN * node.surface_area_m2 * t * t * t;
                (q_loss * sub_dt) * (c_total / (c_total + sub_dt * dq_dt))
            } else {
                0.0
            };

            evap += apply_thermal_energy(node, s.q_self_w * sub_dt + s.net_link_j - e_loss_j);
            if s.dm_burn > 0.0 {
                node.fuel_kg = (node.fuel_kg - s.dm_burn).max(0.0);
                node.char_kg += s.dm_burn * node.profile.char_fraction;
            }
            node.refresh_derived_state(t_amb);

            if let Some(smoke_sim) = smoke.as_deref_mut()
                && node.smoke_accum_s >= self.config.smoke_puff_interval_s
                && node.smoke_accum_mass_kg > smoke_sim.config().min_smoke_mass_kg
            {
                let r_exit = (0.45 * node.equivalent_diameter_m).clamp(0.2, 4.0);
                let (t_init, w_buoy) = SmokeSim::plume_initial_state(node.heat_release_kw, r_exit, t_amb);
                smoke_sim.spawn_puff(SmokePuffSpec {
                    position: node.position + DVec3::new(0.0, (0.35 * node.flame_height_m).clamp(0.25, 2.5), 0.0),
                    velocity: DVec3::new(s.env_wind.x, w_buoy, s.env_wind.z),
                    radius_m: r_exit,
                    temperature_k: t_init,
                    smoke_mass_kg: node.smoke_accum_mass_kg,
                    mass_extinction_m2_kg: node.profile.mass_extinction_m2_kg,
                    soot_density_factor: node.profile.soot_density_factor,
                    max_age_s: smoke_sim.config().default_max_age_s,
                    source: SmokeSourceKind::FirePlume,
                })?;
                (node.smoke_accum_s, node.smoke_accum_mass_kg) = (0.0, 0.0);
                puffs += 1;
            }
        }
        Ok((evap, puffs))
    }

    pub fn metrics(&self) -> FireMetrics {
        let mut m = FireMetrics { total_nodes: self.nodes.len(), ..FireMetrics::default() };
        for n in &self.nodes {
            m.burning_nodes += usize::from(n.state == FireState::Ignited);
            m.burned_out_nodes += usize::from(n.state == FireState::BurnedOut);
            m.total_heat_release_kw += n.heat_release_kw;
            m.max_flame_height_m = m.max_flame_height_m.max(n.flame_height_m);
            m.total_fuel_remaining_kg += n.fuel_kg;
            m.total_char_kg += n.char_kg;
            m.total_water_kg += n.water_kg;
            m.total_smoke_rate_kg_s += n.smoke_rate_kg_s;
            m.max_temperature_k = m.max_temperature_k.max(n.temperature_k);
        }
        m
    }
}

fn mix_water(node: &mut FuelNode, water_kg: f64, water_temp_k: f64) -> f64 {
    if water_kg <= 0.0 {
        return 0.0;
    }
    let (c_solid, c_new) = (node.solid_heat_capacity_j_k(), water_kg * WATER_SPECIFIC_HEAT_J_KG_K);
    if node.temperature_k <= WATER_BOILING_K {
        let c_old = c_solid + node.water_kg * WATER_SPECIFIC_HEAT_J_KG_K;
        node.temperature_k = (c_old * node.temperature_k + c_new * water_temp_k) / (c_old + c_new);
        node.water_kg += water_kg;
        return 0.0;
    }
    let l_v = node.profile.latent_heat_vaporization_j_kg;
    let (e_hot, e_sens, e_lat) = (
        c_solid * (node.temperature_k - WATER_BOILING_K),
        c_new * (WATER_BOILING_K - water_temp_k).max(0.0),
        water_kg * l_v,
    );
    if e_hot >= e_sens + e_lat {
        node.temperature_k = WATER_BOILING_K + (e_hot - e_sens - e_lat) / c_solid;
        water_kg
    } else if e_hot >= e_sens {
        let flashed = (e_hot - e_sens) / l_v;
        node.water_kg += water_kg - flashed;
        node.temperature_k = WATER_BOILING_K;
        flashed
    } else {
        node.temperature_k = (c_solid * node.temperature_k + c_new * water_temp_k) / (c_solid + c_new);
        node.water_kg += water_kg;
        0.0
    }
}

fn apply_thermal_energy(node: &mut FuelNode, energy_j: f64) -> f64 {
    let c_solid = node.solid_heat_capacity_j_k();
    let c_total = c_solid + node.water_kg * WATER_SPECIFIC_HEAT_J_KG_K;
    let t_tent = node.temperature_k + energy_j / c_total;
    if node.water_kg > 0.0 && t_tent > WATER_BOILING_K {
        let (e_excess, l_v) = (c_total * (t_tent - WATER_BOILING_K), node.profile.latent_heat_vaporization_j_kg);
        let e_all = node.water_kg * l_v;
        if e_excess < e_all {
            let dm = e_excess / l_v;
            node.water_kg = (node.water_kg - dm).max(0.0);
            node.temperature_k = WATER_BOILING_K;
            dm
        } else {
            let dm = node.water_kg;
            node.water_kg = 0.0;
            node.temperature_k = WATER_BOILING_K + (e_excess - e_all) / c_solid;
            dm
        }
    } else {
        node.temperature_k = t_tent.max(MIN_TEMP_K);
        0.0
    }
}
