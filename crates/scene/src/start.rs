//! A sim from a scene, from a save, and the scene's commands for one tick.

use crate::scenes::{self, SceneId};
use jp_materials::{Settings, Table};
use jp_sim::Sim;

pub fn new_sim(scene: SceneId, pixel_size_m: f32) -> Result<(Sim, scenes::Scene), String> {
    new_sim_scaled(scene, pixel_size_m, scenes::PLAY_PIXEL_M)
}

/// The same at a world scale (pixel-game-4#218): `play_pixel_m` is the play pixel the viewer's quality divides, 1.5 cm
/// times the scale.
pub fn new_sim_scaled(scene: SceneId, pixel_size_m: f32, play_pixel_m: f32) -> Result<(Sim, scenes::Scene), String> {
    new_sim_with(scene, pixel_size_m, play_pixel_m, Table::builtin().map_err(|e| e.0)?)
}

/// A sim from a scene at a world scale over `table`: the built-in one, or a person's edited one (pixel-game-4#229).
pub fn new_sim_with(scene: SceneId, pixel_size_m: f32, play_pixel_m: f32, table: Table) -> Result<(Sim, scenes::Scene), String> {
    let mut settings = Settings::builtin().map_err(|e| e.0)?;
    settings.pixel_size_m = pixel_size_m;
    settings.play_pixel_m = play_pixel_m;
    let sc = scenes::build(scene, &table, &settings);
    Ok((Sim::new(table, settings, 0x5eed), sc))
}

/// An empty sandbox sized to `inner_w` by `inner_h` play pixels inside the walls, at a world scale over `table`.
pub fn new_sandbox_with(inner_w: i32, inner_h: i32, pixel_size_m: f32, play_pixel_m: f32, table: Table) -> Result<(Sim, scenes::Scene), String> {
    let mut settings = Settings::builtin().map_err(|e| e.0)?;
    settings.pixel_size_m = pixel_size_m;
    settings.play_pixel_m = play_pixel_m;
    settings.sandbox_depth();
    let sc = scenes::sandbox_sized(&table, &settings, inner_w, inner_h);
    Ok((Sim::new(table, settings, 0x5eed), sc))
}

/// A sim from a save file (ADR 0031), built from the scene and pixel size its header names.
pub fn load_state(bytes: &[u8]) -> Result<(Sim, scenes::Scene, SceneId), String> {
    load_state_with(bytes, Table::builtin().map_err(|e| e.0)?)
}

/// A sim from a save file over `table`.
pub fn load_state_with(bytes: &[u8], table: Table) -> Result<(Sim, scenes::Scene, SceneId), String> {
    let head = jp_sim::SaveHeader::read(bytes)?;
    let id = SceneId::from_index(head.scene).ok_or(format!("no scene {}", head.scene))?;
    let (mut sim, sc) = new_sim_with(id, head.pixel_size_m, scenes::PLAY_PIXEL_M, table)?;
    sim.restore(bytes)?;
    Ok((sim, sc, id))
}

/// Commands stamped for the tick about to run.
pub fn commands_at(sc: &scenes::Scene, tick: u64) -> Vec<jp_sim::Command> {
    sc.commands.iter().filter(|c| c.tick == tick).map(|c| c.command.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use jp_materials::edit::Overrides;

    /// The water a dam-break scene fills with, kg, over `table`, after the first tick's commands.
    fn water_kg(table: Table) -> (f64, usize) {
        let water = table.id("water").unwrap().0;
        let (mut sim, sc) = new_sim_with(SceneId::DamBreak, 0.02, scenes::PLAY_PIXEL_M, table).unwrap();
        sim.advance(&commands_at(&sc, 0));
        let p = &sim.world.particles;
        let n = p.material.iter().filter(|m| **m == water).count();
        let kg = p.mass_kg.iter().zip(&p.material).filter(|(_, m)| **m == water).map(|(k, _)| f64::from(*k)).sum();
        (kg, n)
    }

    /// A world built over an edited table carries the edit: doubling water's density doubles each water pixel's mass
    /// and the same pixels weigh twice as much (#229).
    #[test]
    fn a_changed_density_changes_the_pixel_mass() {
        let (base_kg, base_n) = water_kg(Table::builtin().unwrap());
        let heavy = Overrides::parse("[[material]]\nname = \"water\"\ndensity_kg_m3 = 2000.0\n").unwrap().table().unwrap();
        let (heavy_kg, heavy_n) = water_kg(heavy);
        assert!(base_n > 0);
        assert_eq!(heavy_n, base_n);
        assert!((heavy_kg / base_kg - 2.0).abs() < 1e-6, "{base_kg} kg then {heavy_kg} kg");
    }
}
