//! The pressure solve as recorded dispatches: conjugate gradients on the fine level, a multigrid V-cycle as the
//! preconditioner (`shaders/mg.wgsl`, Galerkin coarse operators as `jp-matter`'s), dot products by fixed tree (`shaders/reduce.wgsl`,
//! `tree.wgsl`; `apply` and the V-cycle's last sweep sum their tile's part as they go, #98). A fixed number of
//! iterations: no tick waits on the GPU to test a residual. Every level works on its active tiles only
//! (`shaders/tiles.wgsl`): one workgroup per tile of the level, dispatched direct, those past the substep's count of
//! active tiles idle. Not indirect: Dawn's D3D12 backend costs ~55 us an indirect dispatch (docs/learnings/windows-d3d12.md).

use crate::kernels::{Cfg, Dispatch, Gpu, Module, Op, groups};

/// Scalars: 0 sigma, 1 d.q, 2 sigma new.
const SIGMA: u32 = 0;
const DQ: u32 = 1;
const SIGMA_NEW: u32 = 2;
const TILE: u32 = 16;

struct Level {
    nx: u32,
    ny: u32,
    /// (b, src y, dst x, res, coarse b) and (b, src x, dst y, res, coarse y).
    s1: usize,
    s2: usize,
    /// s2 with the solver's scalars in res's slot, for the fine level's `sweep_dot`; s2 on the others.
    s_dot: usize,
    /// Tiles across and down; the tiles bind group.
    tiles: [u32; 2],
    tile_bind: usize,
}

impl Level {
    /// A workgroup per tile; `list` holds the active ones first and NONE after.
    fn over(&self) -> Dispatch {
        Dispatch::Direct([self.tiles[0] * self.tiles[1], 1])
    }
}

struct Rhs {
    /// The cg bind group, the same with cfg.a = 1 (first direction) and with cfg.a = 2 (the last `step_x`).
    bind: usize,
    bind_first: usize,
    bind_last: usize,
    warm: bool,
    /// dot(z, r) into sigma, into sigma new, dot(d, q).
    dots: [usize; 3],
}

pub struct Solver {
    levels: Vec<Level>,
    coarsen: usize,
    tiles_reset: usize,
    tiles_mark: usize,
    coefs: usize,
    first: usize,
    sweep: usize,
    sweep_dot: usize,
    residual: usize,
    restrict: usize,
    prolong: usize,
    bottom: usize,
    start: usize,
    start_r: usize,
    apply: usize,
    step_x: usize,
    direction: usize,
    roll: usize,
    dot1: usize,
    dot2: usize,
    rhs: Vec<Rhs>,
    /// The fine level's potential per right-hand side, the solutions. A warm-started one carries over substeps.
    pub x: Vec<wgpu::Buffer>,
    /// CG's residual, search direction and the operator applied to it, for the bodies' term (ADR 0042).
    pub r: wgpu::Buffer,
    /// CG's scalars (`cg.wgsl`), with its breakdown counts for diagnosis.
    pub scal: wgpu::Buffer,
    pub d: wgpu::Buffer,
    pub q: wgpu::Buffer,
}

/// Where a recorded solve takes more terms in its operator: after `start_r` forms the warm start's residual, and
/// after each `apply`; positions in the ops, a term goes before the op there. `apply` sums d.q's tile parts before
/// the term is in q, so a term at `apply` is followed by `redot`, which sums them again.
pub struct Hooks {
    pub start: Option<usize>,
    pub apply: Vec<usize>,
    pub redot: Op,
}

pub struct Shared<'a> {
    pub params: &'a wgpu::Buffer,
    pub kind: &'a wgpu::Buffer,
    /// The fine level's face weights, 1 over the relative density (mix.wgsl).
    pub solid: &'a wgpu::Buffer,
    pub wf: &'a wgpu::Buffer,
    pub nx: u32,
    pub ny: u32,
    pub coarsest_cells: u32,
    pub coarse_sweep_pairs: u32,
}

impl Solver {
    /// `rhs` are the right-hand sides this solver will be asked for, by index, each with whether it warm-starts.
    pub fn new(gpu: &mut Gpu, sh: &Shared, rhs: &[(&wgpu::Buffer, bool)]) -> Solver {
        let tree = include_str!("shaders/tree.wgsl");
        let mg = gpu.module("mg", &format!("{tree}\n{}", include_str!("shaders/mg.wgsl")), 10);
        let cgm = gpu.module("cg", &format!("{tree}\n{}", include_str!("shaders/cg.wgsl")), 10);
        let red = gpu.module("reduce", &format!("{tree}\n{}", include_str!("shaders/reduce.wgsl")), 6);
        let tl = gpu.module("tiles", include_str!("shaders/tiles.wgsl"), 7);
        let n = sh.nx * sh.ny;
        let f32s = |n: u32| 4 * u64::from(n);
        let (r, z, d, q) = (gpu.storage("r", f32s(n)), gpu.storage("z", f32s(n)), gpu.storage("d", f32s(n)), gpu.storage("q", f32s(n)));
        // Eight scalars, then the dots' per-tile partials (tree.wgsl PART): in one buffer, as `cg` and `mg` are at
        // WebGPU's ten storage buffers a stage (ADR 0035).
        let [tx, ty] = [sh.nx.div_ceil(TILE), sh.ny.div_ceil(TILE)];
        let scal = gpu.storage("scalars", f32s(8 + tx * ty));
        // The coarsest level's missing coarser level: four buffers, not one, as WebGPU refuses a buffer bound twice
        // in one group where either binding is writable.
        let dummy: Vec<wgpu::Buffer> = (0..5).map(|_| gpu.storage("dummy", 16)).collect();

        // Level buffers: kind, coefficients, b, x, y, r, tile flags and list. The fine level's b is CG's r and its y is CG's z.
        let mut dims = vec![(sh.nx, sh.ny)];
        while dims.len() < 16 {
            let (w, h) = dims[dims.len() - 1];
            if w * h <= sh.coarsest_cells || w < 4 || h < 4 {
                break;
            }
            dims.push((w.div_ceil(2), h.div_ceil(2)));
        }
        struct Bufs {
            kind: Option<wgpu::Buffer>,
            coef: wgpu::Buffer,
            b: Option<wgpu::Buffer>,
            x: wgpu::Buffer,
            y: Option<wgpu::Buffer>,
            r: wgpu::Buffer,
            flags: wgpu::Buffer,
            list: wgpu::Buffer,
            args: usize,
        }
        let tiles_of = |w: u32, h: u32| [w.div_ceil(TILE), h.div_ceil(TILE)];
        let mut bufs: Vec<Bufs> = Vec::new();
        for (l, &(w, h)) in dims.iter().enumerate() {
            let m = w * h;
            let [tx, ty] = tiles_of(w, h);
            let own = |name: &str| (l > 0).then(|| gpu.storage(name, f32s(m)));
            let (kind, b, y) = (own("kind l"), own("b l"), own("y l"));
            let (x, r) = (gpu.storage("x l", f32s(m)), gpu.storage("r l", f32s(m)));
            let (flags, list) = (gpu.storage("tile flags", f32s(tx * ty)), gpu.storage("tile list", f32s(tx * ty)));
            let coef = gpu.storage("coef l", 16 * u64::from(m));
            bufs.push(Bufs { kind, coef, b, x, y, r, flags, list, args: gpu.indirect_args("tile args") });
        }
        let kind = |l: usize| bufs[l].kind.as_ref().unwrap_or(sh.kind);
        let b = |l: usize| bufs[l].b.as_ref().unwrap_or(&r);
        let y = |l: usize| bufs[l].y.as_ref().unwrap_or(&z);
        let mut levels = Vec::new();
        for (l, &(w, h)) in dims.iter().enumerate() {
            let last = l + 1 == dims.len();
            let (cw, ch) = dims.get(l + 1).copied().unwrap_or((0, 0));
            let cfg = Cfg { nx: w, ny: h, n: w * h, a: sh.coarse_sweep_pairs, c: cw, d: ch, ..Cfg::default() };
            let (kc, cb, cy, cl, cc) = if last {
                (&dummy[0], &dummy[1], &dummy[2], &dummy[3], &dummy[4])
            } else {
                (kind(l + 1), b(l + 1), y(l + 1), &bufs[l + 1].list, &bufs[l + 1].coef)
            };
            let bl = &bufs[l];
            let s1 = gpu.bind(&mg, cfg, sh.params, &[&bl.coef, kc, b(l), y(l), &bl.x, &bl.r, cb, &bl.list, cl, cc]);
            let s2 = gpu.bind(&mg, cfg, sh.params, &[&bl.coef, kc, b(l), &bl.x, y(l), &bl.r, cy, &bl.list, cl, cc]);
            let s_dot = if l == 0 { gpu.bind(&mg, cfg, sh.params, &[&bl.coef, kc, b(l), &bl.x, y(l), &scal, cy, &bl.list, cl, cc]) } else { s2 };
            let args = gpu.indirect[bl.args].clone();
            let tile_bind = gpu.bind(&tl, cfg, sh.params, &[kind(l), &bl.flags, &bl.list, &args, &bl.coef, sh.wf, sh.solid]);
            levels.push(Level { nx: w, ny: h, s1, s2, s_dot, tiles: tiles_of(w, h), tile_bind });
        }
        let cfg = Cfg { nx: sh.nx, ny: sh.ny, n, ..Cfg::default() };
        let fine = &bufs[0];
        let dot = |gpu: &mut Gpu, a: &wgpu::Buffer, bb: &wgpu::Buffer, slot: u32| {
            let c = Cfg { a: slot, b: tx * ty, ..cfg };
            gpu.bind(&red, c, sh.params, &[a, bb, &scal, sh.kind, &fine.list, &fine.flags])
        };
        let x: Vec<wgpu::Buffer> = rhs.iter().map(|_| gpu.storage("x", f32s(n))).collect();
        let rhs = rhs
            .iter()
            .zip(&x)
            .map(|(&(bb, warm), x)| {
                let s = [&fine.coef, &scal, x, &r, &z, &d, &q, bb, &fine.list, &fine.flags];
                let c = Cfg { b: u32::from(warm), ..cfg };
                Rhs {
                    bind: gpu.bind(&cgm, c, sh.params, &s),
                    bind_first: gpu.bind(&cgm, Cfg { a: 1, ..c }, sh.params, &s),
                    bind_last: gpu.bind(&cgm, Cfg { a: 2, ..c }, sh.params, &s),
                    warm,
                    dots: [dot(gpu, &z, &r, SIGMA), dot(gpu, &z, &r, SIGMA_NEW), dot(gpu, &d, &q, DQ)],
                }
            })
            .collect();
        let p = |gpu: &mut Gpu, m: &Module, e: &str| gpu.pipe(m, e);
        Solver {
            scal,
            coarsen: p(gpu, &mg, "coarsen"),
            tiles_reset: p(gpu, &tl, "reset"),
            tiles_mark: p(gpu, &tl, "mark"),
            coefs: p(gpu, &tl, "coefs"),
            first: p(gpu, &mg, "first"),
            sweep: p(gpu, &mg, "sweep"),
            sweep_dot: p(gpu, &mg, "sweep_dot"),
            residual: p(gpu, &mg, "residual"),
            restrict: p(gpu, &mg, "restrict_residual"),
            prolong: p(gpu, &mg, "prolong"),
            bottom: p(gpu, &mg, "bottom"),
            start: p(gpu, &cgm, "start"),
            start_r: p(gpu, &cgm, "start_r"),
            apply: p(gpu, &cgm, "apply"),
            step_x: p(gpu, &cgm, "step_x"),
            direction: p(gpu, &cgm, "direction"),
            roll: p(gpu, &cgm, "roll"),
            dot1: p(gpu, &red, "dot1"),
            dot2: p(gpu, &red, "dot2"),
            levels,
            rhs,
            x,
            r,
            d,
            q,
        }
    }

    pub fn levels(&self) -> usize {
        self.levels.len()
    }

    /// The fine level's coefficients from its cell types, every coarser level's from the one above, then every
    /// level's active tiles; once per substep after classification.
    pub fn record_levels(&self, ops: &mut Vec<Op>) {
        let f = &self.levels[0];
        ops.push(Op { pipe: self.coefs, bind: f.tile_bind, groups: groups(f.nx * f.ny) });
        for l in 0..self.levels.len().saturating_sub(1) {
            let c = &self.levels[l + 1];
            ops.push(Op { pipe: self.coarsen, bind: self.levels[l].s1, groups: groups(c.nx * c.ny) });
        }
        for lv in &self.levels {
            ops.push(Op { pipe: self.tiles_reset, bind: lv.tile_bind, groups: Dispatch::Direct([1, 1]) });
            ops.push(Op { pipe: self.tiles_mark, bind: lv.tile_bind, groups: Dispatch::Direct(lv.tiles) });
        }
    }

    fn vcycle(&self, ops: &mut Vec<Op>, l: usize) {
        let lv = &self.levels[l];
        let g = lv.over();
        let op = |pipe, bind, groups| Op { pipe, bind, groups };
        if l + 1 == self.levels.len() {
            ops.push(op(self.bottom, lv.s2, Dispatch::Direct([1, 1])));
            return;
        }
        let c = &self.levels[l + 1];
        ops.push(op(self.first, lv.s1, g));
        ops.push(op(self.sweep, lv.s2, g));
        ops.push(op(self.residual, lv.s1, g));
        ops.push(op(self.restrict, lv.s1, c.over()));
        self.vcycle(ops, l + 1);
        ops.push(op(self.prolong, lv.s2, g));
        ops.push(op(self.sweep, lv.s1, g));
        ops.push(if l == 0 { op(self.sweep_dot, lv.s_dot, g) } else { op(self.sweep, lv.s2, g) });
    }

    fn dot1(&self, bind: usize) -> Op {
        Op { pipe: self.dot1, bind, groups: self.levels[0].over() }
    }

    /// The sum of the tile parts the op before left.
    fn dot2(&self, ops: &mut Vec<Op>, bind: usize) {
        ops.push(Op { pipe: self.dot2, bind, groups: Dispatch::Direct([1, 1]) });
    }

    /// z = M r, then r.z; on the fine level alone the V-cycle is `bottom`, which leaves no parts.
    fn precondition(&self, ops: &mut Vec<Op>, bind: usize) {
        self.vcycle(ops, 0);
        if self.levels.len() == 1 {
            ops.push(self.dot1(bind));
        }
        self.dot2(ops, bind);
    }

    /// Solves into `x[rhs]` for right-hand side `rhs` (an index into the list given to `new`). The last iteration
    /// stops at its `step_x`: nothing reads r, z, d or q after a solve, and the next one starts them again, so a
    /// further V-cycle, dot and direction would be work for nobody (#98). That `step_x` keeps `roll`'s diagnosis.
    pub fn record(&self, ops: &mut Vec<Op>, rhs: usize, iterations: u32) -> Hooks {
        let rh = &self.rhs[rhs];
        let g = self.levels[0].over();
        let op = |pipe, bind| Op { pipe, bind, groups: g };
        ops.push(op(self.start, rh.bind));
        let mut hooks = Hooks { start: None, apply: Vec::new(), redot: self.dot1(rh.dots[2]) };
        if rh.warm {
            ops.push(op(self.start_r, rh.bind));
            hooks.start = Some(ops.len());
        }
        if iterations == 0 {
            return hooks;
        }
        self.precondition(ops, rh.dots[0]);
        ops.push(op(self.direction, rh.bind_first));
        for k in 0..iterations {
            ops.push(op(self.apply, rh.bind));
            hooks.apply.push(ops.len());
            self.dot2(ops, rh.dots[2]);
            if k + 1 == iterations {
                ops.push(op(self.step_x, rh.bind_last));
                break;
            }
            ops.push(op(self.step_x, rh.bind));
            self.precondition(ops, rh.dots[1]);
            ops.push(op(self.direction, rh.bind));
            ops.push(Op { pipe: self.roll, bind: rh.bind, groups: Dispatch::Direct([1, 1]) });
        }
        hooks
    }
}
