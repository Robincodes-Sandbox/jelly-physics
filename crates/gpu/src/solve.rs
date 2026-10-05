//! The pressure solve as recorded dispatches: conjugate gradients on the fine level, a multigrid V-cycle as the
//! preconditioner (`shaders/mg.wgsl`), dot products by fixed tree (`shaders/reduce.wgsl`). A fixed number of
//! iterations: no tick waits on the GPU to test a residual.

use crate::kernels::{groups, Cfg, Gpu, Module, Op};

/// Scalars: 0 sigma, 1 d.q, 2 sigma new.
const SIGMA: u32 = 0;
const DQ: u32 = 1;
const SIGMA_NEW: u32 = 2;

struct Level {
    nx: u32,
    ny: u32,
    /// (b, src y, dst x, res, coarse b) and (b, src x, dst y, res, coarse y).
    s1: usize,
    s2: usize,
}

pub struct Solver {
    levels: Vec<Level>,
    coarsen: usize,
    first: usize,
    sweep: usize,
    residual: usize,
    restrict: usize,
    prolong: usize,
    bottom: usize,
    start: usize,
    apply: usize,
    step_x: usize,
    direction: usize,
    roll: usize,
    dot1: usize,
    dot2: usize,
    /// Per right-hand side: (cg bind, cg bind with cfg.a = 1).
    cg: Vec<(usize, usize)>,
    /// dot(z, r) into sigma, into sigma new, dot(d, q).
    dots: [usize; 3],
    parts: u32,
    /// The fine level's potential, the solution.
    pub x: wgpu::Buffer,
}

pub struct Shared<'a> {
    pub params: &'a wgpu::Buffer,
    pub kind: &'a wgpu::Buffer,
    pub nx: u32,
    pub ny: u32,
    pub coarsest_cells: u32,
    pub coarse_sweep_pairs: u32,
}

impl Solver {
    /// `rhs` are the right-hand sides this solver will be asked for, by index.
    pub fn new(gpu: &mut Gpu, sh: &Shared, rhs: &[&wgpu::Buffer]) -> Solver {
        let mg = gpu.module("mg", include_str!("shaders/mg.wgsl"), 7);
        let cgm = gpu.module("cg", include_str!("shaders/cg.wgsl"), 8);
        let red = gpu.module("reduce", include_str!("shaders/reduce.wgsl"), 4);
        let n = sh.nx * sh.ny;
        let f32s = |n: u32| 4 * u64::from(n);
        let (x, r, z, d, q) =
            (gpu.storage("x", f32s(n)), gpu.storage("r", f32s(n)), gpu.storage("z", f32s(n)), gpu.storage("d", f32s(n)), gpu.storage("q", f32s(n)));
        let parts = n.div_ceil(2048);
        let part = gpu.storage("partials", f32s(parts));
        let scal = gpu.storage("scalars", 32);
        let (dummy_a, dummy_b) = (gpu.storage("dummy a", 16), gpu.storage("dummy b", 16));

        // Level buffers: kind, b, x, y, r. The fine level's b is CG's r and its y is CG's z.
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
            b: Option<wgpu::Buffer>,
            x: wgpu::Buffer,
            y: Option<wgpu::Buffer>,
            r: wgpu::Buffer,
        }
        let bufs: Vec<Bufs> = dims
            .iter()
            .enumerate()
            .map(|(l, &(w, h))| {
                let m = w * h;
                let own = |name: &str| (l > 0).then(|| gpu.storage(name, f32s(m)));
                Bufs { kind: own("kind l"), b: own("b l"), x: gpu.storage("x l", f32s(m)), y: own("y l"), r: gpu.storage("r l", f32s(m)) }
            })
            .collect();
        let kind = |l: usize| bufs[l].kind.as_ref().unwrap_or(sh.kind);
        let b = |l: usize| bufs[l].b.as_ref().unwrap_or(&r);
        let y = |l: usize| bufs[l].y.as_ref().unwrap_or(&z);
        let mut levels = Vec::new();
        for (l, &(w, h)) in dims.iter().enumerate() {
            let last = l + 1 == dims.len();
            let (cw, ch) = dims.get(l + 1).copied().unwrap_or((0, 0));
            let cfg = Cfg { nx: w, ny: h, n: w * h, a: sh.coarse_sweep_pairs, c: cw, d: ch, ..Cfg::default() };
            let kc = if last { &dummy_a } else { kind(l + 1) };
            let (cb, cy) = if last { (&dummy_b, &dummy_b) } else { (b(l + 1), y(l + 1)) };
            let s1 = gpu.bind(&mg, cfg, sh.params, &[kind(l), kc, b(l), y(l), &bufs[l].x, &bufs[l].r, cb]);
            let s2 = gpu.bind(&mg, cfg, sh.params, &[kind(l), kc, b(l), &bufs[l].x, y(l), &bufs[l].r, cy]);
            levels.push(Level { nx: w, ny: h, s1, s2 });
        }
        let cfg = Cfg { nx: sh.nx, ny: sh.ny, n, ..Cfg::default() };
        let cg = rhs
            .iter()
            .map(|bb| {
                let s = [sh.kind, &scal, &x, &r, &z, &d, &q, *bb];
                (gpu.bind(&cgm, cfg, sh.params, &s), gpu.bind(&cgm, Cfg { a: 1, ..cfg }, sh.params, &s))
            })
            .collect();
        let dot = |gpu: &mut Gpu, a: &wgpu::Buffer, bb: &wgpu::Buffer, slot: u32| {
            gpu.bind(&red, Cfg { n, a: slot, b: parts, ..Cfg::default() }, sh.params, &[a, bb, &part, &scal])
        };
        let dots = [dot(gpu, &z, &r, SIGMA), dot(gpu, &z, &r, SIGMA_NEW), dot(gpu, &d, &q, DQ)];
        let p = |gpu: &mut Gpu, m: &Module, e: &str| gpu.pipe(m, e);
        Solver {
            coarsen: p(gpu, &mg, "coarsen"),
            first: p(gpu, &mg, "first"),
            sweep: p(gpu, &mg, "sweep"),
            residual: p(gpu, &mg, "residual"),
            restrict: p(gpu, &mg, "restrict_residual"),
            prolong: p(gpu, &mg, "prolong"),
            bottom: p(gpu, &mg, "bottom"),
            start: p(gpu, &cgm, "start"),
            apply: p(gpu, &cgm, "apply"),
            step_x: p(gpu, &cgm, "step_x"),
            direction: p(gpu, &cgm, "direction"),
            roll: p(gpu, &cgm, "roll"),
            dot1: p(gpu, &red, "dot1"),
            dot2: p(gpu, &red, "dot2"),
            levels,
            cg,
            dots,
            parts,
            x,
        }
    }

    pub fn levels(&self) -> usize {
        self.levels.len()
    }

    /// Coarse cell types from the fine level's, once per substep after classification.
    pub fn record_coarsen(&self, ops: &mut Vec<Op>) {
        for l in 0..self.levels.len().saturating_sub(1) {
            let c = &self.levels[l + 1];
            ops.push(Op { pipe: self.coarsen, bind: self.levels[l].s1, groups: groups(c.nx * c.ny) });
        }
    }

    fn vcycle(&self, ops: &mut Vec<Op>, l: usize) {
        let lv = &self.levels[l];
        let g = groups(lv.nx * lv.ny);
        let op = |pipe, bind, groups| Op { pipe, bind, groups };
        if l + 1 == self.levels.len() {
            ops.push(op(self.bottom, lv.s2, [1, 1]));
            return;
        }
        let c = &self.levels[l + 1];
        ops.push(op(self.first, lv.s1, g));
        ops.push(op(self.sweep, lv.s2, g));
        ops.push(op(self.residual, lv.s1, g));
        ops.push(op(self.restrict, lv.s1, groups(c.nx * c.ny)));
        self.vcycle(ops, l + 1);
        ops.push(op(self.prolong, lv.s2, g));
        ops.push(op(self.sweep, lv.s1, g));
        ops.push(op(self.sweep, lv.s2, g));
    }

    fn dot(&self, ops: &mut Vec<Op>, which: usize) {
        ops.push(Op { pipe: self.dot1, bind: self.dots[which], groups: [self.parts, 1] });
        ops.push(Op { pipe: self.dot2, bind: self.dots[which], groups: [1, 1] });
    }

    /// Solves into `x` for right-hand side `rhs` (an index into the list given to `new`).
    pub fn record(&self, ops: &mut Vec<Op>, rhs: usize, iterations: u32) {
        let (bind, bind_first) = self.cg[rhs];
        let lv = &self.levels[0];
        let g = groups(lv.nx * lv.ny);
        let op = |pipe, bind| Op { pipe, bind, groups: g };
        ops.push(op(self.start, bind));
        self.vcycle(ops, 0);
        self.dot(ops, 0);
        ops.push(op(self.direction, bind_first));
        for _ in 0..iterations {
            ops.push(op(self.apply, bind));
            self.dot(ops, 2);
            ops.push(op(self.step_x, bind));
            self.vcycle(ops, 0);
            self.dot(ops, 1);
            ops.push(op(self.direction, bind));
            ops.push(Op { pipe: self.roll, bind, groups: [1, 1] });
        }
    }
}
