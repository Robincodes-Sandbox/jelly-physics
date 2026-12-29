//! The web viewer shell: C-ABI exports over the same scenes, tick and renderer the harness uses (ADR 0001). JS reads
//! the frame straight out of linear memory. No logic lives here.

use jp_materials::{Family, MaterialId};
use jp_render::{Image, overlay, render};
use jp_scene::scenes::{Scene, SceneId};
use jp_scene::start::{commands_at, load_state_with, new_sandbox_with, new_sim_with};
use jp_sim::{Command, Launch, PixelRect, Sim};
use std::cell::RefCell;

mod materials;

/// The threaded build's pool: `await initThreadPool(n)` from JS before the first step (ADR 0024).
#[cfg(feature = "threads")]
pub use wasm_bindgen_rayon::init_thread_pool;

struct Viewer {
    sim: Sim,
    scene: Scene,
    scene_id: SceneId,
    /// The last save, and the last metrics row, for JS to read out of linear memory.
    saved: Vec<u8>,
    metrics: Vec<f64>,
    frame: Image,
    /// The pointer's commands, applied with the next tick's.
    queued: Vec<Command>,
    /// What `jp_render` tints over the matter: 0 nothing, 1 temperature, 2 pressure (ADR 0074).
    overlay: u32,
    /// The sun (ADR 0076, `jp_render::light`), on unless `jp_light` turns it off.
    light: bool,
}

thread_local! {
    static VIEWERS: RefCell<Vec<Viewer>> = const { RefCell::new(Vec::new()) };
    /// Bytes JS writes in for `jp_load` and the material editor (`materials.rs`), and the last error as text.
    static INBOX: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static ERROR: RefCell<String> = const { RefCell::new(String::new()) };
}

fn add(sim: Sim, scene: Scene, scene_id: SceneId) -> u32 {
    let frame = Image::new(scene.view.w, scene.view.h);
    VIEWERS.with(|v| {
        let mut v = v.borrow_mut();
        v.push(Viewer { sim, scene, scene_id, saved: Vec::new(), metrics: Vec::new(), frame, queued: Vec::new(), overlay: 0, light: true });
        v.len() as u32 - 1
    })
}

fn with<T>(h: u32, f: impl FnOnce(&mut Viewer) -> T, default: T) -> T {
    VIEWERS.with(|v| v.borrow_mut().get_mut(h as usize).map(f).unwrap_or(default))
}

/// Creates a viewer for a scene at a pixel size; returns its handle, or u32::MAX on failure.
#[unsafe(no_mangle)]
pub extern "C" fn jp_create(scene: u32, pixel_size_m: f32) -> u32 {
    let Some(id) = SceneId::from_index(scene) else { return u32::MAX };
    let Ok((sim, scene)) = materials::table().and_then(|t| new_sim_with(id, pixel_size_m, jp_scene::scenes::PLAY_PIXEL_M, t)) else { return u32::MAX };
    add(sim, scene, id)
}

/// `jp_create` at a world scale (pixel-game-4#218): `play_pixel_m` is 1.5 cm times the scale, which the quality divides.
#[unsafe(no_mangle)]
pub extern "C" fn jp_create_scaled(scene: u32, pixel_size_m: f32, play_pixel_m: f32) -> u32 {
    let Some(id) = SceneId::from_index(scene) else { return u32::MAX };
    let Ok((sim, scene)) = materials::table().and_then(|t| new_sim_with(id, pixel_size_m, play_pixel_m, t)) else { return u32::MAX };
    add(sim, scene, id)
}

/// An empty sandbox sized to `inner_w` by `inner_h` play pixels inside the walls, at a world scale.
#[unsafe(no_mangle)]
pub extern "C" fn jp_create_sandbox(inner_w: i32, inner_h: i32, pixel_size_m: f32, play_pixel_m: f32) -> u32 {
    let Ok((sim, scene)) = materials::table().and_then(|t| new_sandbox_with(inner_w, inner_h, pixel_size_m, play_pixel_m, t)) else {
        return u32::MAX;
    };
    add(sim, scene, SceneId::Sandbox)
}

/// A viewer from start `i` of `jp_scene::twin::STARTS`, its first tick already run, settling only when `settle`
/// is 1; the side-by-side page starts the GPU pane from the same. Returns its handle, or u32::MAX on failure.
#[unsafe(no_mangle)]
pub extern "C" fn jp_start(i: u32, settle: u32) -> u32 {
    let Ok((sim, scene)) = jp_scene::twin::start(i, settle == 1) else { return u32::MAX };
    let id = scene.id;
    add(sim, scene, id)
}

/// Drops viewer `h` when it is the newest, as the margin's scratch sim (public/viewer/margin.js) is; any other is
/// kept, so no handle ever moves.
#[unsafe(no_mangle)]
pub extern "C" fn jp_forget(h: u32) {
    VIEWERS.with(|v| {
        let mut v = v.borrow_mut();
        if v.len() == h as usize + 1 {
            v.pop();
        }
    });
}

/// Simulated ticks run, for keeping two paths in step.
#[unsafe(no_mangle)]
pub extern "C" fn jp_tick(h: u32) -> f64 {
    with(h, |v| v.sim.tick as f64, 0.0)
}

/// Saves the viewer's whole state (ADR 0031); returns its length in bytes, read from `jp_saved`.
#[unsafe(no_mangle)]
pub extern "C" fn jp_save(h: u32) -> u32 {
    with(
        h,
        |v| {
            v.saved = v.sim.save(v.scene_id.index(), v.scene_id.name());
            v.saved.len() as u32
        },
        0,
    )
}

#[unsafe(no_mangle)]
pub extern "C" fn jp_saved(h: u32) -> *const u8 {
    with(h, |v| v.saved.as_ptr(), std::ptr::null())
}

/// Room for `len` bytes for JS to write into: a save before `jp_load`, or material rows before `jp_materials_*`.
#[unsafe(no_mangle)]
pub extern "C" fn jp_inbox(len: u32) -> *mut u8 {
    INBOX.with(|b| {
        let mut b = b.borrow_mut();
        *b = vec![0; len as usize];
        b.as_mut_ptr()
    })
}

/// A viewer from the save in the inbox; its handle, or u32::MAX with the reason in `jp_error`.
#[unsafe(no_mangle)]
pub extern "C" fn jp_load() -> u32 {
    let bytes = INBOX.with(|b| std::mem::take(&mut *b.borrow_mut()));
    match materials::table().and_then(|t| load_state_with(&bytes, t)) {
        Ok((sim, scene, id)) => add(sim, scene, id),
        Err(e) => {
            ERROR.with(|x| *x.borrow_mut() = e);
            u32::MAX
        }
    }
}

/// Puts the save in the inbox back into viewer `h`, whose box and materials must be the ones it was saved with, and
/// drops what was queued; 1, or 0 with the reason in `jp_error`, after which the world is not to be run on. Unlike
/// `jp_load`, which rebuilds a scene at its own size, this takes a sandbox of any size (pixel-game-4#526).
#[unsafe(no_mangle)]
pub extern "C" fn jp_restore(h: u32) -> u32 {
    let bytes = INBOX.with(|b| std::mem::take(&mut *b.borrow_mut()));
    let put = |v: &mut Viewer| {
        v.queued.clear();
        v.sim.hung = Default::default();
        v.sim.restore(&bytes).map(|_| ())
    };
    match with(h, put, Err("no such viewer".to_string())) {
        Ok(()) => 1,
        Err(e) => {
            ERROR.with(|x| *x.borrow_mut() = e);
            0
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn jp_error() -> *const u8 {
    ERROR.with(|x| x.borrow().as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn jp_error_len() -> u32 {
    ERROR.with(|x| x.borrow().len() as u32)
}

/// The scene index a viewer runs, for the scene list after a load.
#[unsafe(no_mangle)]
pub extern "C" fn jp_scene(h: u32) -> u32 {
    with(h, |v| v.scene_id.index(), 0)
}

/// The metrics of the last tick, `jp_scene::metrics::COLUMNS` in order, as f64s; `jp_metric_count` of them.
#[unsafe(no_mangle)]
pub extern "C" fn jp_metrics(h: u32) -> *const f64 {
    with(
        h,
        |v| {
            v.metrics = jp_scene::metrics::row(&v.sim).to_vec();
            v.metrics.as_ptr()
        },
        std::ptr::null(),
    )
}

#[unsafe(no_mangle)]
pub extern "C" fn jp_metric_count() -> u32 {
    jp_scene::metrics::COLUMNS.len() as u32
}

/// Drops every viewer.
#[unsafe(no_mangle)]
pub extern "C" fn jp_reset() {
    VIEWERS.with(|v| v.borrow_mut().clear());
}

/// Advances one tick with the scene's commands for it and anything the pointer queued; returns simulated seconds.
/// Runs past the scene's duration, which only bounds the judged runs.
#[unsafe(no_mangle)]
pub extern "C" fn jp_step(h: u32) -> f64 {
    with(
        h,
        |v| {
            let mut cmds = commands_at(&v.scene, v.sim.tick);
            cmds.append(&mut v.queued);
            v.sim.advance(&cmds);
            v.sim.seconds()
        },
        0.0,
    )
}

/// One tick of a pour, `width` pixels wide with its top row at (x, y), y up, at `rows_per_s`. Held down, the
/// pointer sends one a tick.
#[unsafe(no_mangle)]
pub extern "C" fn jp_pour(h: u32, material: u32, x: i32, y: i32, width: i32, rows_per_s: f32) {
    let material = MaterialId(material as u16);
    with(h, |v| v.queued.push(Command::Pour { material, x, y, width, rows_per_s, duration_ticks: 1 }), ());
}

/// Fills x0..x1 by y0..y1 (y up) with a material.
#[unsafe(no_mangle)]
pub extern "C" fn jp_fill(h: u32, material: u32, x0: i32, y0: i32, x1: i32, y1: i32) {
    let material = MaterialId(material as u16);
    with(h, |v| v.queued.push(Command::Fill { material, rect: PixelRect { x0, y0, x1, y1 } }), ());
}

/// Removes everything in x0..x1 by y0..y1 (y up). With a hung shape in the world (ADR 0106) it is a cut, and what
/// lost its hold falls.
#[unsafe(no_mangle)]
pub extern "C" fn jp_erase(h: u32, x0: i32, y0: i32, x1: i32, y1: i32) {
    let rect = PixelRect { x0, y0, x1, y1 };
    with(h, |v| v.queued.push(if v.sim.hung.is_empty() { Command::Erase { rect } } else { Command::Cut { rect } }), ());
}

/// A drawn shape (ADR 0106) of `material` over the `w` by `h` pixels from (x0, y0), y up, where the inbox's `w * h`
/// bytes (`jp_inbox`) are non-zero: packed to `c_centre` and `c_edge` of the row's range, at `t_centre` and `t_edge`
/// C (NaN for the row's own), hung (1) or dropped (0). A dropped solid is one body, as the body tool's; a held one
/// fixed ground.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub extern "C" fn jp_shape(h: u32, material: u32, x0: i32, y0: i32, w: i32, bh: i32, c_centre: f32, c_edge: f32, t_centre: f32, t_edge: f32, hang: u32) {
    use jp_sim::shape::{Gradient, Mask, Spec};
    let bytes = INBOX.with(|b| std::mem::take(&mut *b.borrow_mut()));
    let mask = Mask::from_bytes(x0, y0, w, bh, &bytes);
    let material = MaterialId(material as u16);
    let t = |a: f32, b: f32| if a.is_nan() { b } else { a };
    let temp_c = (!(t_centre.is_nan() && t_edge.is_nan())).then(|| Gradient::new(t(t_centre, t_edge), t(t_edge, t_centre)));
    let spec = Spec { compact: Gradient::new(c_centre, c_edge), temp_c };
    with(
        h,
        |v| match (v.sim.table.family(material), hang != 0) {
            (Some(Family::Solid), false) => {
                v.sim.add_shape(material, x0, y0, w, bh, &mask.inside);
            }
            (Some(Family::Solid), true) => v.queued.push(Command::Shape { material, mask: Box::new(mask), spec, hang: false }),
            (Some(_), hang) => v.queued.push(Command::Shape { material, mask: Box::new(mask), spec, hang }),
            (None, _) => {}
        },
        (),
    );
}

/// Layout `i` of `jp_scene::layout::LAYOUTS` queued as fills, its ground fixed; 0 for no such layout. The CPU path
/// does not hold or detach (pixel-game-4#224, docs/backport.md).
#[unsafe(no_mangle)]
pub extern "C" fn jp_layout(h: u32, i: u32) -> u32 {
    let Some((name, _)) = jp_scene::layout::LAYOUTS.get(i as usize) else { return 0 };
    with(
        h,
        |v| {
            let Ok(laid) = jp_scene::layout::lay(name, &v.sim.table, v.sim.settings.pixel_size_m) else { return 0 };
            for &(material, rect) in laid.solid.iter().chain(&laid.loose) {
                v.queued.push(Command::Fill { material, rect });
            }
            1
        },
        0,
    )
}

/// A solid rectangle x0..x1 by y0..y1 (y up) as one free body at rest.
#[unsafe(no_mangle)]
pub extern "C" fn jp_body(h: u32, material: u32, x0: i32, y0: i32, x1: i32, y1: i32) {
    let material = MaterialId(material as u16);
    with(h, |v| v.queued.push(Command::Body { material, rect: PixelRect { x0, y0, x1, y1 }, launch: Launch::default() }), ());
}

/// The middle of pixel (x, y) in metres.
fn centre(v: &Viewer, x: i32, y: i32) -> (f32, f32) {
    let s = v.sim.settings.pixel_size_m;
    ((x as f32 + 0.5) * s, (y as f32 + 0.5) * s)
}

/// Takes hold of the body over pixel (x, y) from the next tick; 1 if there is one, else 0.
#[unsafe(no_mangle)]
pub extern "C" fn jp_grab(h: u32, x: i32, y: i32) -> u32 {
    with(
        h,
        |v| {
            let (x_m, y_m) = centre(v, x, y);
            let found = v.sim.bodies.body_at(x_m, y_m, v.sim.settings.pixel_size_m).is_some();
            if found {
                v.queued.push(Command::Grab { x_m, y_m });
            }
            u32::from(found)
        },
        0,
    )
}

/// Moves the hand to pixel (x, y).
#[unsafe(no_mangle)]
pub extern "C" fn jp_hand(h: u32, x: i32, y: i32) {
    with(
        h,
        |v| {
            let (x_m, y_m) = centre(v, x, y);
            v.queued.push(Command::Hand { x_m, y_m });
        },
        (),
    );
}

#[unsafe(no_mangle)]
pub extern "C" fn jp_release(h: u32) {
    with(h, |v| v.queued.push(Command::Release), ());
}

#[unsafe(no_mangle)]
pub extern "C" fn jp_bodies(h: u32) -> u32 {
    with(h, |v| v.sim.bodies.len() as u32, 0)
}

/// The world pixel at the view's bottom-left corner, x then y.
#[unsafe(no_mangle)]
pub extern "C" fn jp_view_x0(h: u32) -> i32 {
    with(h, |v| v.scene.view.x0, 0)
}

#[unsafe(no_mangle)]
pub extern "C" fn jp_view_y0(h: u32) -> i32 {
    with(h, |v| v.scene.view.y0, 0)
}

#[unsafe(no_mangle)]
pub extern "C" fn jp_pixel_size(h: u32) -> f32 {
    with(h, |v| v.sim.settings.pixel_size_m, 0.0)
}

/// Materials are 1 to jp_material_count.
#[unsafe(no_mangle)]
pub extern "C" fn jp_material_count(h: u32) -> u32 {
    with(h, |v| v.sim.table.len() as u32, 0)
}

/// 0 solid, 1 liquid, 2 granular; 255 for no such material.
#[unsafe(no_mangle)]
pub extern "C" fn jp_material_family(h: u32, id: u32) -> u32 {
    let f = |v: &mut Viewer| match v.sim.table.family(MaterialId(id as u16)) {
        Some(Family::Solid) => 0,
        Some(Family::Liquid) => 1,
        Some(Family::Granular) => 2,
        None => 255,
    };
    with(h, f, 255)
}

/// The material's base colour as 0xRRGGBB.
#[unsafe(no_mangle)]
pub extern "C" fn jp_material_colour(h: u32, id: u32) -> u32 {
    with(
        h,
        |v| {
            v.sim.table.get(MaterialId(id as u16)).map_or(0, |m| {
                let [r, g, b] = m.colour_rgb;
                (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b)
            })
        },
        0,
    )
}

thread_local! {
    static NAME: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// The material's name as UTF-8, valid until the next call; its length from jp_name_len.
#[unsafe(no_mangle)]
pub extern "C" fn jp_material_name(h: u32, id: u32) -> *const u8 {
    let name = with(h, |v| v.sim.table.get(MaterialId(id as u16)).map(|m| m.name.clone()).unwrap_or_default(), String::new());
    NAME.with(|n| {
        let mut n = n.borrow_mut();
        *n = name.into_bytes();
        n.as_ptr()
    })
}

/// The shape panel's facts about the material as JSON (`jp_sim::shape::panel`), like `jp_material_name`.
#[unsafe(no_mangle)]
pub extern "C" fn jp_shape_info(h: u32, id: u32) -> *const u8 {
    let info = with(h, |v| v.sim.table.get(MaterialId(id as u16)).map(jp_sim::shape::panel), None).unwrap_or_else(|| "null".to_string());
    NAME.with(|n| {
        let mut n = n.borrow_mut();
        *n = info.into_bytes();
        n.as_ptr()
    })
}

/// Metrics column `i`'s name, like `jp_material_name`.
#[unsafe(no_mangle)]
pub extern "C" fn jp_metric_name(i: u32) -> *const u8 {
    let name = jp_scene::metrics::COLUMNS.get(i as usize).copied().unwrap_or("");
    NAME.with(|n| {
        let mut n = n.borrow_mut();
        *n = name.as_bytes().to_vec();
        n.as_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn jp_name_len() -> u32 {
    NAME.with(|n| n.borrow().len() as u32)
}

/// Renders the latest snapshot; returns a pointer to RGBA rows, top row first.
#[unsafe(no_mangle)]
pub extern "C" fn jp_render(h: u32) -> *const u8 {
    with(
        h,
        |v| {
            v.frame = render(&v.sim.snapshot(), &v.sim.table, v.scene.view);
            if v.light {
                jp_render::light::shade(&mut v.frame);
            }
            let sim = &v.sim;
            match v.overlay {
                // The CPU carries no heat (docs/backport.md): its matter reads ambient.
                1 => overlay::tint(&mut v.frame, v.scene.view, |x, y| sim.pressure_at_px(x, y).map(|_| overlay::thermal_colour(0.0))),
                2 => overlay::tint(&mut v.frame, v.scene.view, |x, y| sim.pressure_at_px(x, y).map(overlay::pressure_colour)),
                _ => {}
            }
            v.frame.rgba.as_ptr()
        },
        std::ptr::null(),
    )
}

/// What `jp_render` shows over the matter (ADR 0074): 0 nothing, 1 its temperature, 2 its pressure; the GPU
/// viewer's `set_overlay`.
#[unsafe(no_mangle)]
pub extern "C" fn jp_overlay(h: u32, kind: u32) {
    with(h, |v| v.overlay = if kind <= 2 { kind } else { 0 }, ());
}

/// With `on` 0, `jp_render` draws without the sun; the GPU viewer's `set_lighting`.
#[unsafe(no_mangle)]
pub extern "C" fn jp_light(h: u32, on: u32) {
    with(h, |v| v.light = on != 0, ());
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A phone's box, not the scene's own size, goes back to what it was, and then runs on as it did.
    #[test]
    fn restore_puts_back_a_sandbox_of_its_own_size() {
        let h = jp_create_sandbox(172, 294, 0.015, 0.015);
        let run = |n: u32| {
            (0..n).for_each(|_| {
                jp_step(h);
            })
        };
        jp_step(h);
        jp_fill(h, 1, 40, 40, 80, 80);
        run(5);
        let bytes = with(h, |v| v.sim.save(v.scene_id.index(), v.scene_id.name()), Vec::new());
        let at = with(h, |v| v.sim.hash(), 0);
        run(20);
        let on = with(h, |v| v.sim.hash(), 0);
        assert_ne!(at, on);
        jp_fill(h, 1, 100, 100, 120, 120);
        INBOX.with(|b| *b.borrow_mut() = bytes);
        assert_eq!(jp_restore(h), 1);
        assert_eq!(with(h, |v| v.sim.hash(), 0), at);
        run(20);
        assert_eq!(with(h, |v| v.sim.hash(), 0), on);
        INBOX.with(|b| *b.borrow_mut() = vec![0; 40]);
        assert_eq!(jp_restore(h), 0);
    }
}
