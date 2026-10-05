//! The web viewer shell: C-ABI exports over the same scenes, tick and renderer the harness uses (ADR 0001). JS reads
//! the frame straight out of linear memory. No logic lives here.

use jp_harness::run::{commands_at, new_sim};
use jp_harness::scenes::{Scene, SceneId};
use jp_render::{render, Image};
use jp_sim::Sim;
use std::cell::RefCell;

struct Viewer {
    sim: Sim,
    scene: Scene,
    frame: Image,
}

thread_local! {
    static VIEWERS: RefCell<Vec<Viewer>> = const { RefCell::new(Vec::new()) };
}

fn with<T>(h: u32, f: impl FnOnce(&mut Viewer) -> T, default: T) -> T {
    VIEWERS.with(|v| v.borrow_mut().get_mut(h as usize).map(f).unwrap_or(default))
}

/// Creates a viewer for a scene at a pixel size; returns its handle, or u32::MAX on failure.
#[unsafe(no_mangle)]
pub extern "C" fn jp_create(scene: u32, pixel_size_m: f32) -> u32 {
    let Some(id) = SceneId::from_index(scene) else { return u32::MAX };
    let Ok((sim, scene)) = new_sim(id, pixel_size_m) else { return u32::MAX };
    let frame = Image::new(scene.view.w, scene.view.h);
    VIEWERS.with(|v| {
        let mut v = v.borrow_mut();
        v.push(Viewer { sim, scene, frame });
        v.len() as u32 - 1
    })
}

/// Drops every viewer.
#[unsafe(no_mangle)]
pub extern "C" fn jp_reset() {
    VIEWERS.with(|v| v.borrow_mut().clear());
}

/// Advances one tick; returns simulated seconds. Stops at the scene's duration.
#[unsafe(no_mangle)]
pub extern "C" fn jp_step(h: u32) -> f64 {
    with(h, |v| {
        if v.sim.seconds() < v.scene.duration_s {
            let cmds = commands_at(&v.scene, v.sim.tick);
            v.sim.advance(&cmds);
        }
        v.sim.seconds()
    }, 0.0)
}

/// Renders the latest snapshot; returns a pointer to RGBA rows, top row first.
#[unsafe(no_mangle)]
pub extern "C" fn jp_render(h: u32) -> *const u8 {
    with(h, |v| {
        v.frame = render(&v.sim.snapshot(), &v.sim.table, v.scene.view);
        v.frame.rgba.as_ptr()
    }, std::ptr::null())
}

#[unsafe(no_mangle)]
pub extern "C" fn jp_width(h: u32) -> u32 {
    with(h, |v| v.frame.w as u32, 0)
}

#[unsafe(no_mangle)]
pub extern "C" fn jp_height(h: u32) -> u32 {
    with(h, |v| v.frame.h as u32, 0)
}

#[unsafe(no_mangle)]
pub extern "C" fn jp_particles(h: u32) -> u32 {
    with(h, |v| v.sim.world.particles.len() as u32, 0)
}

#[unsafe(no_mangle)]
pub extern "C" fn jp_duration(h: u32) -> f64 {
    with(h, |v| v.scene.duration_s, 0.0)
}

/// The state hash, low and high halves, for comparison with the native build.
#[unsafe(no_mangle)]
pub extern "C" fn jp_hash_lo(h: u32) -> u32 {
    with(h, |v| v.sim.hash() as u32, 0)
}

#[unsafe(no_mangle)]
pub extern "C" fn jp_hash_hi(h: u32) -> u32 {
    with(h, |v| (v.sim.hash() >> 32) as u32, 0)
}

#[unsafe(no_mangle)]
pub extern "C" fn jp_physics_version() -> u32 {
    jp_sim::PHYSICS_VERSION
}
