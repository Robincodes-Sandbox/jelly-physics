//! Characters in the viewer (pixel-game-4#271, docs/plans/characters.md): figures put down, driven by an intent (the
//! page's keys or the CPU player, #273) and stepped each tick before the bodies. Each is drawn and hit as a puppet
//! body (crates/bodies/src/puppet.rs): its pose's raster replaces the mask every tick, so rounds and blasts reach it
//! through the bodies' paths, and what they hand it comes back as the next tick's knock. Glue only.

use crate::GpuView;
use crate::figure_world::{Record, bed_of, bed_reaction, matter_force, round_reaction};
use crate::strike::World;
use jp_base::dmath;
use jp_bodies::{Bodies, KG_PER_UNIT, Mask, Pose};
use jp_character::controller::{Intent, Push};
use jp_character::figure::Figure;
use jp_character::held::{Held, settle};
use jp_character::raster::{code, raster_at_least};
use jp_character::{Character, Pose2};
use jp_play::control::{FIGURE_HOST, HostView};
use jp_play::{Cell, Kind, Matter, Props};
use wasm_bindgen::prelude::*;

/// Empty rows and columns round the figure in its mask's frame, px: the raster's smooth join reaches past the bones.
const MARGIN_PX: i32 = 2;

/// The thinnest a limb is drawn, as a share of the pixel: under about half, a cone covers no pixel centre.
const LIMB_MIN_PX: f32 = 0.5;

/// Figures at once: the page and the CPU player put down a few.
pub const CHARACTERS_MAX: usize = 16;

/// How far above a box that no longer fits the figure is looked for a place, as a share of its height.
const UNSTICK_SHARE: f32 = 1.0;

/// How far from the figure another body is looked at for standing on, as a share of the figure's height, beyond the
/// body's own size.
const NEAR_SHARE: f32 = 2.0;

/// How far along the aim from the hand a shot's start is looked for clear of the figure's own silhouette, as a share
/// of its height, and the step of the look, px.
const MUZZLE_SHARE: f32 = 0.5;
const MUZZLE_STEP_PX: f32 = 0.5;

/// The oldest copy of the loose matter a figure is put down on, ticks: a copy asked for each frame lands up to three
/// frames late (live/bodies.rs's ring) at two ticks a frame. Older, and the page has not been sensing: sand that has
/// moved in or out since would bury the figure or leave it standing on nothing.
const SENSED_FRESH_TICKS: f64 = 8.0;

pub(crate) struct Slot {
    pub(crate) body: u32,
    pub(crate) figure: Figure,
    intent: Intent,
    /// The side it was put down facing, +1 or -1: a controller's throttle and elevation are along it (jp-play
    /// `HostView::facing`), as the page's drive is.
    facing: f32,
    pub(crate) record: Record,
}

impl Slot {
    pub(crate) fn new(body: u32, figure: Figure, facing: f32) -> Slot {
        let facing = if facing < 0.0 { -1.0 } else { 1.0 };
        Slot { body, figure, intent: Intent::default(), facing, record: Record::default() }
    }
}

/// A figure's aim turns about its shoulder, this share of its height over the feet (jp-character figure.rs `pose`).
const SHOULDER_SHARE: f32 = 0.8;

/// The elevations a controller lays a figure's aim over, along the side it was put down facing, deg: all the way round
/// but straight down, since the figure turns to face what it aims at.
const FIGURE_ELEV_DEG: [f32; 2] = [-80.0, 260.0];

#[derive(Default)]
pub(crate) struct Cast {
    pub(crate) slots: Vec<Slot>,
}

impl Cast {
    /// Figure `body` as a controller sees it (host id `FIGURE_HOST + body`), `s` the pixel's size, m: its middle, the
    /// shoulder its aim turns about as the trunnion and the first point clear of its silhouette along the aim as the
    /// muzzle, its guns at full charge. None for no such figure.
    pub(crate) fn view(&self, bodies: &Bodies, body: u32, s: f32) -> Option<HostView> {
        let slot = self.slots.iter().find(|x| x.body == body)?;
        let r = slot.figure.readout();
        let height_m = slot.figure.character().skeleton.height_m;
        let bore_rad = if r.facing < 0.0 { core::f32::consts::PI - r.aim_rad } else { r.aim_rad };
        let shoulder = [r.feet_m[0], r.feet_m[1] + SHOULDER_SHARE * height_m];
        let at = clear_of(bodies, body, r.hand_m, bore_rad, height_m, s);
        Some(HostView {
            id: FIGURE_HOST + body,
            kind: "figure".into(),
            centre: [r.feet_m[0] / s, (r.feet_m[1] + 0.5 * height_m) / s],
            facing: slot.facing,
            hull_rad: 0.0,
            muzzle: [at[0] / s, at[1] / s],
            bore_rad,
            trunnion: [shoulder[0] / s, shoulder[1] / s],
            barrel_px: (at[0] - shoulder[0]).hypot(at[1] - shoulder[1]) / s,
            elev_min: FIGURE_ELEV_DEG[0].to_radians(),
            elev_max: FIGURE_ELEV_DEG[1].to_radians(),
            mass_kg: f64::from(slot.figure.mass_kg()),
            speed_m_s: r.v_m_s[0].hypot(r.v_m_s[1]),
            full_charge: true,
            health: Some(r.health),
        })
    }
}

/// The first point from `from` (m) along `a` (rad from +x) clear of body `id`'s silhouette, up to `MUZZLE_SHARE` of
/// the figure's `height_m` out, in `MUZZLE_STEP_PX` steps.
fn clear_of(bodies: &Bodies, id: u32, from: [f32; 2], a: f32, height_m: f32, s: f32) -> [f32; 2] {
    let (sin, cos) = dmath::sin_cos(a);
    let step = MUZZLE_STEP_PX * s;
    let most = (MUZZLE_SHARE * height_m / step).ceil() as i32;
    let mut at = from;
    if let Some((b, p)) = bodies.iter().find(|(b, _)| b.id == id) {
        for _ in 0..most {
            if !covers(&p, &b.mask, s, at[0], at[1]) {
                break;
            }
            at = [at[0] + cos * step, at[1] + sin * step];
        }
    }
    at
}

/// The game's matter with the other bodies near the figure as ground under it (a tank's roof), read only. Other
/// figures are not ground: two put down in one place would each lift the other out of it, up to the sky.
pub(crate) struct Footing<'a> {
    pub(crate) world: World<'a>,
    pub(crate) near: Vec<(Pose, Mask)>,
}

/// Whether body mask `m` at pose `p` covers world point (wx, wy), m, on `s` m pixels.
pub(crate) fn covers(p: &Pose, m: &Mask, s: f32, wx: f32, wy: f32) -> bool {
    let (dx, dy) = (wx - p.x_m, wy - p.y_m);
    let (lx, ly) = (dx * p.cos + dy * p.sin, -dx * p.sin + dy * p.cos);
    m.at((lx / s).floor() as i32, (ly / s).floor() as i32) != 0
}

impl Footing<'_> {
    fn body(&self, x: i32, y: i32) -> bool {
        let s = self.world.pixel_m();
        let (wx, wy) = ((x as f32 + 0.5) * s, (y as f32 + 0.5) * s);
        self.near.iter().any(|(p, m)| covers(p, m, s, wx, wy))
    }
}

impl Matter for Footing<'_> {
    fn table(&self) -> &jp_materials::Table {
        self.world.table()
    }
    fn size(&self) -> (i32, i32) {
        self.world.size()
    }
    fn pixel_m(&self) -> f32 {
        self.world.pixel_m()
    }
    fn gravity_m_s2(&self) -> f32 {
        self.world.gravity_m_s2()
    }
    fn at(&self, x: i32, y: i32) -> Cell {
        let c = self.world.at(x, y);
        if !c.kind.solid() && self.body(x, y) { Cell { kind: Kind::Ground, material: 1 } } else { c }
    }
    fn props(&self, material: u16) -> Option<Props> {
        self.world.props(material)
    }
    fn cell_of(&self, x: i32, y: i32) -> (i32, i32) {
        self.world.cell_of(x, y)
    }
    fn room(&self) -> bool {
        false
    }
    fn kick(&mut self, _: i32, _: i32, _: [f32; 2]) -> bool {
        false
    }
    fn vacate(&mut self, _: i32, _: i32) {}
    fn break_cell(&mut self, _: (i32, i32), _: &[(i32, i32)]) {}
    fn place(&mut self, _: f32, _: f32, _: [f32; 2], _: u16) -> bool {
        false
    }
}

/// A puppet's mask, a colour per cell, and its frame's origin, m.
pub(crate) type Drawn = (Mask, Vec<Option<[u8; 3]>>, [f32; 2]);

/// The figure's pose as a body mask in a fixed frame round its feet, wide enough for it lying either way, with the
/// frame's origin, m, and a colour per cell. Its mass is the figure's to the microgram. Cells over ground or grains in
/// `m` are left out: the box stands on them, and a sole or a knee drawn into the sand would push it aside each tick
/// until the figure stood in a hole of its own digging. The frame sits on whole pixels both ways, so the cells left
/// out are the matter's own cells, whichever way the stamp rounds.
pub(crate) fn puppet_mask(f: &Figure, wood: u16, s: f32, m: &impl Matter) -> Option<Drawn> {
    let ch: &Character = f.character();
    let feet = f.controller().feet_m();
    let reach_px = (ch.skeleton.height_m / s).ceil() as i32 + MARGIN_PX;
    let (w, h) = (2 * reach_px, reach_px + MARGIN_PX);
    let origin = [((feet[0] / s).round() - reach_px as f32) * s, ((feet[1] / s).round() - MARGIN_PX as f32) * s];
    let local: Vec<Pose2> = f.poses().iter().map(|p| Pose2 { x: p.x - origin[0], y: p.y - origin[1], a: p.a }).collect();
    let r = raster_at_least(ch, &local, f.facing(), s, LIMB_MIN_PX * s).ok()?;
    let pal = &ch.figure.palette;
    let n = (w * h) as usize;
    let (mut material, mut colours) = (vec![0u16; n], vec![None; n]);
    for j in 0..r.h {
        for i in 0..r.w {
            let (x, y) = (r.x0 + i, r.y0 + j);
            let c = r.at(i, j);
            if c == code::EMPTY || !(0..w).contains(&x) || !(0..h).contains(&y) {
                continue;
            }
            let (wx, wy) = (origin[0] / s + x as f32 + 0.5, origin[1] / s + y as f32 + 0.5);
            if m.at(wx.floor() as i32, wy.floor() as i32).kind.solid() {
                continue;
            }
            let k = (y * w + x) as usize;
            material[k] = wood;
            colours[k] = Some(match c {
                code::FAR => pal.far,
                code::RIM => pal.rim,
                code::EYE => pal.eye,
                _ => pal.body,
            });
        }
    }
    let cells = material.iter().filter(|m| **m != 0).count() as u64;
    if cells == 0 {
        return None;
    }
    let total = (f64::from(f.mass_kg()) / KG_PER_UNIT).round() as u64;
    let mut k = 0u64;
    let units = material
        .iter()
        .map(|m| {
            if *m == 0 {
                return 0;
            }
            k += 1;
            total / cells + u64::from(k <= total % cells)
        })
        .collect();
    Some((Mask { w, h, material, seed: vec![0; n], units: Some(units) }, colours, origin))
}

impl GpuView {
    /// Each figure's tick, before the bodies': the knock its puppet was given, a step on the matter, the new pose
    /// as its mask. A figure whose body is gone (reset, a tool) is dropped.
    pub(crate) fn step_characters(&mut self) {
        if self.cast.slots.is_empty() {
            return;
        }
        let s = self.sim.settings.pixel_size_m;
        let Some(wood) = self.cast.slots.first().and_then(|slot| self.sim.table.id(&slot.figure.character().figure.material)) else { return };
        let mut slots = std::mem::take(&mut self.cast.slots);
        self.hit_by_bodies(&mut slots);
        let mut reactions = Vec::new();
        slots.retain_mut(|slot| {
            let Some(knock) = self.sim.bodies.take_puppet(slot.body) else { return false };
            let pushes = self.bodies.puppet_ns.remove(&slot.body).unwrap_or_default();
            let (g, dt, frame) = (self.sim.settings.gravity_m_s2, self.tick_s, self.live.frames() + 1);
            let height = slot.figure.character().skeleton.height_m;
            let feet = slot.figure.controller().feet_m();
            let near: Vec<(Pose, Mask)> = self
                .sim
                .bodies
                .iter()
                .filter(|(b, p)| {
                    let size = (b.mask.w.max(b.mask.h) as f32) * s * 1.5;
                    !self.sim.bodies.is_puppet(b.id) && (p.x_m - feet[0]).hypot(p.y_m - feet[1]) < size + NEAR_SHARE * height
                })
                .map(|(b, p)| (p, b.mask.clone()))
                .collect();
            let world = World { sim: &mut self.sim, live: &mut self.live, sensed: &mut self.sensed };
            let foot = Footing { world, near };
            slot.figure.unstick(&foot, (UNSTICK_SHARE * height / s).ceil() as i32);
            // Each push split by the pose it was measured on, its borne share back under that pose's sole.
            let (mut pushed, mut split, mut bed_ns) = ([0.0f32; 2], Held::default(), [0.0f32; 2]);
            let now = bed_of(&slot.figure, None, &foot, s, 0);
            for (at, ns) in pushes {
                let bed = slot.record.beds.at(at).unwrap_or(now);
                let h = matter_force(&slot.figure, bed, ns, g, dt);
                if let Some((r, j)) = bed_reaction(bed, &foot, s, h.borne_ns) {
                    reactions.push(r);
                    (bed_ns[0], bed_ns[1]) = (bed_ns[0] + j[0], bed_ns[1] + j[1]);
                }
                for i in 0..2 {
                    (pushed[i], split.force_n[i]) = (pushed[i] + ns[i], split.force_n[i] + h.force_n[i]);
                    (split.borne_ns[i], split.spare_ns[i]) = (split.borne_ns[i] + h.borne_ns[i], split.spare_ns[i] + h.spare_ns[i]);
                }
            }
            let tau_s = slot.figure.character().figure.push_tau_s;
            let held = settle(&mut slot.record.pending_ns, split, tau_s, dt);
            let force_n = held.force_n;
            slot.record.held(knock, pushed, held, dt);
            let v0 = slot.figure.controller().velocity();
            slot.figure.step(&foot, slot.intent, Push { force_n, impulse_n_s: knock });
            slot.record.knocked(knock, v0, slot.figure.controller().velocity(), slot.figure.controller().contact_ns());
            reactions.extend(GpuView::react_feet(slot, &foot, s, bed_ns));
            reactions.extend(round_reaction(&slot.figure, &foot, s, held.spare_ns));
            let drawn = puppet_mask(&slot.figure, wood.0, s, &foot);
            slot.record.beds.keep(bed_of(&slot.figure, drawn.as_ref(), &foot, s, frame));
            drop(foot);
            if let Some((mask, colours, origin)) = drawn {
                let v = slot.figure.controller().velocity();
                self.sim.bodies.pose_puppet(&self.sim.table, &self.sim.settings, slot.body, mask, colours, origin, v);
            }
            true
        });
        self.cast.slots = slots;
        jp_scene::bodies::react(&mut self.live, s, &reactions);
    }

    fn slot(&mut self, id: u32) -> Option<&mut Slot> {
        self.cast.slots.iter_mut().find(|s| s.body == id)
    }
}

#[wasm_bindgen]
impl GpuView {
    /// A figure at the vehicles' scale (ADR 0107) with its feet in world pixel column x, on the first ground at or
    /// below row y (or out of the top of what it is buried in), facing +x for a positive `facing`. Returns its id
    /// (its body's), or -1 when there is no room, nothing to stand on, or too many; and -1 until the page has sensed
    /// the loose matter lately (`sense`), as it does each frame while a figure is waiting to be put down.
    pub fn character_spawn(&mut self, x: f32, y: f32, facing: f32) -> i32 {
        let fresh = self.sensed.copy_tick > 0.0 && self.ticks as f64 - self.sensed.copy_tick <= SENSED_FRESH_TICKS;
        if !fresh || self.cast.slots.len() >= CHARACTERS_MAX || !(x.is_finite() && y.is_finite()) {
            return -1;
        }
        let s = self.sim.settings.pixel_size_m;
        let Some((mut figure, wood, room_ns)) = self.new_figure() else { return -1 };
        let height = figure.character().skeleton.height_m;
        let drawn = {
            let world = World { sim: &mut self.sim, live: &mut self.live, sensed: &mut self.sensed };
            let foot = Footing { world, near: Vec::new() };
            let (w, h) = foot.size();
            let (xi, mut yi) = (x.floor() as i32, (y.floor() as i32).clamp(0, h.max(1) - 1));
            if xi < 0 || xi >= w {
                return -1;
            }
            let solid = |y: i32| foot.at(xi, y).kind.solid();
            while yi + 1 < h && solid(yi) {
                yi += 1;
            }
            while yi > 0 && !solid(yi - 1) {
                yi -= 1;
            }
            // At a step's edge the box does not fit on the column's ground: it is put on the higher side.
            let most = (UNSTICK_SHARE * height / s).ceil() as i32;
            let placed = yi > 0
                && (figure.place(&foot, [(xi as f32 + 0.5) * s, yi as f32 * s], facing)
                    || (figure.unstick(&foot, most) && figure.place(&foot, figure.controller().feet_m(), facing)));
            if placed { puppet_mask(&figure, wood, s, &foot) } else { None }
        };
        let Some((mask, colours, origin)) = drawn else { return -1 };
        let Some(body) = self.sim.bodies.add_puppet(&self.sim.table, &self.sim.settings, mask, colours, origin, room_ns) else { return -1 };
        self.cast.slots.push(Slot::new(body, figure, facing));
        body as i32
    }

    /// What figure `id` is asked to do, held until changed: `move_x` -1 to 1, run, crouch, jump (held; a press is the
    /// tick it comes down), the aim at world pixel (aim_x, aim_y) or NaN for none, the trigger. False for no figure.
    #[allow(clippy::too_many_arguments)]
    pub fn character_intent(&mut self, id: u32, move_x: f32, run: bool, crouch: bool, jump: bool, aim_x: f32, aim_y: f32, fire: bool) -> bool {
        let s = self.sim.settings.pixel_size_m;
        let Some(slot) = self.slot(id) else { return false };
        let aim = (aim_x.is_finite() && aim_y.is_finite()).then_some([aim_x * s, aim_y * s]);
        let move_x = if move_x.is_finite() { move_x.clamp(-1.0, 1.0) } else { 0.0 };
        slot.intent = Intent { move_x, run, crouch, jump, aim, fire };
        true
    }

    /// Figure `id` now: feet x, y (world px), velocity x, y (m/s), state (0 stand, 1 walk, 2 air, 3 fall, 4 down,
    /// 5 get-up), facing, grounded (0/1), the near hand x, y (px), aim (rad from forward), fire (0/1), the fall's
    /// lean (rad, + toward +x), falls so far, mass (kg), height (m), height (px). Empty for no figure.
    pub fn character_state(&self, id: u32) -> Vec<f32> {
        let s = self.sim.settings.pixel_size_m;
        let Some(slot) = self.cast.slots.iter().find(|s| s.body == id) else { return Vec::new() };
        let r = slot.figure.readout();
        let b = |v: bool| if v { 1.0 } else { 0.0 };
        vec![
            r.feet_m[0] / s,
            r.feet_m[1] / s,
            r.v_m_s[0],
            r.v_m_s[1],
            f32::from(r.state.code()),
            r.facing,
            b(r.grounded),
            r.hand_m[0] / s,
            r.hand_m[1] / s,
            r.aim_rad,
            b(r.fire),
            r.theta,
            r.falls as f32,
            slot.figure.mass_kg(),
            slot.figure.character().skeleton.height_m,
            slot.figure.character().skeleton.height_m / s,
        ]
    }

    /// A shot of gun `gun` (`GpuView::guns`' order) from figure `id`'s near hand along its aim, starting at the first
    /// point clear of its own silhouette. Returns that start x, y (world px), the aim (rad from +x, anticlockwise) and
    /// the shot's momentum, N s; empty for no figure or one that is not on its feet. The figure takes the recoil.
    pub fn character_fire(&mut self, id: u32, gun: u32) -> Vec<f32> {
        let s = self.sim.settings.pixel_size_m;
        let Some(slot) = self.cast.slots.iter().find(|x| x.body == id) else { return Vec::new() };
        let r = slot.figure.readout();
        if !r.state.upright() {
            return Vec::new();
        }
        let a = if r.facing < 0.0 { core::f32::consts::PI - r.aim_rad } else { r.aim_rad };
        let at = clear_of(&self.sim.bodies, id, r.hand_m, a, slot.figure.character().skeleton.height_m, s);
        let (x, y) = (at[0] / s, at[1] / s);
        if !(x.is_finite() && y.is_finite() && a.is_finite()) {
            return Vec::new();
        }
        // Its rounds are the figure's host's (no body of theirs, so they meet everything as before): the game follows
        // a seated figure's shot to where it lands, as a mount's.
        let before = self.play.flight.rounds.len();
        let j = self.fire(gun, x, y, a);
        for round in self.play.flight.rounds.iter_mut().skip(before) {
            round.host = Some(FIGURE_HOST + id);
        }
        self.game.fired(FIGURE_HOST + id, &self.play.flight);
        // The recoil: the shot's momentum back along the aim, into the figure's hand as any knock (#300).
        let (sin, cos) = dmath::sin_cos(a);
        let recoil = [-j * cos, -j * sin];
        if j.is_finite() && j > 0.0 {
            self.sim.bodies.impulse_at(id, r.hand_m, recoil);
            if let Some(slot) = self.slot(id) {
                slot.record.recoil_ns = recoil;
            }
        }
        vec![x, y, a, j]
    }

    /// The figures' ids, in the order they were put down.
    pub fn characters(&self) -> Vec<u32> {
        self.cast.slots.iter().map(|s| s.body).collect()
    }

    /// Takes figure `id` and its body out; false for no figure.
    pub fn character_remove(&mut self, id: u32) -> bool {
        let Some(i) = self.cast.slots.iter().position(|s| s.body == id) else { return false };
        self.cast.slots.remove(i);
        let gone = self.sim.bodies.take(id).is_some();
        self.sim.bodies.take_puppet(id);
        gone
    }
}
