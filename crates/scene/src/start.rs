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
    let table = Table::builtin().map_err(|e| e.0)?;
    let mut settings = Settings::builtin().map_err(|e| e.0)?;
    settings.pixel_size_m = pixel_size_m;
    settings.play_pixel_m = play_pixel_m;
    let sc = scenes::build(scene, &table, &settings);
    Ok((Sim::new(table, settings, 0x5eed), sc))
}

/// A sim from a save file (ADR 0031), built from the scene and pixel size its header names.
pub fn load_state(bytes: &[u8]) -> Result<(Sim, scenes::Scene, SceneId), String> {
    let head = jp_sim::SaveHeader::read(bytes)?;
    let id = SceneId::from_index(head.scene).ok_or(format!("no scene {}", head.scene))?;
    let (mut sim, sc) = new_sim(id, head.pixel_size_m)?;
    sim.restore(bytes)?;
    Ok((sim, sc, id))
}

/// Commands stamped for the tick about to run.
pub fn commands_at(sc: &scenes::Scene, tick: u64) -> Vec<jp_sim::Command> {
    sc.commands.iter().filter(|c| c.tick == tick).map(|c| c.command.clone()).collect()
}
