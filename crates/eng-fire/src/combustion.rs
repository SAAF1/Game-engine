//! General 3D thermodynamic combustion graph and fire spread solver.
//!
//! Operates on an arbitrary graph of 3D [`FuelNode`]s linked by [`HeatLink`]s — supporting flat
//! terrain grids, multi-deck wooden ships, multi-story buildings, and scattered props identically.
//!
//! Per-step physics includes:
//! - Exothermic combustion (`Q_comb = m_dot'' * A * Delta H_c`) when `T >= T_ignition`, `fuel > 0`,
//!   and moisture is below `extinguish_wetness`.
//! - Exact phase-change water evaporation with latent heat of vaporization (`2.26 MJ/kg`),
//!   producing the textbook boiling plateau at `373.15 K` and rain/splash extinguishment.
//! - Stefan-Boltzmann radiative exchange (`eps * sigma * A * F * (T_a^4 - T_b^4)`).
//! - Solid thermal conduction and Rothermel-style wind-tilted convective spread driven by `eng-env`.
//! - Heskestad flame height correlation (`L_f = 0.235 * Q_kW^(2/5) - 1.02 * D`).

use crate::error::{FireError, check_gt, check_range, check_vec3};
use crate::fuel::{FuelProfile, WATER_BOILING_K, WATER_SPECIFIC_HEAT_J_KG_K};
use crate::smoke::{CELSIUS_TO_KELVIN, SmokePuffSpec, SmokeSim, SmokeSourceKind};
use eng_core::DVec3;
use eng_env::Moment;
use serde::{Deserialize, Serialize};

/// Stefan-Boltzmann constant sigma, W / (m^2 * K^4) (CODATA 2018 exact).
pub const STEFAN_BOLTZMANN: f64 = 5.670_374_419e-8;

/// Computes exact gray-body Stefan-Boltzmann radiative heat transfer from surface `a` to `b`, W.
///
/// Positive return value means net radiant power flowing from `a` to `b`:
/// `Q_rad = emissivity * sigma * area_m2 * view_factor * (T_a^4 - T_b^4)`.
pub fn stefan_boltzmann_flux_w(emissivity: f64, area_m2: f64, view_factor: f64, t_a_k: f64, t_b_k: f64) -> f64 {
    let t_a2 = t_a_k * t_a_k;
    let t_b2 = t_b_k * t_b_k;
    emissivity * STEFAN_BOLTZMANN * area_m2 * view_factor * (t_a2 * t_a2 - t_b2 * t_b2)
}

/// Computes mean luminous flame height `L_f` [m] using Heskestad's fire plume correlation
/// (Heskestad 1984, *Fire Safety Journal* 7:25-32):
///
/// `L_f = max(0, 0.235 * Q_kW^(2/5) - 1.02 * D)`.
pub fn heskestad_flame_height_m(heat_release_kw: f64, diameter_m: f64) -> f64 {
    if !heat_release_kw.is_finite() || heat_release_kw <= 0.0 || !diameter_m.is_finite() {
        return 0.0;
    }
    let raw = 0.235 * libm::pow(heat_release_kw, 0.4) - 1.02 * diameter_m;
    if raw > 0.0 { raw } else { 0.0 }
}

/// Strongly typed index into a [`CombustionWorld`]'s node array.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct NodeId(pub usize);

/// Combustion lifecycle state of a [`FuelNode`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FireState {
    /// Inert firebreak material (`!profile.combustible`).
    NonCombustible,
    /// Combustible fuel near ambient temperature.
    Unburned,
    /// Combustible fuel warming toward ignition or boiling off moisture.
    Heating,
    /// Actively flaming and releasing combustion heat.
    Ignited,
    /// Hot charred fuel below flaming threshold or damped post-ignition.
    Smoldering,
    /// Combustible mass exhausted.
    BurnedOut,
}

/// Tunable heat-transfer and solver parameters for [`CombustionWorld`], RON-serializable.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CombustionConfig {
    /// Natural convective heat-loss coefficient to ambient air in calm conditions, W/(m^2*K).
    pub ambient_convection_w_m2_k: f64,
    /// Additional forced convective cooling coefficient per m/s of local wind, W/(m^2*K*(m/s)).
    pub wind_convection_coeff: f64,
    /// Baseline inter-node natural convective heat transfer coefficient, W/(m^2*K).
    pub link_base_convection_w_m2_k: f64,
    /// Rothermel-style downwind convective spread amplification factor.
    pub wind_spread_coeff: f64,
    /// Nonlinear exponent on downwind speed component (typically 1.1..=1.5).
    pub wind_spread_exponent: f64,
    /// Residual convective transfer fraction in the upwind direction (0..=1).
    pub upwind_suppression: f64,
    /// Upward buoyant plume convective transfer multiplier for 3D overhead links.
    pub buoyant_upward_coeff: f64,
    /// Fraction of combustion heat release feeding back into the burning node's solid surface.
    pub flame_feedback_fraction: f64,
    /// Critical rain mass flux for flame-zone steam quenching, kg/(m^2*s) (wood ~0.010 kg/(m^2*s) = 36 mm/h).
    pub critical_rain_quench_kg_m2_s: f64,
    /// Strength multiplier on rain flame-zone suppression (0 disables suppression, 1 is textbook).
    pub rain_quench_factor: f64,
    /// Smoke emission puff interval when coupled via [`CombustionWorld::step_with_smoke`], s.
    pub smoke_puff_interval_s: f64,
    /// Enables radiative and convective heat loss to ambient air (disable for closed-system tests).
    pub enable_ambient_losses: bool,
    /// Enables conductive transfer across [`HeatLink`]s.
    pub enable_conduction: bool,
    /// Enables wind-tilted and buoyant convective transfer across [`HeatLink`]s.
    pub enable_convection: bool,
    /// Enables Stefan-Boltzmann radiative transfer across [`HeatLink`]s.
    pub enable_radiation: bool,
    /// Maximum internal integration substep, s.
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
    /// Parses a RON-formatted combustion configuration and validates every field.
    pub fn from_ron(text: &str) -> Result<Self, FireError> {
        let cfg: Self = ron::from_str(text).map_err(|e| FireError::ParseError(e.to_string()))?;
        cfg.validate()?;
        Ok(cfg)
    }

    /// Serializes this configuration to pretty RON after validation.
    pub fn to_ron(&self) -> Result<String, FireError> {
        self.validate()?;
        ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())
            .map_err(|e| FireError::ParseError(e.to_string()))
    }

    /// Rejects NaNs, infinities, and out-of-range parameters.
    pub fn validate(&self) -> Result<(), FireError> {
        check_range("ambient_convection_w_m2_k", self.ambient_convection_w_m2_k, 0.0, 500.0)?;
        check_range("wind_convection_coeff", self.wind_convection_coeff, 0.0, 100.0)?;
        check_range("link_base_convection_w_m2_k", self.link_base_convection_w_m2_k, 0.0, 500.0)?;
        check_range("wind_spread_coeff", self.wind_spread_coeff, 0.0, 100.0)?;
        check_range("wind_spread_exponent", self.wind_spread_exponent, 0.1, 4.0)?;
        check_range("upwind_suppression", self.upwind_suppression, 0.0, 1.0)?;
        check_range("buoyant_upward_coeff", self.buoyant_upward_coeff, 0.0, 200.0)?;
        check_range("flame_feedback_fraction", self.flame_feedback_fraction, 0.0, 1.0)?;
        check_gt("critical_rain_quench_kg_m2_s", self.critical_rain_quench_kg_m2_s, 0.0)?;
        check_range("rain_quench_factor", self.rain_quench_factor, 0.0, 20.0)?;
        check_range("smoke_puff_interval_s", self.smoke_puff_interval_s, 0.02, 30.0)?;
        check_range("max_substep_dt", self.max_substep_dt, 1e-4, 1.0)?;
        Ok(())
    }
}

/// Construction parameters for adding a [`FuelNode`] to [`CombustionWorld`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FuelNodeSpec {
    /// World-space center of this fuel element, m.
    pub position: DVec3,
    /// Exposed burning / rain-catching surface area, m^2.
    pub surface_area_m2: f64,
    /// Initial combustible fuel mass, kg (0 allowed for non-combustible materials).
    pub fuel_kg: f64,
    /// Inert thermal mass (e.g. masonry, stone, iron fittings), kg.
    pub structural_mass_kg: f64,
    /// Initial absorbed liquid water mass, kg.
    pub initial_water_kg: f64,
    /// Initial bulk temperature, K.
    pub initial_temp_k: f64,
    /// Thermodynamic material profile.
    pub profile: FuelProfile,
    /// Exposure to open-sky rainfall (0 = sheltered lower deck/indoors, 1 = fully open).
    pub rain_exposure: f64,
    /// Exposure to external wind (0 = sealed interior, 1 = open deck/terrain).
    pub wind_exposure: f64,
}

impl FuelNodeSpec {
    /// Convenience constructor for a standard exposed dry fuel node at `initial_temp_k` (293.15 K).
    pub fn exposed(position: DVec3, surface_area_m2: f64, fuel_kg: f64, profile: FuelProfile) -> Self {
        let structural_mass_kg = if profile.combustible { 0.0 } else { fuel_kg.max(1.0) };
        let combustible_mass = if profile.combustible { fuel_kg } else { 0.0 };
        Self {
            position,
            surface_area_m2,
            fuel_kg: combustible_mass,
            structural_mass_kg,
            initial_water_kg: 0.0,
            initial_temp_k: 293.15,
            profile,
            rain_exposure: 1.0,
            wind_exposure: 1.0,
        }
    }

    /// Validates all node parameters.
    pub fn validate(&self) -> Result<(), FireError> {
        check_vec3("position", self.position)?;
        check_gt("surface_area_m2", self.surface_area_m2, 0.0)?;
        check_range("fuel_kg", self.fuel_kg, 0.0, 1e9)?;
        check_range("structural_mass_kg", self.structural_mass_kg, 0.0, 1e9)?;
        if self.fuel_kg + self.structural_mass_kg <= 0.0 {
            return Err(FireError::InvalidConfig(
                "fuel_kg + structural_mass_kg must be > 0 so thermal capacity is positive".into(),
            ));
        }
        check_range("initial_water_kg", self.initial_water_kg, 0.0, 1e9)?;
        check_range("initial_temp_k", self.initial_temp_k, 150.0, 5_000.0)?;
        check_range("rain_exposure", self.rain_exposure, 0.0, 1.0)?;
        check_range("wind_exposure", self.wind_exposure, 0.0, 1.0)?;
        self.profile.validate()?;
        Ok(())
    }
}

/// A single thermodynamic fuel or firebreak element in a [`CombustionWorld`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FuelNode {
    pub id: NodeId,
    pub position: DVec3,
    pub surface_area_m2: f64,
    /// Equivalent circular fire diameter `D = sqrt(4 * A / pi)` used by Heskestad's correlation, m.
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
    /// Instantaneous chemical heat release rate Q_dot, kW.
    pub heat_release_kw: f64,
    /// Instantaneous Heskestad mean flame height L_f, m.
    pub flame_height_m: f64,
    /// Fraction of initial combustible fuel consumed (0..=1), usable for structural damage/char shading.
    pub char_fraction: f64,
    /// Instantaneous smoke particulate emission rate, kg/s.
    pub smoke_rate_kg_s: f64,
    /// Current moisture ratio `water_kg / dry_reference_mass_kg`.
    pub wetness: f64,
    /// Internal smoke-emission accumulator for `step_with_smoke`.
    smoke_accum_s: f64,
    smoke_accum_mass_kg: f64,
}

impl FuelNode {
    /// Total solid thermal mass (remaining fuel + char + inert structure), kg.
    pub fn solid_mass_kg(&self) -> f64 {
        (self.fuel_kg + self.char_kg + self.structural_mass_kg).max(1e-3)
    }

    /// Reference dry mass used to define moisture ratio `wetness`, kg.
    pub fn dry_reference_mass_kg(&self) -> f64 {
        (self.initial_fuel_kg + self.structural_mass_kg).max(1e-3)
    }

    /// Solid heat capacity `m_solid * c_p`, J/K.
    pub fn solid_heat_capacity_j_k(&self) -> f64 {
        self.solid_mass_kg() * self.profile.specific_heat_j_kg_k
    }

    /// Total heat capacity including retained liquid water, J/K.
    pub fn total_heat_capacity_j_k(&self) -> f64 {
        self.solid_heat_capacity_j_k() + self.water_kg * WATER_SPECIFIC_HEAT_J_KG_K
    }

    /// Maximum steady liquid water capacity before surface runoff, kg.
    pub fn max_absorbed_water_kg(&self) -> f64 {
        self.dry_reference_mass_kg() * self.profile.water_absorption_capacity
    }

    fn refresh_derived_state(&mut self, ambient_temp_k: f64) {
        self.wetness = self.water_kg / self.dry_reference_mass_kg();
        self.char_fraction =
            if self.initial_fuel_kg > 1e-9 { (1.0 - self.fuel_kg / self.initial_fuel_kg).clamp(0.0, 1.0) } else { 0.0 };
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

/// Directed-pair heat transfer connection between two [`FuelNode`]s.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct HeatLink {
    pub a: NodeId,
    pub b: NodeId,
    /// Center-to-center Euclidean distance, m (> 0).
    pub distance_m: f64,
    /// Solid conductive contact area between the nodes, m^2 (>= 0).
    pub contact_area_m2: f64,
    /// Effective surface area facing each other for radiation and flame convection, m^2 (>= 0).
    pub radiative_area_m2: f64,
    /// Geometric radiative view factor F_{a->b} in [0, 1].
    pub view_factor: f64,
}

/// Aggregate fire metrics across an entire [`CombustionWorld`].
#[derive(Clone, Copy, Debug, PartialEq)]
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

/// Per-step energy and mass summary returned by [`CombustionWorld::step`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StepTelemetry {
    pub fuel_consumed_kg: f64,
    pub water_evaporated_kg: f64,
    pub smoke_emitted_kg: f64,
    pub puffs_spawned: usize,
    pub metrics: FireMetrics,
}

/// Reusable scratch storage keeping [`CombustionWorld::step`] allocation-free in steady state.
#[derive(Clone, Debug, Default)]
struct CombustionScratch {
    q_comb_w: Vec<f64>,
    q_self_w: Vec<f64>,
    net_link_w: Vec<f64>,
    env_temp_k: Vec<f64>,
    env_wind: Vec<DVec3>,
    env_wind_speed: Vec<f64>,
    is_burning: Vec<bool>,
}

impl CombustionScratch {
    fn resize(&mut self, n: usize) {
        self.q_comb_w.resize(n, 0.0);
        self.q_self_w.resize(n, 0.0);
        self.net_link_w.resize(n, 0.0);
        self.env_temp_k.resize(n, 293.15);
        self.env_wind.resize(n, DVec3::ZERO);
        self.env_wind_speed.resize(n, 0.0);
        self.is_burning.resize(n, false);
    }
}

/// General 3D graph-based combustion and fire-spread world.
#[derive(Clone, Debug)]
pub struct CombustionWorld {
    config: CombustionConfig,
    nodes: Vec<FuelNode>,
    links: Vec<HeatLink>,
    time_s: f64,
    scratch: CombustionScratch,
}

impl CombustionWorld {
    /// Creates an empty combustion world with validated configuration.
    pub fn new(config: CombustionConfig) -> Result<Self, FireError> {
        config.validate()?;
        Ok(Self { config, nodes: Vec::new(), links: Vec::new(), time_s: 0.0, scratch: CombustionScratch::default() })
    }

    /// Convenience builder creating an `nx` by `nz` horizontal grid of exposed fuel nodes
    /// (suitable for terrain brush, wooden decks, or plank floors) with 4-connected [`HeatLink`]s.
    ///
    /// Node `(ix, iz)` has `NodeId(iz * nx + ix)` and position
    /// `origin + DVec3::new(ix as f64 * spacing_m, 0.0, iz as f64 * spacing_m)`.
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
        let cell_area = spacing_m * spacing_m;
        for iz in 0..nz {
            for ix in 0..nx {
                let pos = origin + DVec3::new(ix as f64 * spacing_m, 0.0, iz as f64 * spacing_m);
                let spec = FuelNodeSpec::exposed(pos, cell_area, fuel_kg_per_node, profile.clone());
                world.add_node(spec)?;
            }
        }

        // Link 4-connected neighbors with physically scaled contact/radiative areas.
        let contact_area = 0.08 * spacing_m; // ~8 cm plank/bed cross-section thickness per metre width
        let radiative_area = 0.65 * cell_area;
        let view_factor = 0.35;

        for iz in 0..nz {
            for ix in 0..nx {
                let id = NodeId(iz * nx + ix);
                if ix + 1 < nx {
                    world.link_nodes(id, NodeId(iz * nx + (ix + 1)), contact_area, radiative_area, view_factor)?;
                }
                if iz + 1 < nz {
                    world.link_nodes(id, NodeId((iz + 1) * nx + ix), contact_area, radiative_area, view_factor)?;
                }
            }
        }
        Ok(world)
    }

    /// Returns the solver configuration.
    pub fn config(&self) -> &CombustionConfig {
        &self.config
    }

    /// Returns total simulated time elapsed, s.
    pub fn time_s(&self) -> f64 {
        self.time_s
    }

    /// Adds an arbitrary 3D fuel or firebreak node and returns its [`NodeId`].
    pub fn add_node(&mut self, spec: FuelNodeSpec) -> Result<NodeId, FireError> {
        spec.validate()?;
        let id = NodeId(self.nodes.len());
        let eq_d = libm::sqrt(4.0 * spec.surface_area_m2 / std::f64::consts::PI);
        let mut node = FuelNode {
            id,
            position: spec.position,
            surface_area_m2: spec.surface_area_m2,
            equivalent_diameter_m: eq_d,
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

    /// Connects two distinct nodes with a heat-transfer link (conduction, radiation, wind convection).
    pub fn link_nodes(
        &mut self,
        a: NodeId,
        b: NodeId,
        contact_area_m2: f64,
        radiative_area_m2: f64,
        view_factor: f64,
    ) -> Result<(), FireError> {
        if a.0 >= self.nodes.len() {
            return Err(FireError::UnknownNode(a.0));
        }
        if b.0 >= self.nodes.len() {
            return Err(FireError::UnknownNode(b.0));
        }
        if a == b {
            return Err(FireError::SelfLink(a.0));
        }
        check_range("contact_area_m2", contact_area_m2, 0.0, 1e6)?;
        check_range("radiative_area_m2", radiative_area_m2, 0.0, 1e6)?;
        check_range("view_factor", view_factor, 0.0, 1.0)?;

        let delta = self.nodes[b.0].position - self.nodes[a.0].position;
        let distance_m = libm::sqrt(delta.length_squared());
        if distance_m <= 1e-6 {
            return Err(FireError::InvalidConfig("linked nodes must have distinct 3D positions".into()));
        }

        self.links.push(HeatLink { a, b, distance_m, contact_area_m2, radiative_area_m2, view_factor });
        Ok(())
    }

    /// Returns a slice of all fuel nodes.
    pub fn nodes(&self) -> &[FuelNode] {
        &self.nodes
    }

    /// Returns a slice of all heat-transfer links.
    pub fn links(&self) -> &[HeatLink] {
        &self.links
    }

    /// Looks up a node by [`NodeId`].
    pub fn node(&self, id: NodeId) -> Option<&FuelNode> {
        self.nodes.get(id.0)
    }

    /// Looks up a mutable node by [`NodeId`].
    pub fn node_mut(&mut self, id: NodeId) -> Option<&mut FuelNode> {
        self.nodes.get_mut(id.0)
    }

    /// Replaces a node's fuel profile (useful for setting stone firebreaks in a grid).
    pub fn set_node_profile(
        &mut self,
        id: NodeId,
        profile: FuelProfile,
        fuel_kg: f64,
        structural_mass_kg: f64,
    ) -> Result<(), FireError> {
        profile.validate()?;
        check_range("fuel_kg", fuel_kg, 0.0, 1e9)?;
        check_range("structural_mass_kg", structural_mass_kg, 0.0, 1e9)?;
        if fuel_kg + structural_mass_kg <= 0.0 {
            return Err(FireError::InvalidConfig("fuel_kg + structural_mass_kg must be > 0".into()));
        }
        let node = self.nodes.get_mut(id.0).ok_or(FireError::UnknownNode(id.0))?;
        node.profile = profile;
        node.initial_fuel_kg = if node.profile.combustible { fuel_kg } else { 0.0 };
        node.fuel_kg = node.initial_fuel_kg;
        node.char_kg = 0.0;
        node.structural_mass_kg =
            if node.profile.combustible { structural_mass_kg } else { structural_mass_kg.max(fuel_kg) };
        node.heat_release_kw = 0.0;
        node.smoke_rate_kg_s = 0.0;
        node.refresh_derived_state(293.15);
        Ok(())
    }

    /// Raises a node's temperature to at least `target_temp_k` (e.g. torch or incendiary ignition).
    ///
    /// Note: non-combustible nodes warm up thermally without ever igniting; wet nodes with
    /// absorbed moisture will still boil off water if heated through `add_heat` or `step`.
    pub fn ignite(&mut self, id: NodeId, target_temp_k: f64) -> Result<(), FireError> {
        check_range("target_temp_k", target_temp_k, 150.0, 4_000.0)?;
        let node = self.nodes.get_mut(id.0).ok_or(FireError::UnknownNode(id.0))?;
        if target_temp_k > node.temperature_k {
            node.temperature_k = target_temp_k;
        }
        if node.profile.combustible
            && node.fuel_kg > 1e-6
            && node.temperature_k >= node.profile.ignition_temp_k
            && node.wetness < node.profile.extinguish_wetness
        {
            let q_w = node.profile.burn_rate_kg_m2_s * node.surface_area_m2 * node.profile.heat_of_combustion_j_kg;
            node.heat_release_kw = q_w * 1e-3;
        }
        node.refresh_derived_state(293.15);
        Ok(())
    }

    /// Injects external thermal energy `joules` into a node, respecting liquid water boiling at 373.15 K.
    pub fn add_heat(&mut self, id: NodeId, joules: f64) -> Result<(), FireError> {
        if !joules.is_finite() {
            return Err(FireError::InvalidStep(format!("joules must be finite, got {joules}")));
        }
        let node = self.nodes.get_mut(id.0).ok_or(FireError::UnknownNode(id.0))?;
        let _evap = apply_thermal_energy(node, joules);
        node.refresh_derived_state(293.15);
        Ok(())
    }

    /// Applies liquid water (`water_kg` at `water_temp_k`, e.g. fire bucket or wave overwash) to a node.
    ///
    /// Computes exact sensible cooling + steam flashing (`latent_heat_vaporization_j_kg = 2.26 MJ/kg`).
    pub fn apply_water(&mut self, id: NodeId, water_kg: f64, water_temp_k: f64) -> Result<f64, FireError> {
        if !water_kg.is_finite() || water_kg < 0.0 {
            return Err(FireError::InvalidStep(format!("water_kg must be finite and >= 0, got {water_kg}")));
        }
        check_range("water_temp_k", water_temp_k, 273.15, WATER_BOILING_K)?;
        let node = self.nodes.get_mut(id.0).ok_or(FireError::UnknownNode(id.0))?;
        if water_kg == 0.0 {
            return Ok(0.0);
        }

        let c_solid = node.solid_heat_capacity_j_k();
        let l_v = node.profile.latent_heat_vaporization_j_kg;
        let flashed_kg;

        if node.temperature_k <= WATER_BOILING_K {
            let c_existing = c_solid + node.water_kg * WATER_SPECIFIC_HEAT_J_KG_K;
            let c_new = water_kg * WATER_SPECIFIC_HEAT_J_KG_K;
            node.temperature_k = (c_existing * node.temperature_k + c_new * water_temp_k) / (c_existing + c_new);
            node.water_kg += water_kg;
            flashed_kg = 0.0;
        } else {
            let e_hot = c_solid * (node.temperature_k - WATER_BOILING_K);
            let e_sens = water_kg * WATER_SPECIFIC_HEAT_J_KG_K * (WATER_BOILING_K - water_temp_k);
            let e_lat = water_kg * l_v;
            if e_hot >= e_sens + e_lat {
                flashed_kg = water_kg;
                node.temperature_k = WATER_BOILING_K + (e_hot - e_sens - e_lat) / c_solid;
            } else if e_hot >= e_sens {
                flashed_kg = (e_hot - e_sens) / l_v;
                node.water_kg += water_kg - flashed_kg;
                node.temperature_k = WATER_BOILING_K;
            } else {
                flashed_kg = 0.0;
                let c_new = water_kg * WATER_SPECIFIC_HEAT_J_KG_K;
                node.temperature_k = (c_solid * node.temperature_k + c_new * water_temp_k) / (c_solid + c_new);
                node.water_kg += water_kg;
            }
        }

        // If cooling dropped below ignition or wetness reached extinguish threshold, quench flaming immediately.
        let wetness = node.water_kg / node.dry_reference_mass_kg();
        if node.temperature_k < node.profile.ignition_temp_k || wetness >= node.profile.extinguish_wetness {
            node.heat_release_kw = 0.0;
            node.smoke_rate_kg_s = 0.0;
        }
        node.refresh_derived_state(water_temp_k);
        Ok(flashed_kg)
    }

    /// Computes instantaneous Stefan-Boltzmann radiative flux [W] across the first link joining `a` and `b`.
    pub fn link_radiative_flux_w(&self, a: NodeId, b: NodeId) -> Result<f64, FireError> {
        if a.0 >= self.nodes.len() {
            return Err(FireError::UnknownNode(a.0));
        }
        if b.0 >= self.nodes.len() {
            return Err(FireError::UnknownNode(b.0));
        }
        let link = self
            .links
            .iter()
            .find(|l| (l.a == a && l.b == b) || (l.a == b && l.b == a))
            .ok_or_else(|| FireError::InvalidStep(format!("no heat link connecting node {} and {}", a.0, b.0)))?;

        let na = &self.nodes[a.0];
        let nb = &self.nodes[b.0];
        let eps_eff = 0.5 * (na.profile.emissivity + nb.profile.emissivity);
        Ok(stefan_boltzmann_flux_w(
            eps_eff,
            link.radiative_area_m2,
            link.view_factor,
            na.temperature_k,
            nb.temperature_k,
        ))
    }

    /// Advances combustion, heat transfer, and moisture evaporation by `dt` seconds.
    pub fn step(&mut self, dt: f64, env: &Moment<'_>, surface_y: f64) -> Result<StepTelemetry, FireError> {
        self.step_internal(dt, env, surface_y, None)
    }

    /// Advances combustion and couples emitted smoke directly into `smoke` (also stepping `smoke` by `dt`).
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
        if !dt.is_finite() || dt <= 0.0 {
            return Err(FireError::InvalidStep(format!("dt must be finite and > 0, got {dt}")));
        }
        if !surface_y.is_finite() {
            return Err(FireError::InvalidStep(format!("surface_y must be finite, got {surface_y}")));
        }

        let substeps = (libm::ceil(dt / self.config.max_substep_dt) as usize).max(1);
        let sub_dt = dt / (substeps as f64);

        let mut total_fuel_consumed = 0.0;
        let mut total_water_evap = 0.0;
        let mut total_smoke_emitted = 0.0;
        let mut total_puffs_spawned = 0;

        let n = self.nodes.len();
        self.scratch.resize(n);

        for _ in 0..substeps {
            // 1. Sample eng-env weather & wind per node and evaluate instantaneous combustion rates.
            for i in 0..n {
                let node = &mut self.nodes[i];
                let weather = env.weather(node.position, surface_y);
                let t_amb = weather.temperature_c + CELSIUS_TO_KELVIN;
                let wind = env.wind(node.position, surface_y, node.equivalent_diameter_m) * node.wind_exposure;
                let wind_speed = libm::sqrt(wind.length_squared());

                self.scratch.env_temp_k[i] = t_amb;
                self.scratch.env_wind[i] = wind;
                self.scratch.env_wind_speed[i] = wind_speed;
                self.scratch.net_link_w[i] = 0.0;

                // Rain deposition flux [kg / (m^2 * s)]: 1 mm/h == (1 / 3600) kg / (m^2 * s).
                let rain_flux_kg_m2_s = (weather.rain_mm_h / 3_600.0) * node.rain_exposure;
                let dm_rain = rain_flux_kg_m2_s * node.surface_area_m2 * sub_dt;

                // Cool rain immediately mixes thermally or flashes on hot surfaces.
                if dm_rain > 0.0 {
                    let c_solid = node.solid_heat_capacity_j_k();
                    if node.temperature_k <= WATER_BOILING_K {
                        let c_old = c_solid + node.water_kg * WATER_SPECIFIC_HEAT_J_KG_K;
                        let c_new = dm_rain * WATER_SPECIFIC_HEAT_J_KG_K;
                        node.temperature_k = (c_old * node.temperature_k + c_new * t_amb) / (c_old + c_new);
                        node.water_kg += dm_rain;
                    } else {
                        let l_v = node.profile.latent_heat_vaporization_j_kg;
                        let e_need = dm_rain * (WATER_SPECIFIC_HEAT_J_KG_K * (WATER_BOILING_K - t_amb).max(0.0) + l_v);
                        let e_avail = c_solid * (node.temperature_k - WATER_BOILING_K);
                        if e_avail >= e_need {
                            node.temperature_k -= e_need / c_solid;
                            total_water_evap += dm_rain;
                        } else {
                            let e_sens = dm_rain * WATER_SPECIFIC_HEAT_J_KG_K * (WATER_BOILING_K - t_amb).max(0.0);
                            if e_avail >= e_sens {
                                let boiled = (e_avail - e_sens) / l_v;
                                total_water_evap += boiled;
                                node.water_kg += dm_rain - boiled;
                                node.temperature_k = WATER_BOILING_K;
                            } else {
                                let c_new = dm_rain * WATER_SPECIFIC_HEAT_J_KG_K;
                                node.temperature_k = (c_solid * node.temperature_k + c_new * t_amb) / (c_solid + c_new);
                                node.water_kg += dm_rain;
                            }
                        }
                    }
                } else if weather.drying_mm_h > 0.0 && node.water_kg > 0.0 && node.temperature_k < WATER_BOILING_K {
                    // Ambient wind/dry-air drying from eng-env Weather::drying_mm_h.
                    let dm_dry = ((weather.drying_mm_h / 3_600.0) * node.surface_area_m2 * node.wind_exposure * sub_dt)
                        .min(node.water_kg);
                    node.water_kg -= dm_dry;
                    total_water_evap += dm_dry;
                }

                // Natural runoff of excess water beyond absorption capacity (gentle 1 s drainage time).
                let max_abs = node.max_absorbed_water_kg();
                if node.water_kg > max_abs {
                    let excess = node.water_kg - max_abs;
                    node.water_kg -= excess * (1.0 - libm::exp(-sub_dt));
                }

                let wetness = node.water_kg / node.dry_reference_mass_kg();
                node.wetness = wetness;

                // Evaluate flaming combustion.
                let can_burn = node.profile.combustible
                    && node.fuel_kg > 1e-6
                    && node.temperature_k >= node.profile.ignition_temp_k
                    && wetness < node.profile.extinguish_wetness;

                if can_burn {
                    let wet_scale = if node.profile.extinguish_wetness > 1e-6 {
                        (1.0 - wetness / node.profile.extinguish_wetness).clamp(0.0, 1.0)
                    } else {
                        1.0
                    };
                    let fuel_taper = if node.initial_fuel_kg > 1e-6 {
                        (node.fuel_kg / (0.05 * node.initial_fuel_kg)).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    // Rain flame-zone steam inerting (Rasbash critical water application rate).
                    let rain_suppression = if rain_flux_kg_m2_s > 0.0 && self.config.rain_quench_factor > 0.0 {
                        libm::exp(
                            -self.config.rain_quench_factor * rain_flux_kg_m2_s
                                / self.config.critical_rain_quench_kg_m2_s,
                        )
                    } else {
                        1.0
                    };

                    let dm_burn = (node.profile.burn_rate_kg_m2_s
                        * node.surface_area_m2
                        * wet_scale
                        * fuel_taper
                        * rain_suppression
                        * sub_dt)
                        .min(node.fuel_kg);

                    node.fuel_kg -= dm_burn;
                    node.char_kg += dm_burn * node.profile.char_fraction;
                    total_fuel_consumed += dm_burn;

                    let burn_rate_actual = dm_burn / sub_dt;
                    let q_w = burn_rate_actual * node.profile.heat_of_combustion_j_kg;
                    let smoke_rate = burn_rate_actual * node.profile.smoke_yield;
                    let dm_smoke = dm_burn * node.profile.smoke_yield;

                    self.scratch.q_comb_w[i] = q_w;
                    self.scratch.is_burning[i] = q_w > 1.0;
                    node.heat_release_kw = q_w * 1e-3;
                    node.smoke_rate_kg_s = smoke_rate;
                    total_smoke_emitted += dm_smoke;

                    // Second-Law bounded flame-to-surface heat feedback: approaches T_flame smoothly.
                    let headroom = ((node.profile.flame_temperature_k - node.temperature_k) / 150.0).clamp(0.0, 1.0);
                    self.scratch.q_self_w[i] = q_w * self.config.flame_feedback_fraction * headroom;

                    // Accumulate smoke mass for coupled SmokeSim puff spawning.
                    if smoke.is_some() && dm_smoke > 0.0 {
                        node.smoke_accum_s += sub_dt;
                        node.smoke_accum_mass_kg += dm_smoke;
                    }
                } else {
                    self.scratch.q_comb_w[i] = 0.0;
                    self.scratch.q_self_w[i] = 0.0;
                    self.scratch.is_burning[i] = false;
                    node.heat_release_kw = 0.0;
                    node.smoke_rate_kg_s = 0.0;
                }
            }

            // 2. Evaluate all pairwise HeatLinks synchronously (deterministic, order-independent).
            for link in &self.links {
                let ia = link.a.0;
                let ib = link.b.0;
                let na = &self.nodes[ia];
                let nb = &self.nodes[ib];
                let t_a = na.temperature_k;
                let t_b = nb.temperature_k;

                // 2a. Stefan-Boltzmann radiative heat exchange (symmetric, energy-conserving).
                if self.config.enable_radiation && link.radiative_area_m2 > 0.0 && link.view_factor > 0.0 {
                    let eps_eff = 0.5 * (na.profile.emissivity + nb.profile.emissivity);
                    let q_rad = stefan_boltzmann_flux_w(eps_eff, link.radiative_area_m2, link.view_factor, t_a, t_b);
                    self.scratch.net_link_w[ia] -= q_rad;
                    self.scratch.net_link_w[ib] += q_rad;
                }

                // 2b. Solid thermal conduction (harmonic mean k_eff, symmetric, energy-conserving).
                if self.config.enable_conduction && link.contact_area_m2 > 0.0 {
                    let k_a = na.profile.thermal_conductivity_w_m_k;
                    let k_b = nb.profile.thermal_conductivity_w_m_k;
                    let k_eff = (2.0 * k_a * k_b) / (k_a + k_b);
                    let q_cond = k_eff * (link.contact_area_m2 / link.distance_m) * (t_a - t_b);
                    self.scratch.net_link_w[ia] -= q_cond;
                    self.scratch.net_link_w[ib] += q_cond;
                }

                // 2c. Wind-tilted & buoyant upward convective heat transfer (Rothermel-style flame spread).
                if self.config.enable_convection && (t_a - t_b).abs() > 1e-6 {
                    let (hot, cool) = if t_a > t_b { (ia, ib) } else { (ib, ia) };
                    let n_hot = &self.nodes[hot];
                    let n_cool = &self.nodes[cool];
                    let area_conv = link.radiative_area_m2.max(link.contact_area_m2);

                    if self.scratch.is_burning[hot] {
                        let u_dir = (n_cool.position - n_hot.position) / link.distance_m;
                        let wind = (self.scratch.env_wind[hot] + self.scratch.env_wind[cool]) * 0.5;
                        let v_along = wind.dot(u_dir);

                        let wind_factor = if v_along >= 0.0 {
                            1.0 + self.config.wind_spread_coeff * libm::pow(v_along, self.config.wind_spread_exponent)
                                / (1.0 + 0.5 * link.distance_m)
                        } else {
                            self.config.upwind_suppression / (1.0 + 0.25 * (-v_along))
                        };

                        // Upward buoyant hot-gas flow for multi-deck ships / multi-story structures.
                        let t_amb_mid = 0.5 * (self.scratch.env_temp_k[hot] + self.scratch.env_temp_k[cool]);
                        let buoy_factor = if u_dir.y > 0.0 {
                            let rel_dt = ((n_hot.temperature_k - t_amb_mid).max(0.0) / t_amb_mid).min(3.0);
                            self.config.buoyant_upward_coeff * u_dir.y * rel_dt
                        } else {
                            0.0
                        };

                        let h_conv = self.config.link_base_convection_w_m2_k * (wind_factor + buoy_factor);
                        let raw_q_conv = h_conv * area_conv * (n_hot.temperature_k - n_cool.temperature_k);
                        // Plume gas from the burning node's convective release heats the neighbor
                        // without exceeding available plume convective enthalpy.
                        let plume_cap =
                            (1.0 - self.config.flame_feedback_fraction).max(0.1) * self.scratch.q_comb_w[hot];
                        let q_conv = raw_q_conv.min(plume_cap);
                        self.scratch.net_link_w[cool] += q_conv;
                    } else {
                        // Non-burning nodes exchange gentle natural gap convection (strictly energy-conserving).
                        let q_conv = self.config.link_base_convection_w_m2_k
                            * area_conv
                            * (n_hot.temperature_k - n_cool.temperature_k);
                        self.scratch.net_link_w[hot] -= q_conv;
                        self.scratch.net_link_w[cool] += q_conv;
                    }
                }
            }

            // 3. Semi-implicit temperature & phase-change water evaporation update per node.
            for i in 0..n {
                let node = &mut self.nodes[i];
                let t_amb = self.scratch.env_temp_k[i];
                let t = node.temperature_k;
                let c_total = node.total_heat_capacity_j_k();

                let (q_loss_w, dq_loss_dt) = if self.config.enable_ambient_losses {
                    let h_amb = self.config.ambient_convection_w_m2_k
                        + self.config.wind_convection_coeff * self.scratch.env_wind_speed[i];
                    let q_conv_amb = h_amb * node.surface_area_m2 * (t - t_amb);
                    let q_rad_amb =
                        stefan_boltzmann_flux_w(node.profile.emissivity, node.surface_area_m2, 1.0, t, t_amb);
                    let dq_dt = h_amb * node.surface_area_m2
                        + 4.0 * node.profile.emissivity * STEFAN_BOLTZMANN * node.surface_area_m2 * t * t * t;
                    (q_conv_amb + q_rad_amb, dq_dt)
                } else {
                    (0.0, 0.0)
                };

                let q_net_w = self.scratch.q_self_w[i] + self.scratch.net_link_w[i] - q_loss_w;
                // Semi-implicit stabilization of stiff T^4 ambient losses: exact as dt -> 0, unconditionally stable.
                let denom = c_total + sub_dt * dq_loss_dt;
                let effective_energy_j = (q_net_w * sub_dt) * (c_total / denom);
                let evap_kg = apply_thermal_energy(node, effective_energy_j);
                total_water_evap += evap_kg;

                // Keep temperature physical (cannot drop below 150 K).
                if node.temperature_k < 150.0 {
                    node.temperature_k = 150.0;
                }
                node.refresh_derived_state(t_amb);

                // Spawn buoyant smoke puffs when coupled to SmokeSim.
                if let Some(ref mut smoke_sim) = smoke
                    && node.smoke_accum_s >= self.config.smoke_puff_interval_s
                    && node.smoke_accum_mass_kg > smoke_sim.config().min_smoke_mass_kg
                {
                    let r_exit = (0.45 * node.equivalent_diameter_m).clamp(0.2, 4.0);
                    let (t_init, w_buoy) = SmokeSim::plume_initial_state(node.heat_release_kw, r_exit, t_amb);
                    let spawn_y_offset = (0.35 * node.flame_height_m).clamp(0.25, 2.5);
                    let spawn_pos = node.position + DVec3::new(0.0, spawn_y_offset, 0.0);
                    let local_wind = self.scratch.env_wind[i];
                    let spec = SmokePuffSpec {
                        position: spawn_pos,
                        velocity: DVec3::new(local_wind.x, w_buoy, local_wind.z),
                        radius_m: r_exit,
                        temperature_k: t_init,
                        smoke_mass_kg: node.smoke_accum_mass_kg,
                        mass_extinction_m2_kg: node.profile.mass_extinction_m2_kg,
                        soot_density_factor: node.profile.soot_density_factor,
                        max_age_s: smoke_sim.config().default_max_age_s,
                        source: SmokeSourceKind::FirePlume,
                    };
                    smoke_sim.spawn_puff(spec)?;
                    node.smoke_accum_s = 0.0;
                    node.smoke_accum_mass_kg = 0.0;
                    total_puffs_spawned += 1;
                }
            }

            if let Some(ref mut smoke_sim) = smoke {
                smoke_sim.step(sub_dt, env, surface_y)?;
            }

            self.time_s += sub_dt;
        }

        Ok(StepTelemetry {
            fuel_consumed_kg: total_fuel_consumed,
            water_evaporated_kg: total_water_evap,
            smoke_emitted_kg: total_smoke_emitted,
            puffs_spawned: total_puffs_spawned,
            metrics: self.metrics(),
        })
    }

    /// Computes aggregate fire telemetry across all nodes.
    pub fn metrics(&self) -> FireMetrics {
        let mut burning = 0;
        let mut burned_out = 0;
        let mut total_q_kw = 0.0;
        let mut max_flame = 0.0_f64;
        let mut total_fuel = 0.0;
        let mut total_char = 0.0;
        let mut total_water = 0.0;
        let mut total_smoke_rate = 0.0;
        let mut max_temp = 0.0_f64;

        for n in &self.nodes {
            match n.state {
                FireState::Ignited => burning += 1,
                FireState::BurnedOut => burned_out += 1,
                _ => {}
            }
            total_q_kw += n.heat_release_kw;
            if n.flame_height_m > max_flame {
                max_flame = n.flame_height_m;
            }
            total_fuel += n.fuel_kg;
            total_char += n.char_kg;
            total_water += n.water_kg;
            total_smoke_rate += n.smoke_rate_kg_s;
            if n.temperature_k > max_temp {
                max_temp = n.temperature_k;
            }
        }

        FireMetrics {
            total_nodes: self.nodes.len(),
            burning_nodes: burning,
            burned_out_nodes: burned_out,
            total_heat_release_kw: total_q_kw,
            max_flame_height_m: max_flame,
            total_fuel_remaining_kg: total_fuel,
            total_char_kg: total_char,
            total_water_kg: total_water,
            total_smoke_rate_kg_s: total_smoke_rate,
            max_temperature_k: max_temp,
        }
    }
}

/// Applies net thermal energy `energy_j` to `node`, enforcing the textbook phase-change
/// boiling plateau at `WATER_BOILING_K` (373.15 K) while liquid water remains.
/// Returns evaporated water mass in kg.
fn apply_thermal_energy(node: &mut FuelNode, energy_j: f64) -> f64 {
    let c_solid = node.solid_heat_capacity_j_k();
    let c_total = c_solid + node.water_kg * WATER_SPECIFIC_HEAT_J_KG_K;
    let t_tent = node.temperature_k + energy_j / c_total;

    if node.water_kg > 0.0 && t_tent > WATER_BOILING_K {
        let e_excess = c_total * (t_tent - WATER_BOILING_K);
        let l_v = node.profile.latent_heat_vaporization_j_kg;
        let e_all = node.water_kg * l_v;
        if e_excess < e_all {
            let dm_evap = e_excess / l_v;
            node.water_kg = (node.water_kg - dm_evap).max(0.0);
            node.temperature_k = WATER_BOILING_K;
            dm_evap
        } else {
            let dm_evap = node.water_kg;
            node.water_kg = 0.0;
            let e_rem = e_excess - e_all;
            node.temperature_k = WATER_BOILING_K + e_rem / c_solid;
            dm_evap
        }
    } else {
        node.temperature_k = t_tent;
        0.0
    }
}
