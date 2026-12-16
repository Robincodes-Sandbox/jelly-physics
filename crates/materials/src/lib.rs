//! The material table and solver settings, loaded from TOML with units in the key names (ADR 0003).

pub use compaction::Line;
use serde::Deserialize;

pub mod air_thermo;
mod compaction;
mod contract;
mod flatworld;
pub use flatworld::{BodyDepth, FlatworldSettings};
pub mod edit;
mod phase;
mod pore;
mod settle_mode;

pub use phase::Phase;
pub use pore::{Pair, PoreSettings, Pores, Wetting, pair, takes};
pub use settle_mode::SettleModeSettings;

pub const MATERIALS_TOML: &str = include_str!("../../../data/materials.toml");
pub const SETTINGS_TOML: &str = include_str!("../../../data/settings.toml");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Family {
    /// Holds its shape: anchored world pixels when painted, a rigid body when it moves (ADR 0017).
    Solid,
    Liquid,
    Granular,
}

/// Index into the table; 0 is empty space.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct MaterialId(pub u16);

impl MaterialId {
    pub const EMPTY: MaterialId = MaterialId(0);
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Material {
    /// Structural boundary that can only be removed by an explicit world edit.
    #[serde(default)]
    pub protected: bool,
    pub name: String,
    pub family: Family,
    pub density_kg_m3: f32,
    #[serde(default)]
    pub viscosity_pa_s: f32,
    /// Liquids that thicken as they cool (ADR 0045): the viscosity at `temperature_cold_c`, log-linear in temperature
    /// from `viscosity_pa_s` at `temperature_c`, held at either end beyond them. Zero where the viscosity is fixed.
    #[serde(default)]
    pub viscosity_cold_pa_s: f32,
    #[serde(default)]
    pub temperature_cold_c: f32,
    /// Rate-dependent viscosity (ADR 0077): the viscosity a liquid tends to when sheared far past
    /// `shear_rate_critical_per_s`, the shear rate where it is halfway there, and how sharp the step is (an integer, so
    /// the CPU's power is repeated multiplication). Above `viscosity_pa_s` it thickens under shear (oobleck), below it
    /// it thins. Zero exponent: the viscosity does not follow the rate.
    #[serde(default)]
    pub viscosity_sheared_pa_s: f32,
    #[serde(default)]
    pub shear_rate_critical_per_s: f32,
    #[serde(default)]
    pub shear_exponent: u32,
    #[serde(default)]
    pub friction_angle_deg: f32,
    #[serde(default)]
    pub cohesion_pa: f32,
    /// A loose powder can lose contact cohesion in rapid dry flow (ADR 0156).
    #[serde(default)]
    pub dry_powder: bool,
    /// ADR 0038: physical grain size and solid density, independent of a parcel's dry bulk density.
    /// Optional together; zero retains the existing pixel-blob slip for rows not yet measured.
    #[serde(default)]
    pub grain_diameter_m: f32,
    #[serde(default)]
    pub particle_density_kg_m3: f32,
    /// Elastoplastic grains (ADR 0009): the elastic response under the yield surface.
    #[serde(default)]
    pub youngs_modulus_pa: f32,
    #[serde(default)]
    pub poisson_ratio: f32,
    /// Solids: the coefficient of restitution of a collision with a like body. Their Coulomb friction is
    /// tan(friction_angle_deg), the same law grains use.
    #[serde(default)]
    pub restitution: f32,
    pub colour_rgb: [u8; 3],
    #[serde(default)]
    pub deep_rgb: Option<[u8; 3]>,
    #[serde(default)]
    pub absorption_per_m: f32,
    #[serde(default)]
    pub colour_spread: f32,
    /// Heat (ADR 0045): the capacity, the conductivity, the emissivity of its surface, and the temperature it
    /// spawns at.
    #[serde(default)]
    pub specific_heat_j_kg_k: f32,
    #[serde(default)]
    pub conductivity_w_m_k: f32,
    #[serde(default)]
    pub emissivity: f32,
    #[serde(default = "ambient_c")]
    pub temperature_c: f32,
    /// Phase change (ADR 0048, `phase.rs`): a liquid's melting point, its latent heat of fusion and the row it
    /// freezes to; that row names the liquid it melts back to and takes the rest from it.
    #[serde(default)]
    pub melt_c: f32,
    #[serde(default)]
    pub latent_j_kg: f32,
    #[serde(default)]
    pub frozen: Option<String>,
    #[serde(default)]
    pub melted: Option<String>,
    /// The row's place on its pair's curve, from the above at load.
    #[serde(skip)]
    pub phase: Phase,
    /// Vaporising (ADR 0052): at a surface above `boil_c` the heat past it goes into vapour at `vapour_latent_j_kg`,
    /// the vapour being `vapour`, "steam" or "fuel"; none without a boiling point.
    #[serde(default)]
    pub boil_c: Option<f32>,
    #[serde(default)]
    pub vapour_latent_j_kg: f32,
    #[serde(default)]
    pub vapour: Option<Vapour>,
    /// Film boiling (ADR 0077): a liquid that boils on contact (Leidenfrost) meets what it touches through a film of its
    /// vapour, this heat transfer coefficient, W/m2 K; its half cell of conduction is replaced by the film's where that
    /// conducts better. Zero for none.
    #[serde(default)]
    pub film_w_m2_k: f32,
    /// Dissolving (ADR 0053): a grain that goes into the liquid `soluble_in` up to `solubility_kg_kg` a kg of it, at the
    /// rate diffusion from grains `grain_m` across of `crystal_density_kg_m3` gives (`diffusivity_m2_s`); the
    /// solution's density rises by `solution_density_kg_m3` times the dissolved mass fraction.
    #[serde(default)]
    pub soluble_in: Option<String>,
    #[serde(default)]
    pub solubility_kg_kg: f32,
    #[serde(default)]
    pub diffusivity_m2_s: f32,
    #[serde(default)]
    pub grain_m: f32,
    #[serde(default)]
    pub crystal_density_kg_m3: f32,
    #[serde(default)]
    pub solution_density_kg_m3: f32,
    /// Thermal expansion (ADR 0074): the volumetric coefficient, 1/K, about the spawn temperature, so a liquid's
    /// density is its own over 1 + this times the warming; warm liquid rises, cool sinks. Zero for none.
    #[serde(default)]
    pub expansion_per_k: f32,
    /// Impact (ADR 0064): the energy a cubic metre takes to break (a solid) or throw (a grain), J/m3; zero for one an
    /// impact passes through or, for a solid, never breaks. A broken solid's pixels fly as `debris`.
    #[serde(default)]
    pub impact_pa: f32,
    /// Cratering (pixel-game-4#89): the energy a cubic metre takes to dig out under a blast, J/m3, where it is not
    /// `impact_pa`: a blast's gas heaves ground out along its weakest paths rather than crushing it as a round does.
    /// Zero for `impact_pa`; nothing `impact_pa` never breaks is dug.
    #[serde(default)]
    pub crater_pa: f32,
    /// Penetration (pixel-game-4#248): the dynamic target resistance a round's nose meets boring through a body of this,
    /// Pa (Tate's R_t, the strength term of the Poncelet law the ground uses, impact.rs). Zero: a round does not bore
    /// it, it stops or glances as on what nothing breaks.
    #[serde(default)]
    pub target_resistance_pa: f32,
    /// Sparks (pixel-game-4#206): the mean number of glowing flecks a 5.56 mm round (4 g at 900 m/s, 1620 J) throws
    /// when all its energy goes into this material; a strike spends a share of that and throws that share of these.
    /// Zero for what throws none (wood, soil, sand, snow, ice, every liquid).
    #[serde(default)]
    pub sparks_per_hit: f32,
    /// Pore flow (pixel-game-4#160 stage 0): a grain's intrinsic permeability, m2. A liquid in a cell mostly of grains
    /// moves through them at Darcy's speed under its own weight, k rho g / mu, not at a blob's drag. Grains only.
    #[serde(default)]
    pub permeability_m2: f32,
    /// Pore water (pixel-game-4#160 stage 1, pore.rs): None where a grain holds none.
    #[serde(default)]
    pub pore: Option<Pores>,
    /// A liquid's wetting (pixel-game-4#193, pore.rs): None where it never enters pores.
    #[serde(default)]
    pub wetting: Option<Wetting>,
    /// Compaction (ADR 0102, `compaction.rs`): the void ratio at the row's density, the compression index, the
    /// stress where the line bends, Pa, and the densest it packs. Zero index: it does not compact.
    #[serde(default)]
    pub void_ratio: f32,
    #[serde(default)]
    pub compression_index: f32,
    #[serde(default)]
    pub compression_stress_pa: f32,
    #[serde(default)]
    pub dense_density_kg_m3: f32,
    #[serde(default)]
    pub debris: Option<String>,
    /// Losing its hold (pixel-game-4#224): ground packed from a grain falls apart into its `debris` rather than as one
    /// piece, and holds only on what is under it, as a grain has no strength to hang from its side.
    #[serde(default)]
    pub loosens: bool,
    /// Pieces poured with a liquid (ADR 0086): the grain `carries` names, as clumps of two pixels held as one rigid
    /// piece, taking this share of the pour's pixels. None for a plain liquid.
    #[serde(default)]
    pub carries: Option<String>,
    #[serde(default)]
    pub carries_share: f32,
    pub source: String,
}

/// What a material gives off when it boils (ADR 0052): the air's species it becomes.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Vapour {
    Steam,
    Fuel,
    /// Nitrogen boiled off a cryogenic liquid (ADR 0077). The air carries it in the steam slot: what shows is the fog
    /// of the air's moisture it chills, and the air's temperature does the rest, so the cold vapour sinks.
    Nitrogen,
}

/// The ambient temperature enthalpy is measured from: a zeroed enthalpy is 20 C (ADR 0043).
pub const AMBIENT_C: f32 = 20.0;
/// A thick liquid heated past its spawn point runs thinner along its curve, never thinner than water.
pub const THINNEST_PA_S: f32 = 1e-3;

fn ambient_c() -> f32 {
    AMBIENT_C
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MatterSettings {
    pub granular_model: GranularModel,
    pub elastic_cfl: f32,
    pub cfl: f32,
    pub max_substeps: u32,
    pub max_substep_s: f32,
    pub matter_cell_fill: f32,
    pub density_correction: f32,
    pub correction_max_iterations: u32,
    pub flip_relax_s: f32,
    pub viscosity_min_pa_s: f32,
    pub viscosity_tolerance: f32,
    pub viscosity_max_iterations: u32,
    pub slip_drag_coefficient: f32,
    pub friction_iterations: u32,
    pub friction_tolerance_m_s: f32,
    /// The jam (ADR 0103), GPU only, a game choice: loaded grains inside their yield lose velocity at this rate times
    /// W / (W + `jam_stress_pa`), W the weight above, times the room left to yield and times 1 - speed / `jam_speed_m_s`.
    /// 0 for none.
    #[serde(default)]
    pub jam_rate_hz: f32,
    #[serde(default = "jam_stress")]
    pub jam_stress_pa: f32,
    #[serde(default = "jam_speed")]
    pub jam_speed_m_s: f32,
    /// A body's weight in the grains' weight above (ADR 0119, from ADR 0105 on `bearing`), GPU only: the column passes
    /// through a body's cells and adds its mass, so the grains under a footing take its load as confining stress, and
    /// marks the grain cells it carries a body's weight through. Off: the column starts again under any solid.
    #[serde(default)]
    pub body_load: bool,
    /// The grains' friction stress on bodies (ADR 0119, from ADR 0105), GPU only: the rows' impulses on a body's faces,
    /// which they hold at the body's velocity, become the body's push as the projection's pressure does. Off: pressure
    /// alone.
    #[serde(default)]
    pub body_friction: bool,
    /// The bearing lock (ADR 0119, docs/plans/bearing-rethink.md on `bearing`), GPU only, with `body_load`: the grain
    /// cells under a footing whose mean load is within Terzaghi's strip capacity at its base (width, embedment, the
    /// grains' friction, cohesion and weight) are held still, the faces round them out of the projection, so a body
    /// stops on them in the coupled solve as on terrain. Above the capacity nothing locks and the body sinks until
    /// embedment holds it. With no body nothing changes.
    #[serde(default)]
    pub bearing_lock: bool,
    pub pcg_tolerance: f32,
    pub pcg_max_iterations: u32,
    pub multigrid_sweeps: u32,
    pub multigrid_weight: f32,
    pub multigrid_coarse_cells: u32,
    pub multigrid_coarse_sweeps: u32,
    pub multigrid_correction: f32,
    /// The overhead band (ADR 0078): matter thrown above the grid's top flies on, and is removed only past this many
    /// heights of the world above the top edge.
    #[serde(default = "band_screens")]
    pub band_screens: f32,
}

fn jam_stress() -> f32 {
    1.0e4
}

fn jam_speed() -> f32 {
    0.15
}

fn band_screens() -> f32 {
    2.0
}

/// The two candidates of brief 5.4, while the granular spike decides between them (ADR 0009).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GranularModel {
    /// A: frictional yield on the incompressible solver.
    Frictional,
    /// B: elastoplastic MPM with a Drucker-Prager yield surface.
    Elastoplastic,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub pixel_size_m: f32,
    /// The play pixel the viewer's quality divides (ADR 0015's 1.5 cm times the world scale, pixel-game-4#218): the
    /// sandbox keeps its size in metres at a whole division of it. Not in settings.toml; the viewer sets it.
    #[serde(default = "play_pixel_default")]
    pub play_pixel_m: f32,
    pub tick_hz: u32,
    pub gravity_m_s2: f32,
    pub matter: MatterSettings,
    pub bodies: BodySettings,
    pub hand: HandSettings,
    pub settle: SettleSettings,
    pub gpu: GpuSettings,
    pub heat: HeatSettings,
    #[serde(default)]
    pub air: AirSettings,
    #[serde(default)]
    pub flatworld: FlatworldSettings,
    #[serde(default)]
    pub pore: PoreSettings,
    #[serde(default)]
    pub hold: HoldSettings,
    #[serde(default)]
    pub settle_mode: SettleModeSettings,
}

/// Ground losing its hold (pixel-game-4#224, BRIEF 5.8): after an edit takes ground away, the held ground it cut off
/// from a root falls. Game choices on cost and look, not measurements.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct HoldSettings {
    /// A falling piece smaller than this, pixels, goes as its debris rather than as a body.
    pub body_min_px: u32,
    /// The most pixels one search for a root visits; ground it has not decided by then stays where it is.
    pub search_max_px: u32,
}

impl Default for HoldSettings {
    fn default() -> HoldSettings {
        HoldSettings { body_min_px: 6, search_max_px: 65536 }
    }
}

/// Heat to the surroundings (ADR 0045): still air at a fixed temperature takes heat from any matter face open to it.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeatSettings {
    pub air_c: f32,
    pub air_w_m2_k: f32,
    /// The heat tool (ADR 0048): the coldest and hottest it takes matter to, and its heat flux into the matter surface
    /// open to the air at the brush centre, W/m2, at each of its four settings (#136); `tool_default` names the one
    /// cases and a fresh viewer use.
    pub tool_min_c: f32,
    pub tool_max_c: f32,
    pub tool_low_w_m2: f32,
    pub tool_medium_w_m2: f32,
    pub tool_high_w_m2: f32,
    pub tool_max_w_m2: f32,
    pub tool_default: String,
    /// Vapour held in a liquid rises through it at this speed (ADR 0057), carrying its latent heat up a cell at a time.
    pub bubble_rise_m_s: f32,
    /// Fire and smoke as pixels (ADR 0074): fire pixels a kilogram of fuel burned, 0 leaving fuel vapour to the air's
    /// combustion (ADR 0052) instead; fuel burned a square metre of surface a flame touches, kg/s; the flame's heat
    /// flux into the matter beside it, W/m2.
    #[serde(default)]
    pub fire_px_kg: f32,
    #[serde(default)]
    pub burn_kg_m2_s: f32,
    #[serde(default)]
    pub flame_w_m2: f32,
    /// Babrauskas: a burning pool's rate is `burn_kg_m2_s` (1 - exp(-k beta D)), D its width in the plane, k beta in 1/m
    /// (0 = no cap). The rate a flame can boil off a small pool is lower than at large diameter (#154).
    #[serde(default)]
    pub burn_kbeta_per_m: f32,
    /// A pilot flame's gas, C (#154): a case's igniter holds the air in its brush at least this hot while it is on.
    #[serde(default)]
    pub pilot_c: f32,
}

/// The air over the matter (ADR 0052): a coarse grid carrying heat, smoke, steam, fuel vapour and oxygen.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct AirSettings {
    /// Matter cells a side of an air cell; 0 for no air, the open faces seeing the ambient as before ADR 0052.
    pub cell: u32,
    pub density_kg_m3: f32,
    pub specific_heat_j_kg_k: f32,
    /// cp(T)=cp0(1+beta dT), 1/K relative to ambient; zero keeps constant heat capacity.
    pub heat_capacity_slope_per_k: f32,
    /// Oxygen's share of the air by mass.
    pub oxygen: f32,
    /// Vorticity confinement's strength, a share of the cell (Fedkiw, Stam and Jensen 2001): restores the curls the
    /// coarse grid's advection smears out.
    pub confinement: f32,
    /// Turbulent (eddy) diffusivity, m2/s, for the air's heat, species and momentum alike (turbulent Prandtl and
    /// Schmidt numbers of one): the mixing a 3D plume gets from eddies smaller than a cell, which a 2D grid neither
    /// resolves nor makes. 0 leaves only the advection's own smearing.
    pub mixing_m2_s: f32,
    /// Entrainment through the box's faces, a share a second: the world is a slice one pixel deep, so a plume in it
    /// cannot take in air from in front and behind, as a real one does. Heat, smoke and steam above the ambient decay
    /// at this rate, as if mixed into the air outside the slice. 0 keeps them all in the slice.
    pub entrain_per_s: f32,
    /// Plume entrainment through the front and back faces (Morton, Taylor and Turner 1956): a column as deep as the run
    /// of hot cells across its row (a round plume is as deep as it is wide), at most `depth_m`, takes in ambient air at
    /// alpha w through each of two faces, w = sqrt(g d). Heat, smoke, steam and the oxygen used all decay at 2 alpha w / d
    /// a second, so ambient oxygen comes in and the rest goes out. alpha is about 0.1. When set it replaces
    /// `entrain_per_s` and the oxygen's depth scaling (#154). 0 = off.
    pub entrain_alpha: f32,
    /// How deep the world is, front to back, m (#154, Robin 4 Nov 2026: the world is a 3D box as deep as it is tall, the
    /// 2D sim decides flow, pressure and containment, and gas amounts are per column of that depth). Each air cell
    /// stands for a column that deep: the oxygen it holds is that many times a slice's, and gas let into it from the
    /// slice's matter is diluted into it. 0 is the world's height.
    pub depth_m: f32,
    /// Whether gas let into the air from the slice's matter (steam, fuel vapour, and what burning makes) is diluted into
    /// the column too. The oxygen is always the column's.
    pub dilute_gas: bool,
    /// Jacobi sweeps of the pressure a tick, a fixed count.
    pub sweeps: u32,
    /// Fuel vapour burns above this, C, with oxygen: `burn_s` of it a second, mixing-limited.
    pub ignite_c: f32,
    pub burn_s: f32,
    /// Heat of combustion J/kg; per kg of fuel burned, the oxygen used, the soot and the water made, kg.
    pub combustion_j_kg: f32,
    pub oxygen_kg_kg: f32,
    pub soot_kg_kg: f32,
    pub water_kg_kg: f32,
    /// Soot's density kg/m3, and its Planck-mean absorption coefficient a unit of volume fraction a kelvin, 1/m K:
    /// the gas radiates from its soot, onto the matter and away (ADR 0054).
    pub soot_density_kg_m3: f32,
    pub soot_kappa_m_k: f32,
    /// The hottest the air may be, C: a guard, above any flame's.
    pub max_c: f32,
}

impl Default for AirSettings {
    fn default() -> AirSettings {
        AirSettings {
            cell: 2,
            density_kg_m3: 1.204,
            specific_heat_j_kg_k: 1005.0,
            heat_capacity_slope_per_k: 0.0,
            oxygen: 0.232,
            confinement: 0.3,
            mixing_m2_s: 0.0,
            entrain_per_s: 0.0,
            entrain_alpha: 0.0,
            depth_m: 0.0,
            dilute_gas: false,
            sweeps: 24,
            ignite_c: 260.0,
            burn_s: 8.0,
            combustion_j_kg: 43.0e6,
            oxygen_kg_kg: 3.43,
            soot_kg_kg: 0.042,
            water_kg_kg: 1.29,
            soot_density_kg_m3: 1800.0,
            soot_kappa_m_k: 1862.0,
            max_c: 2000.0,
        }
    }
}

/// Settle and wake (ADR 0019): still particles become world pixels, and wake when motion comes near.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SettleSettings {
    pub enabled: bool,
    pub still_px_s: f32,
    pub wake_px_s: f32,
    pub settle_s: f32,
    pub tile_px: i32,
    pub margin_px: i32,
}

/// The rigid solver (ADR 0017).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BodySettings {
    pub contact_slop_px: f32,
    pub max_speed_m_s: f32,
    pub solver_iterations: u32,
    pub contact_hz: f32,
    pub contact_damping_ratio: f32,
    pub max_ccd_substeps: u32,
}

/// The pointer's hand on a body (ADR 0017): a damped spring to the pointer that also carries the body's weight, no
/// stronger than a person. A body heavier than the hand can lift stays on the ground and is dragged.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HandSettings {
    pub grip_hz: f32,
    pub grip_damping_ratio: f32,
    pub max_force_n: f32,
}

/// The GPU solver's fixed iteration counts (ADR 0011): it runs a set number of iterations rather than testing a
/// tolerance, so no tick waits on a readback.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GpuSettings {
    pub pcg_iterations: u32,
    pub correction_iterations: u32,
    pub coarsest_cells: u32,
    pub coarse_sweep_pairs: u32,
    pub viscosity_sweeps: u32,
    pub pressure_anchor: f32,
    pub pour_source: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TableFile {
    material: Vec<Material>,
}

#[derive(Clone, Debug)]
pub struct Table {
    materials: Vec<Material>,
}

#[derive(Debug)]
pub struct LoadError(pub String);

impl core::fmt::Display for LoadError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(&self.0)
    }
}

impl Material {
    /// The mass of one pixel of this material: a particle's mass, and a settled pixel's (ADR 0019). One expression,
    /// so settling and waking move mass without changing it.
    pub fn pixel_mass_kg(&self, pixel_size_m: f32) -> f32 {
        self.density_kg_m3 * pixel_size_m * pixel_size_m * pixel_size_m
    }

    /// The enthalpy a pixel of it spawns with, J/kg from 20 C, on its phase curve.
    pub fn spawn_enthalpy_j_kg(&self) -> f32 {
        self.enthalpy_at(self.temperature_c)
    }

    /// The viscosity at enthalpy `h_j_kg` from 20 C, Pa s: `viscosity_pa_s` unless the row has a cold point.
    pub fn viscosity_at(&self, h_j_kg: f32) -> f32 {
        let Some((cold, h_hot, h_cold, slope)) = self.viscosity_curve() else {
            return self.viscosity_pa_s;
        };
        let h = h_j_kg.max(h_cold);
        (self.viscosity_pa_s * (slope * (h_hot - h)).exp()).clamp(THINNEST_PA_S, cold)
    }

    /// The factor the shear rate `gd` (1/s, the second invariant of the strain rate) multiplies the viscosity by
    /// (ADR 0077): a Cross-type step from 1 at rest to `viscosity_sheared_pa_s / viscosity_pa_s` far past the critical
    /// rate, s^m / (1 + s^m) of the way at s = gd over it. Exactly 1 for a row without the keys. No `powf`: the CPU
    /// stays bit-identical across targets.
    pub fn rate_factor(&self, gd: f32) -> f32 {
        if self.shear_exponent == 0 {
            return 1.0;
        }
        let s = (gd / self.shear_rate_critical_per_s).clamp(0.0, 1e3);
        let mut sm = 1.0f32;
        for _ in 0..self.shear_exponent.min(8) {
            sm *= s;
        }
        1.0 + (self.viscosity_sheared_pa_s / self.viscosity_pa_s - 1.0) * sm / (1.0 + sm)
    }

    /// The effusivity, sqrt(k rho c), W s^0.5 / m2 K (ADR 0082): how hard a body pulls heat through a fresh contact.
    pub fn effusivity(&self) -> f32 {
        (self.conductivity_w_m_k * self.density_kg_m3 * self.specific_heat_j_kg_k).max(0.0).sqrt()
    }

    /// The conductivity a pixel of it presents across a face at pixel size `s` m: its own, or for a film-boiling liquid
    /// (ADR 0077) the film's over the half cell, `film_w_m2_k s / 2`, where that is more. The film is always there: such
    /// a liquid spawns at its boiling point and nothing in the box is colder.
    pub fn face_conductivity_w_m_k(&self, s: f32) -> f32 {
        self.conductivity_w_m_k.max(self.film_w_m2_k * s * 0.5)
    }

    /// The cold end of the viscosity curve as the GPU reads it: (viscosity there Pa s, enthalpy at the hot point,
    /// enthalpy at the cold point, d ln viscosity per J/kg of cooling).
    pub fn viscosity_curve(&self) -> Option<(f32, f32, f32, f32)> {
        if self.viscosity_cold_pa_s <= 0.0 {
            return None;
        }
        let h_hot = self.spawn_enthalpy_j_kg();
        let h_cold = self.enthalpy_at(self.temperature_cold_c);
        let slope = (self.viscosity_cold_pa_s / self.viscosity_pa_s).ln() / (h_hot - h_cold);
        Some((self.viscosity_cold_pa_s, h_hot, h_cold, slope))
    }
}

impl Table {
    pub fn parse(src: &str) -> Result<Table, LoadError> {
        let file: TableFile = toml::from_str(src).map_err(|e| LoadError(format!("materials: {e}")))?;
        let raw: toml::Table = toml::from_str(src).map_err(|e| LoadError(format!("materials: {e}")))?;
        contract::check(&file.material, &raw)?;
        let mut materials = file.material;
        phase::derive(&mut materials);
        Ok(Table { materials })
    }
    pub fn builtin() -> Result<Table, LoadError> {
        Table::parse(MATERIALS_TOML)
    }
    pub fn get(&self, id: MaterialId) -> Option<&Material> {
        (id.0 as usize).checked_sub(1).and_then(|i| self.materials.get(i))
    }
    pub fn id(&self, name: &str) -> Option<MaterialId> {
        self.materials.iter().position(|m| m.name == name).map(|i| MaterialId(i as u16 + 1))
    }
    pub fn family(&self, id: MaterialId) -> Option<Family> {
        self.get(id).map(|m| m.family)
    }
    pub fn len(&self) -> usize {
        self.materials.len()
    }
    pub fn is_empty(&self) -> bool {
        self.materials.is_empty()
    }
}

fn play_pixel_default() -> f32 {
    0.015
}

impl Settings {
    pub fn parse(src: &str) -> Result<Settings, LoadError> {
        let s: Settings = toml::from_str(src).map_err(|e| LoadError(format!("settings: {e}")))?;
        air_thermo::validate(s.air.heat_capacity_slope_per_k)?;
        Ok(s)
    }
    pub fn builtin() -> Result<Settings, LoadError> {
        Settings::parse(SETTINGS_TOML)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_data_loads() {
        let t = Table::builtin().unwrap();
        assert_eq!(t.id("water"), Some(MaterialId(2)));
        assert_eq!(t.family(MaterialId(3)), Some(Family::Granular));
        assert!(t.get(MaterialId::EMPTY).is_none());
        Settings::builtin().unwrap();
    }

    #[test]
    fn errors_name_the_field() {
        let e = Table::parse("[[material]]\nname = \"x\"\nfamily = \"liquid\"\ndensity_kg_m3 = \"heavy\"\n").unwrap_err();
        assert!(e.0.contains("density_kg_m3"), "{e}");
        let e = Table::parse("[[material]]\nname='x'\nfamily='liquid'\ndensty_kg_m3=1.0\ncolour_rgb=[0,0,0]\nsource=''\n").unwrap_err();
        assert!(e.0.contains("densty_kg_m3"), "{e}");
    }

    /// ADR 0043: a row names what its family needs and nothing it has no reader for, in range, with a source.
    #[test]
    fn rows_keep_the_contract() {
        const HEAT: &str = "specific_heat_j_kg_k=800.0\nconductivity_w_m_k=0.3\nemissivity=0.9\ntemperature_c=20.0\n";
        let water = "name='w'\nfamily='liquid'\ndensity_kg_m3=1000.0\nviscosity_pa_s=0.001\ncolour_rgb=[0,0,0]\ndeep_rgb=[0,0,0]\ncolour_spread=0.0\n{HEAT}source='s'\n";
        let water = water.replace("{HEAT}", HEAT);
        Table::parse(&format!("[[material]]\n{water}")).unwrap();
        let refused = |row: &str, says: &str| {
            let e = Table::parse(&format!("[[material]]\n{row}")).unwrap_err();
            assert!(e.0.contains(says), "{row}: {e}");
        };
        refused(&water.replace("viscosity_pa_s=0.001\n", ""), "needs viscosity_pa_s");
        refused(&format!("{water}friction_angle_deg=30.0\n"), "friction_angle_deg has no reader in the liquid family");
        refused(&water.replace("0.001", "0.0"), "viscosity_pa_s = 0 is out of range");
        let curve = |cold: &str| water.replace("source=", &format!("{cold}source="));
        let t = Table::parse(&format!("[[material]]\n{}", curve("viscosity_cold_pa_s=1.0\ntemperature_cold_c=0.0\n"))).unwrap();
        let m = t.get(MaterialId(1)).unwrap();
        // Log-linear between 0.001 Pa s at 20 C and 1 at 0 C, held beyond: 10 C is the geometric mean.
        let close = |a: f32, b: f32| (a / b - 1.0).abs() < 1e-4;
        assert!(close(m.viscosity_at(0.0), 0.001) && close(m.viscosity_at(-800.0 * 10.0), 0.001f32.sqrt()));
        assert!(close(m.viscosity_at(-800.0 * 50.0), 1.0) && close(m.viscosity_at(800.0 * 50.0), 0.001));
        refused(&curve("viscosity_cold_pa_s=1.0\n"), "needs temperature_cold_c with viscosity_cold_pa_s");
        refused(&curve("viscosity_cold_pa_s=0.0001\ntemperature_cold_c=0.0\n"), "viscosity_cold_pa_s = 0.0001 is out of range");
        refused(&curve("viscosity_cold_pa_s=1.0\ntemperature_cold_c=30.0\n"), "temperature_cold_c = 30 is out of range");
        refused(&water.replace("source='s'", "source=' '"), "source is empty");
        refused(&water.replace("colour_spread=0.0", "colour_spread=1.5"), "colour_spread");
        let sand = "name='s'\nfamily='granular'\ndensity_kg_m3=1600.0\nfriction_angle_deg=33.0\ncohesion_pa=0.0\nyoungs_modulus_pa=2e6\npoisson_ratio=0.3\npermeability_m2=8.4e-12\ncolour_rgb=[0,0,0]\ncolour_spread=0.1\n{HEAT}source='s'\n";
        let sand = sand.replace("{HEAT}", HEAT);
        Table::parse(&format!("[[material]]\n{sand}")).unwrap();
        refused(&format!("{sand}grain_diameter_m=13e-6\n"), "must be positive together");
        refused(&format!("{sand}grain_diameter_m=-1.0\nparticle_density_kg_m3=1500.0\n"), "must be positive together");
        refused(&format!("{sand}grain_diameter_m=nan\nparticle_density_kg_m3=1500.0\n"), "must be positive together");
        Table::parse(&format!("[[material]]\n{sand}grain_diameter_m=13e-6\nparticle_density_kg_m3=1500.0\n")).unwrap();
        refused(&sand.replace("poisson_ratio=0.3", "poisson_ratio=0.5"), "poisson_ratio");
        refused(&sand.replace("permeability_m2=8.4e-12\n", ""), "needs permeability_m2");
        refused(&sand.replace("8.4e-12", "0.0"), "permeability_m2 = 0 is out of range");
        refused(&sand.replace("friction_angle_deg=33.0", "friction_angle_deg=90.0"), "friction_angle_deg");
        refused(&sand.replace("emissivity=0.9", "emissivity=1.2"), "emissivity");
        refused(&sand.replace("temperature_c=20.0\n", ""), "needs temperature_c");
        refused(&sand.replace("specific_heat_j_kg_k=800.0", "specific_heat_j_kg_k=0.0"), "specific_heat_j_kg_k");
        // ADR 0077: the shear-rate keys together and in range; the factor 1 at rest, halfway at the critical rate.
        let rated = curve("viscosity_sheared_pa_s=1.0\nshear_rate_critical_per_s=5.0\nshear_exponent=2\n");
        let t = Table::parse(&format!("[[material]]\n{rated}")).unwrap();
        let m = t.get(MaterialId(1)).unwrap();
        assert!(m.rate_factor(0.0) == 1.0 && close(m.rate_factor(5.0), 0.5 * (1.0 + 1000.0)) && close(m.rate_factor(1e9), 1.0 + 999.0 * 1e6 / (1.0 + 1e6)));
        refused(&curve("viscosity_sheared_pa_s=1.0\n"), "go together");
        refused(&rated.replace("shear_exponent=2", "shear_exponent=9"), "shear_exponent = 9 is out of range");
        refused(&curve("film_w_m2_k=150.0\n"), "film_w_m2_k needs a boiling point");
        // ADR 0086: carried pieces name a grain, with a share.
        refused(&curve("carries='w'\ncarries_share=0.3\n"), "not a grain in the table");
        refused(&curve("carries_share=0.3\n"), "carries_share needs carries");
        let e = Table::parse(&format!("[[material]]\n{sand}[[material]]\n{sand}")).unwrap_err();
        assert!(e.0.contains("name is taken"), "{e}");
    }
}
