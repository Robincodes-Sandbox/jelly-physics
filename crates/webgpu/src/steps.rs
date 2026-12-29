//! Fewer solver steps for the page's light version (pixel-game-4#523), 0.71 of the time a tick on an M5
//! (docs/measurements/2026-12-29-steady.md). A poured gravel slope stands about 2 degrees flatter; nothing else moved.
//! The passes are recorded when a view is built, so a change takes effect on the next view.

use jp_materials::Settings;
use std::cell::Cell;
use wasm_bindgen::prelude::*;

const FRICTION: u32 = 28;
const PRESSURE: u32 = 5;
const VISCOSITY: u32 = 8;

thread_local! {
    static LIGHT: Cell<bool> = const { Cell::new(false) };
}

/// Sandboxes built from here on take the light version's steps, or with `on` false the settings file's.
#[wasm_bindgen]
pub fn use_light_steps(on: bool) {
    LIGHT.set(on);
}

pub(crate) fn apply(s: &mut Settings) {
    if LIGHT.get() {
        s.matter.friction_iterations = s.matter.friction_iterations.min(FRICTION);
        s.gpu.pcg_iterations = s.gpu.pcg_iterations.min(PRESSURE);
        s.gpu.viscosity_sweeps = s.gpu.viscosity_sweeps.min(VISCOSITY);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_steps_only_when_asked() {
        let steps = |s: &Settings| (s.matter.friction_iterations, s.gpu.pcg_iterations, s.gpu.viscosity_sweeps);
        let built = Settings::builtin().expect("settings");
        let mut s = Settings::builtin().expect("settings");
        apply(&mut s);
        assert_eq!(steps(&s), steps(&built));
        use_light_steps(true);
        apply(&mut s);
        assert_eq!(steps(&s), (FRICTION, PRESSURE, VISCOSITY));
        use_light_steps(false);
    }
}
