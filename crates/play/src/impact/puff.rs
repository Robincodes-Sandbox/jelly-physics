//! Puffs into the air grid (#166 round four, step 3): the crater's fines and the propellant's smoke, handed to the page
//! as events for the engine's air (air.wgsl, ADR 0052) to carry. The air has no dust of its own, so both go in as SOOT.
//!
//! REUSE, labelled: the air's SOOT quantity was made for flame soot and is drawn as smoke by its mass extinction
//! (airview.wgsl `SOOT_EXT`). Fines go in at the soot mass that hides as much light as the fines would, so a puff is as
//! thick as its dust, but it draws in the smoke's grey, not the material's colour, and radiates like soot when hot (it
//! is cold, so it does not). Nothing in the air settles: fines under about 10 microns settle at under a centimetre a
//! second (Stokes), so over the seconds a cloud is on screen that is close; resolved chips and chunks retain their quadratic drag in the overlay. A dust quantity of the air's own, coloured and settling, would replace this.

/// Event kind of a puff: x, y in world pixels, the cloud's radius in pixels, soot kg and heat J into the plane's slab.
pub const PUFF: f32 = 6.0;
/// Of a crater's cavity, the share ground to fines that hang in the air, under about 10 microns. TASTE VALUE (no
/// measurement for a bullet into concrete found; demolition dust studies put the fine share at a few percent at most).
pub(super) const FINES_SHARE: f32 = 0.01;
/// GAME CHOICE: 0.05% of dry loose material lifted as pre-existing fines, not fresh fracture.
pub(super) const LOOSE_FINES_SHARE: f32 = 0.0005;
/// The fines' radius, m: about the mass median of PM10. TASTE VALUE.
const FINES_R_M: f32 = 2.5e-6;
/// Flame soot's mass extinction coefficient, m²/kg, as the air draws it (airview.wgsl, Mulholland and Croarkin 2000).
const SOOT_EXT_M2_KG: f32 = 8600.0;
/// How far a muzzle's smoke spreads before the air takes them, m, for a rifle's charge of [`CLOUD_PROPELLANT_KG`].
/// TASTE VALUE: a rifle's puff reads as a fist-sized cloud growing to a head's width. Other charges go as the cube
/// root of the gas they make (its volume goes with the propellant's mass), so a row Froude-scaled to the world (its
/// charge times k³, ADR 0107) makes a cloud k times as wide, the same in pixels (docs/plans/ejecta.md).
const CLOUD_R_M: f32 = 0.15;
/// A rifle cartridge's propellant, kg: data/guns.toml's rifle row, 3 g.
pub(super) const CLOUD_PROPELLANT_KG: f32 = 0.003;
/// Impact dust starts at one air cell, two matter pixels across (crates/gpu/src/air.rs) at every world scale;
/// expansion belongs to the air. GAME CHOICE.
const IMPACT_R_PX: f32 = 2.0;
/// Impact energy warming its dust cloud, dimensionless. GAME CHOICE, part of the dissipated energy.
const IMPACT_HEAT_SHARE: f32 = 0.001;
/// Of the propellant's mass, the share leaving as visible smoke (unburnt powder, primer residue, condensing
/// products). TASTE VALUE: "smokeless" powder gives a faint puff a shot, about an optical depth of 0.1 at a 15 cm cloud.
const SMOKE_SHARE: f32 = 0.002;
/// Of the propellant's chemical energy (about 4 MJ/kg for a single or double base powder), the share left as heat in
/// the smoke's cloud: of the energy, about a third goes into the bullet and much of the rest leaves as the gas's own
/// speed and heat, mixing out far past a 15 cm cloud (Carlucci and Jacobson, Ballistics, 2008, ch. 3, the energy
/// balance). TASTE VALUE: a rifle's cloud warms by about 70 K on average, so it rises without glowing (the air draws
/// soot glowing from 500 C).
const PROPELLANT_J_KG: f32 = 4.0e6;
const GAS_HEAT_SHARE: f32 = 0.1;
/// How far out of the surface along its normal a crater's cloud is centred, px.
const FINES_OUT_PX: f32 = 2.0;
/// How far ahead of the muzzle the smoke starts, px.
const SMOKE_AHEAD_PX: f32 = 4.0;

/// Of a cloud of radius `r_m` about the plane, the share inside the slab of thickness `s_m`: a sphere's middle slice,
/// 3 s / 4 r while thin, all of it once the cloud is thinner than the slab.
fn slab_share(s_m: f32, r_m: f32) -> f32 {
    (0.75 * s_m / r_m.max(1e-6)).min(1.0)
}

/// A puff of fines from a crater of `cavity_kg` cut at `at` (world px) into ground of bulk `density` with outward normal
/// `n`, its fines share `fines` (from [`super::spray::debris`]): the slab's part of them, as the soot mass that hides
/// as much light.
pub(super) fn fines(events: &mut Vec<f32>, at: (f32, f32), n: (f32, f32), cavity_kg: f32, density: f32, fines: f32, scale_energy: (f32, f32)) {
    let (s_m, energy_j) = scale_energy;
    let r_m = IMPACT_R_PX * s_m;
    let kg = cavity_kg * fines * slab_share(s_m, r_m);
    // Mass extinction of spheres much larger than the wavelength: 3 Q / (4 rho r) with Q = 2 (van de Hulst 1957).
    let ext = 1.5 / (density.max(1.0) * FINES_R_M);
    let soot = kg * ext / SOOT_EXT_M2_KG;
    if soot.is_finite() && soot > 0.0 {
        events.extend_from_slice(&[
            PUFF,
            at.0 + n.0 * FINES_OUT_PX,
            at.1 + n.1 * FINES_OUT_PX,
            IMPACT_R_PX,
            soot,
            energy_j * IMPACT_HEAT_SHARE * slab_share(s_m, r_m),
        ]);
    }
}

/// The smoke of `propellant_kg` fired from `at` (world px) along `aim`: its slab share as soot and as heat.
pub fn smoke(at: [f32; 2], aim: f32, propellant_kg: f32, s_m: f32) -> [f32; 6] {
    let r_m = cloud_r_m(propellant_kg);
    let share = slab_share(s_m, r_m);
    let (x, y) = (at[0] + aim.cos() * SMOKE_AHEAD_PX, at[1] + aim.sin() * SMOKE_AHEAD_PX);
    let heat = propellant_kg * PROPELLANT_J_KG * GAS_HEAT_SHARE * share;
    [PUFF, x, y, r_m / s_m, propellant_kg * SMOKE_SHARE * share, heat]
}

/// How wide the smoke of `propellant_kg` spreads, m: [`CLOUD_R_M`] for a rifle's charge, as the cube root of the gas.
pub(super) fn cloud_r_m(propellant_kg: f32) -> f32 {
    CLOUD_R_M * (propellant_kg.max(0.0) / CLOUD_PROPELLANT_KG).cbrt()
}
