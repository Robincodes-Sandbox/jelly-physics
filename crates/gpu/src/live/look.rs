//! The picture by the CPU renderer's rules, pixel for pixel over a rectangle of world pixels. The colours come in as
//! tables (`jp_harness::gpu_look` builds them with `jp_render`'s own functions), and `view.wgsl` does what
//! `jp_render::render` does with them, for each liquid by its own colours.

use super::picture::draw_bind;
use super::{Ctl, Live};
use crate::GpuMatter;
use crate::kernels::{Cfg, Dispatch, Op, groups};

/// What the view draws and in which colours: `w` by `h` world pixels from (x0, y0), y up.
#[derive(Clone, Debug, Default)]
pub struct Look {
    pub x0: i32,
    pub y0: i32,
    pub w: usize,
    pub h: usize,
    /// Smoothed particles a pixel above which a pixel is liquid.
    pub threshold: f32,
    /// Per material id: the liquid by depth below its surface, index 0 the surface row; the last entry serves
    /// anything deeper. Empty for a material that is not a liquid.
    pub ramps: Vec<Vec<[u8; 3]>>,
    /// Optical extinction (1/m) of a foreground sheet by liquid id, and simulation pixels per play pixel.
    pub extinction: Vec<f32>,
    /// Carried grain id by liquid id, zero for a single material.
    pub pieces: Vec<u32>,
    pub density: u32,
    /// Per material id: a particle outside the surface.
    pub spray: Vec<[u8; 3]>,
    /// Per material id: a grain by its colour seed, 256 entries; empty for a material that is not a grain.
    pub grains: Vec<Vec<[u8; 3]>>,
    /// Per material id: the steepest its surface stands in the 3D look between flats, rows a pixel across or in
    /// depth. A grain's angle of repose; a liquid's 0 to settle level, or above it where it is too viscous to level as
    /// the eye watches, so it is drawn as ground. 0 elsewhere.
    pub slopes: Vec<f32>,
    pub background: [u8; 3],
    /// Over the view in rows from the bottom: the fixed pixel drawn over everything, where there is one.
    pub terrain: Vec<Option<[u8; 3]>>,
    /// Placed structures within the terrain table.
    pub silhouettes: Vec<bool>,
    /// Flats stacked in the view (ADR 0050), 0 or 1 for none, each `flat_h` rows tall and `flat_stride` rows above
    /// the one in front: the picture draws them one behind the other.
    pub flats: u32,
    pub flat_h: usize,
    pub flat_stride: i32,
    /// The flats behind the front are worlds this many times the front's scale, drawn that much larger before their
    /// depth shrinks them, so a back flat is wider than the frame at no more cells; 1 for the same scale.
    pub flat_scale: f32,
    /// Rows above a flat's floor, front and behind, of the level held in line across them (the sea's surface): each
    /// flat back draws it nearer the eye's height than the one in front, as a tank seen from halfway up its side.
    pub flat_level: [f32; 2],
}

impl Look {
    /// The box with nothing in it, black: what the view draws until it is shown a look.
    pub(super) fn blank(x0: i32, y0: i32, w: usize, h: usize) -> Look {
        Look { x0, y0, w, h, threshold: 1.0, ..Look::default() }
    }
}

/// An opaque colour as the shaders unpack it.
pub(super) fn rgba(c: [u8; 3]) -> u32 {
    u32::from(c[0]) | u32::from(c[1]) << 8 | u32::from(c[2]) << 16 | 0xff00_0000
}

/// Material slots and the ramps' length as the packed colours hold them: every id has a slot, and every ramp is as
/// long as the longest.
fn slots(look: &Look) -> (usize, usize) {
    (look.ramps.len().max(look.spray.len()).max(look.grains.len()).max(1), look.ramps.iter().map(Vec::len).max().unwrap_or(0).max(1))
}

/// Where the terrain table starts in the packed colours.
pub(super) fn terrain_at(look: &Look) -> usize {
    let (nmat, nramp) = slots(look);
    1 + nmat * (1 + nramp + SEEDS)
}

/// The view's control block, before each shader that reads it.
const CTL: &str = include_str!("../shaders/ctl.wgsl");
/// The emission's place and packing beside the picture (pixel-game-4#195), after the control block.
pub(super) const EMIT: &str = include_str!("../shaders/emit.wgsl");

/// Rows a segment of a column in `view.wgsl`'s `column` (its SEG).
const SEG: u32 = 32;
/// Columns a workgroup of `relief.wgsl`: few threads in all, so small groups spread over the cores.
const RELIEF_GROUP: u32 = 64;
/// Depth steps a column of the 3D look marches across all the flats: enough that a step rises less than a row on the
/// sea. `relief.wgsl` holds a row, a normal, a shade and the bed's row for each step of each column.
const RELIEF_STEPS: u32 = 512;
/// Bands of depth `spray.wgsl` keeps each column's horizon for (its BINS, put before it): RELIEF_STEPS is a multiple.
const SPRAY_BINS: u32 = 64;
/// Words `surface.wgsl` keeps a flat column: its WORDS, ten and two for each of nine heap slices.
pub const SURF_WORDS: usize = 28;

/// Grain colours a material: one per seed.
const SEEDS: usize = 256;

impl Look {
    pub(super) fn static_word(&self, i: usize, c: [u8; 3]) -> u32 {
        let word = rgba(c);
        if self.silhouettes.get(i).copied().unwrap_or(false) { (word & 0xffffff) | 0xfc00_0000 } else { word }
    }
}

/// The high byte marks fixed ground (255), rigid bodies (254) or a gelatin slot and its optical depth.
pub(super) fn body_word(colour: [u8; 3], gelatin_slot: Option<u8>) -> u32 {
    let Some(slot) = gelatin_slot else { return rgba(colour) & 0xfeff_ffff };
    let [depth, gloss, light] = colour;
    let tag = 96 + u32::from(slot) * 32 + u32::from(depth >> 3);
    (rgba([light, gloss, 200]) & 0xffffff) | (tag << 24)
}

/// The tables as `view.wgsl` reads them: the background, a drop per material, a ramp per material padded with its
/// deepest colour (the background where it has none), a grain colour per seed (the background where it is not a
/// grain), then the terrain, zero where none, then a slope per material as f32 bits, then a stain per pore slot.
fn packed(look: &Look, w: usize, h: usize, stains: &[u32]) -> Vec<u32> {
    let (nmat, nramp) = slots(look);
    let bg = rgba(look.background);
    let mut out = vec![bg];
    out.extend((0..nmat).map(|m| look.spray.get(m).map_or(bg, |&c| rgba(c))));
    for m in 0..nmat {
        let ramp = look.ramps.get(m).map_or(&[][..], Vec::as_slice);
        out.extend((0..nramp).map(|d| ramp.get(d).or(ramp.last()).map_or(bg, |&c| rgba(c))));
    }
    for m in 0..nmat {
        let grain = look.grains.get(m).map_or(&[][..], Vec::as_slice);
        out.extend((0..SEEDS).map(|k| grain.get(k).map_or(bg, |&c| rgba(c))));
    }
    out.extend((0..w * h).map(|i| look.terrain.get(i).copied().flatten().map_or(0, |c| look.static_word(i, c))));
    out.extend((0..nmat).map(|m| look.slopes.get(m).copied().filter(|s| s.is_finite()).map_or(0.0, |s| s.clamp(0.0, 4.0)).to_bits()));
    out.extend_from_slice(stains);
    // Mark both participants. Low bits name the piece, bit 16 says
    // this grain can be carried (possibly by more than one liquid).
    out.extend((0..nmat).map(|i| {
        let carried = i != 0 && look.pieces.contains(&(i as u32));
        look.pieces.get(i).copied().unwrap_or(0) | (u32::from(carried) << 16)
    }));
    out.extend((0..nmat).map(|i| look.extinction.get(i).copied().unwrap_or(0.).to_bits()));
    out
}

/// How the draw smooths stepped edges as it fits the picture to the screen, as `ctl.aa` (`draw.wgsl`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u32)]
pub enum Smoothing {
    /// Each world pixel a crisp square: the picture the tests compare.
    #[default]
    Off = 0,
    /// ADR 0079's EPX corner rule: single-step corners cut along their diagonal.
    Corners = 1,
    /// Stairs followed along their runs and cut along the line they approximate (pixel-game-4#157, `slopes`).
    Slopes = 2,
    /// Slopes, and the liquids' edges where their particles' density crosses half the bulk's (pixel-game-4#157,
    /// `contours`).
    Contours = 3,
}

/// What the picture shows over the matter (ADR 0074), as `ctl.mode`: nothing, the temperature, the pressure, or settle
/// mode's state (ADR 0116, settle.wgsl).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u32)]
pub enum Overlay {
    #[default]
    None = 0,
    Temperature = 1,
    Pressure = 2,
    Settle = 3,
}

impl Overlay {
    /// 0 none, 1 temperature, 2 pressure, 3 settle; anything else is none.
    pub fn from_u32(kind: u32) -> Overlay {
        match kind {
            1 => Overlay::Temperature,
            2 => Overlay::Pressure,
            3 => Overlay::Settle,
            _ => Overlay::None,
        }
    }
}

// These two entries dispatch over particles. Everything else in the view walks pixels or tiles.
pub(super) const GLOW_PASSES: [usize; 4] = [14, 15, 16, 17];
pub(super) const BURIAL_PASS: usize = 20;
pub(super) const RUNNER_PASS: usize = 21;
pub(super) const PARTICLE_PASSES: [usize; 2] = [1, 7];

/// What `build` makes: the picture's kernels, the brush's (it shares their bindings), the draw's bindings and the
/// provenance draw's, the packed colours and the flats' surfaces.
pub(super) struct Built {
    pub view_ops: Vec<Op>,
    pub brush_ops: Vec<Op>,
    pub draw_bind: wgpu::BindGroup,
    pub prov_bind: wgpu::BindGroup,
    pub colours: wgpu::Buffer,
    pub surf: wgpu::Buffer,
    /// view.wgsl's flags, tags and image, for `read_view`.
    pub pixels: [wgpu::Buffer; 3],
    /// The exposure meter (`hdr.wgsl`), and the density buffer the emission is kept in (`emit.wgsl`).
    pub hdr_ops: Vec<Op>,
    pub dens: wgpu::Buffer,
}

/// The view's buffers and kernels for `view`, with the control block set to it.
pub(super) fn build(
    matter: &mut GpuMatter,
    ctl: &mut Ctl,
    ctl_buf: &wgpu::Buffer,
    expo: &wgpu::Buffer,
    draws: [&wgpu::RenderPipeline; 2],
    look: &Look,
) -> Built {
    let (w, h) = (look.w.max(1), look.h.max(1));
    let density = look.density.clamp(1, 3);
    let colours = packed(look, w, h, &matter.pore.stains);
    let (w, h) = (w as u32, h as u32);
    let (nmat, nramp) = slots(look);
    (ctl.vw, ctl.vh, ctl.vx0, ctl.vy0, ctl.nramp, ctl.nmat) = (w, h, look.x0, look.y0, nramp as u32, nmat as u32);
    ctl.thr = look.threshold;
    super::flats::layout(ctl, look);
    super::flats::gravity(matter, look);
    let (np, cap) = (w * h, matter.capacity);
    let g = &mut matter.gpu;
    g.queue.write_buffer(ctl_buf, 0, bytemuck::bytes_of(ctl));
    // The box sum's density, then `column`'s segment words (seven a segment and column) once the sum is done with; past
    // them a word a pixel, the draw's edge field (view.wgsl `edge_at`), then a word a pixel, the emission (emit.wgsl).
    let segs = h.div_ceil(SEG);
    let dens = g.storage("view density", 4 * u64::from(np.max(7 * segs * w) + 2 * np));
    // A word a pixel, then one a column for the front flat's solid top (view.wgsl `hidden`).
    let flags = g.storage("view flags", 4 * u64::from(np + w));
    let img = g.storage("view image", 4 * u64::from(np));
    let tag = g.storage("view tags", 16 * u64::from(np) + crate::PART_BYTES * u64::from(ctl.history[0]));
    let look = g.storage_init("view colours", bytemuck::cast_slice(&colours));
    // The heat module's material rows, which the overlay reads for temperature and glow: their stride from heat.rs.
    let src =
        format!("{CTL}{EMIT}const MAT_ROW: u32 = {}u;\n{}{}", crate::heat::ROW, include_str!("../shaders/view.wgsl"), include_str!("../shaders/overlay.wgsl"))
            + include_str!("../shaders/columns.wgsl") + include_str!("../shaders/settle.wgsl") + include_str!("../shaders/immersion.wgsl")
            + include_str!("../shaders/close.wgsl") + include_str!("../shaders/volume.wgsl") + include_str!("../shaders/contacts.wgsl");
    let m = g.module("view", &src, 10);
    let phi = &matter.solver.x[0];
    let bufs = [&matter.parts, &dens, &flags, &img, &look, ctl_buf, &tag, &matter.heat.state, &matter.heat.mats, phi];
    let b = g.bind(&m, Cfg { n: cap, a: matter.rho_ref.to_bits(), b: density, c: u32::from(matter.flat.on && ctl.nflat <= 1), ..Cfg::default() }, &matter.params, &bufs);
    let mut view_ops = vec![
        Op { pipe: g.pipe(&m, "clear"), bind: b, groups: groups(np) },
        Op { pipe: g.pipe(&m, "splat"), bind: b, groups: groups(cap) },
        Op { pipe: g.pipe(&m, "boxsum"), bind: b, groups: groups(np) },
        Op { pipe: g.pipe(&m, "seal"), bind: b, groups: groups(np) },
        Op { pipe: g.pipe(&m, "column_sum"), bind: b, groups: groups(w * segs) },
        Op { pipe: g.pipe(&m, "column_join"), bind: b, groups: Dispatch::Direct([w.div_ceil(64), 1]) },
        Op { pipe: g.pipe(&m, "column"), bind: b, groups: groups(w * segs) },
        Op { pipe: g.pipe(&m, "spray"), bind: b, groups: groups(cap) },
        Op { pipe: g.pipe(&m, "drops"), bind: b, groups: groups(np) },
    ];
    debug_assert_eq!(PARTICLE_PASSES.map(|i| g.pipe_names[view_ops[i].pipe].as_str()), ["view.splat", "view.spray"]);
    // The sun over the drawn matter (ADR 0076), before the overlay tints it; each kernel returns at once while off.
    let sm = g.module("sun", &format!("{CTL}{EMIT}{}", include_str!("../shaders/sun.wgsl")), 7);
    let (rays, rsegs) = (w + h - 1, w.min(h).div_ceil(SEG));
    let segs = g.storage("sun segments", 16 * u64::from(rays * rsegs));
    let lit = g.storage("sun light", 4 * (2 * u64::from(np) + 3 * u64::from(w.div_ceil(8) * h.div_ceil(8))));
    let sb = g.bind(&sm, Cfg::default(), &matter.params, &[&img, ctl_buf, &look, &flags, &segs, &lit, &dens]);
    view_ops.push(Op { pipe: g.pipe(&sm, "sun_sum"), bind: sb, groups: groups(rays * rsegs) });
    view_ops.push(Op { pipe: g.pipe(&sm, "sun_join"), bind: sb, groups: Dispatch::Direct([rays.div_ceil(64), 1]) });
    view_ops.push(Op { pipe: g.pipe(&sm, "sun_walk"), bind: sb, groups: groups(rays * rsegs) });
    view_ops.push(Op { pipe: g.pipe(&sm, "sun_bounce"), bind: sb, groups: Dispatch::Direct([(w.div_ceil(8) * h.div_ceil(8)).div_ceil(64), 1]) });
    view_ops.push(Op { pipe: g.pipe(&sm, "sun_shade"), bind: sb, groups: groups(np) });
    let gm = g.module("gas view", &format!("{CTL}{EMIT}{}", include_str!("../shaders/gasview.wgsl")), 4);
    let gb = g.bind(&gm, Cfg::default(), &matter.params, &[&img, ctl_buf, &matter.heat.gas, &dens]);
    // The glow's tiles (ADR 0083) into the density buffer, free since `column`, for the overlay pass to light by.
    view_ops.push(Op { pipe: g.pipe(&m, "glow_sum"), bind: b, groups: groups(64 * w.div_ceil(8) * h.div_ceil(8)) });
    view_ops.push(Op { pipe: g.pipe(&gm, "fire_light"), bind: gb, groups: groups(crate::heat::GAS_SLOTS) });
    view_ops.push(Op { pipe: g.pipe(&m, "glow_transport"), bind: b, groups: groups(w.div_ceil(8) * h.div_ceil(8)) });
    view_ops.push(Op { pipe: g.pipe(&m, "overlay"), bind: b, groups: groups(np) });
    debug_assert_eq!(
        GLOW_PASSES.map(|i| g.pipe_names[view_ops[i].pipe].as_str()),
        ["view.glow_sum", "gas view.fire_light", "view.glow_transport", "view.overlay"]
    );
    // The air over it all (ADR 0052): smoke, flame and steam.
    let am = g.module("air view", &format!("{CTL}{EMIT}{}", include_str!("../shaders/airview.wgsl")), 5);
    let ab = g.bind(
        &am,
        Cfg { n: np, a: matter.heat.heat_unit.to_bits(), ..Cfg::default() },
        &matter.params,
        &[&img, ctl_buf, &matter.heat.air.q, &matter.heat.mats, &dens],
    );
    // Fire and smoke pixels over that (ADR 0074).
    // The 3D look (ADR 0050), where the look has flats: their surfaces from the matter before the air goes over it,
    // then relief.wgsl's frame, which the draw shows in place of the cards. Without flats, word-sized stand-ins.
    let flats = ctl.nflat > 1;
    let field = (RELIEF_STEPS + 1) * w;
    let size = |n: u64| if flats { n } else { 4 };
    let surf = g.storage("flat surfaces", size(4 * SURF_WORDS as u64 * u64::from(w) * super::flats::MAX_FLATS as u64));
    // The frame, then its provenance (ADR 0059, prov.wgsl) a word a frame pixel, written only while asked for.
    let deep = g.storage("relief", size(4 * (u64::from(np) + u64::from(w) * ctl.fh as u64)));
    if flats {
        let steps = g.storage("relief steps", 16 * u64::from(field));
        let src = format!(
            "{CTL}const STEPS: u32 = {RELIEF_STEPS}u;\nconst BINS: u32 = {SPRAY_BINS}u;\n{}{}{}{}{}{}{}{}",
            include_str!("../shaders/prov.wgsl"),
            include_str!("../shaders/surface.wgsl"),
            include_str!("../shaders/landform.wgsl"),
            include_str!("../shaders/ground.wgsl"),
            include_str!("../shaders/relief.wgsl"),
            include_str!("../shaders/light.wgsl"),
            include_str!("../shaders/glass.wgsl"),
            include_str!("../shaders/spray.wgsl")
        );
        // spray.wgsl's sums: a frame's colours and weights, then its horizon a band of depth.
        let mist = g.storage("spray mist", 4 * (2 * u64::from(w) * u64::from(ctl.fh as u32) + u64::from(SPRAY_BINS * w)));
        let sm = g.module("flat surfaces", &src, 9);
        let sb = g.bind(&sm, Cfg::default(), &matter.params, &[&img, ctl_buf, &look, &flags, &surf, &deep, &steps, &tag, &mist]);
        let per_flat = groups(w * super::flats::MAX_FLATS as u32);
        view_ops.push(Op { pipe: g.pipe(&sm, "surface"), bind: sb, groups: per_flat });
        view_ops.push(Op { pipe: g.pipe(&sm, "edges"), bind: sb, groups: groups(super::flats::MAX_FLATS as u32) });
        view_ops.push(Op { pipe: g.pipe(&sm, "median"), bind: sb, groups: per_flat });
        view_ops.push(Op { pipe: g.pipe(&sm, "low"), bind: sb, groups: per_flat });
        view_ops.push(Op { pipe: g.pipe(&sm, "shape"), bind: sb, groups: per_flat });
        view_ops.push(Op { pipe: g.pipe(&sm, "soften"), bind: sb, groups: per_flat });
        view_ops.push(Op { pipe: g.pipe(&sm, "heaps"), bind: sb, groups: groups(w * super::flats::MAX_FLATS as u32 * 9) });
        view_ops.push(Op { pipe: g.pipe(&sm, "rise"), bind: sb, groups: groups(field) });
        view_ops.push(Op { pipe: g.pipe(&sm, "field"), bind: sb, groups: groups(field) });
        view_ops.push(Op { pipe: g.pipe(&sm, "relief"), bind: sb, groups: Dispatch::Direct([w.div_ceil(RELIEF_GROUP), 1]) });
        view_ops.push(Op { pipe: g.pipe(&sm, "drops"), bind: sb, groups: groups(np) });
        view_ops.push(Op { pipe: g.pipe(&sm, "cloud"), bind: sb, groups: groups(w * ctl.fh as u32) });
    }
    if matter.flat.on && ctl.nflat <= 1 {
        view_ops.push(Op { pipe: g.pipe(&m, "curtain"), bind: b, groups: groups(np) });
        view_ops.push(Op { pipe: g.pipe(&m, "immerse"), bind: b, groups: groups(np) });
        view_ops.push(Op { pipe: g.pipe(&m, "bury"), bind: b, groups: groups(np) });
        view_ops.push(Op { pipe: g.pipe(&m, "runner_row"), bind: b, groups: Dispatch::Direct([h.div_ceil(64), 1]) });
        view_ops.push(Op { pipe: g.pipe(&m, "relief_column"), bind: b, groups: groups(np) });
        view_ops.push(Op { pipe: g.pipe(&m, "volume"), bind: b, groups: groups(np) });
        view_ops.push(Op { pipe: g.pipe(&m, "contact_snapshot"), bind: b, groups: groups(np) });
        view_ops.push(Op { pipe: g.pipe(&m, "contact_fill"), bind: b, groups: groups(np) });
        debug_assert_eq!(g.pipe_names[view_ops[RUNNER_PASS].pipe], "view.runner_row");
        debug_assert_eq!(g.pipe_names[view_ops[BURIAL_PASS].pipe], "view.bury");
    }
    view_ops.push(Op { pipe: g.pipe(&am, "air"), bind: ab, groups: groups(np) });
    view_ops.push(Op { pipe: g.pipe(&gm, "gas_draw"), bind: gb, groups: groups(crate::heat::GAS_SLOTS) });
    let brush_ops = vec![Op { pipe: g.pipe(&m, "brush"), bind: b, groups: groups(cap) }];
    let prov_bind = draw_bind(&g.device, draws[1], &[ctl_buf, &img, &look, &deep, &flags]);
    let draw_bind = draw_bind(&g.device, draws[0], &[ctl_buf, &img, &look, &deep, &dens, expo]);
    let hm = g.module("hdr", &format!("{CTL}{EMIT}{}", include_str!("../shaders/hdr.wgsl")), 5);
    let hb = g.bind(&hm, Cfg::default(), &matter.params, &[&img, &look, ctl_buf, &dens, expo]);
    let hdr_ops = vec![Op { pipe: g.pipe(&hm, "meter"), bind: hb, groups: Dispatch::Direct([1, 1]) }];
    Built { view_ops, brush_ops, draw_bind, prov_bind, colours: look, surf, pixels: [flags, tag, img], hdr_ops, dens }
}

impl Live {
    /// What the picture shows over the matter (ADR 0074): `Overlay::None`, its temperature (ADR 0048) or its pressure.
    pub fn set_overlay(&mut self, overlay: Overlay) {
        self.ctl.mode = overlay as u32;
        self.matter.gpu.queue.write_buffer(&self.ctl_buf, 0, bytemuck::bytes_of(&self.ctl));
    }

    /// Diagnostic highlights in the final presentation pass only (ADR 0157).
    pub fn set_inspection(&mut self, mask: u32) {
        self.ctl.inspection[0] = mask & 63;
        self.matter.gpu.queue.write_buffer(&self.ctl_buf, 0, bytemuck::bytes_of(&self.ctl));
    }

    /// With `on`, the plain view is lit by the sun (ADR 0076, `sun.wgsl`): shadows, bounce, an ambient floor and the
    /// water's shimmer. Off by default, the picture the CPU renderer draws.
    pub fn set_lighting(&mut self, on: bool) {
        self.ctl.light = u32::from(on);
        self.matter.gpu.queue.write_buffer(&self.ctl_buf, 0, bytemuck::bytes_of(&self.ctl));
    }

    /// With `on`, the stepped edges of matter and ground are smoothed as the picture is fitted to the screen (ADR 0079,
    /// ADR 0091: `draw.wgsl` `contours`, the stairs followed and the liquids' edges from their density); the pixels
    /// themselves stay crisp. Off by default.
    pub fn set_smoothing(&mut self, on: bool) {
        self.set_smoothing_rule(if on { Smoothing::Contours } else { Smoothing::Off });
    }

    /// Which smoothing rule the draw uses (`Smoothing`); `set_smoothing` picks the default one or none.
    pub fn set_smoothing_rule(&mut self, rule: Smoothing) {
        self.ctl.aa = rule as u32;
        self.matter.gpu.queue.write_buffer(&self.ctl_buf, 0, bytemuck::bytes_of(&self.ctl));
    }

    /// `set_overlay` with the temperature or none.
    pub fn set_temperature_view(&mut self, temperature: bool) {
        self.set_overlay(if temperature { Overlay::Temperature } else { Overlay::None });
    }

    /// With `on`, the air is drawn clear (alpha 0) into a premultiplied surface, so a page can put its own backdrop
    /// behind the canvas; matter stays opaque, and smoke and steam over the air partly see-through. One flat only; off
    /// by default. False, and nothing changed, when the surface cannot be premultiplied.
    pub fn set_clear_air(&mut self, on: bool) -> bool {
        if let Some(s) = &self.surface {
            let want = if on { wgpu::CompositeAlphaMode::PreMultiplied } else { wgpu::CompositeAlphaMode::Opaque };
            // A web canvas takes both modes by the WebGPU spec, though wgpu's web backend lists only Opaque.
            if !self.alpha_modes.contains(&want) && !cfg!(target_arch = "wasm32") {
                return false;
            }
            self.config.alpha_mode = want;
            s.configure(&self.matter.gpu.device, &self.config);
        }
        self.ctl.clear = u32::from(on);
        self.matter.gpu.queue.write_buffer(&self.ctl_buf, 0, bytemuck::bytes_of(&self.ctl));
        true
    }

    /// Draws `look` from now on; the pointer maps onto its rectangle.
    pub fn show(&mut self, look: &Look) {
        let b = build(&mut self.matter, &mut self.ctl, &self.ctl_buf, &self.hdr.expo, [&self.draw, &self.prov_draw], look);
        (self.view_ops, self.brush_ops, self.draw_bind, self.prov_bind, self.colours, self.surf, self.pixels) =
            (b.view_ops, b.brush_ops, b.draw_bind, b.prov_bind, b.colours, b.surf, b.pixels);
        (self.hdr_ops, self.view_dens) = (b.hdr_ops, b.dens);
        self.look = look.clone();
        self.cross = super::cross::Cross::build(&mut self.matter, &self.ctl, look, &self.tally, self.cross.on);
        self.stamps.forget();
        self.resize(self.config.width, self.config.height);
    }
}
