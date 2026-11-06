//! `cargo run --release -p jp-harness --features gpu --example solid <mode> ...` (pixel-game-4#230): how solid loaded
//! grains read, on the live GPU path at the viewer's canvas (1.5 cm, the sandbox), sleep on.
//!
//! - `tower <material> <nozzle_px> <target_m> <max_pour_s> <rest_s> [csv]`: pours at the canvas centre, the nozzle
//!   kept 0.6 m over the heap's top, until the top reaches `target_m` or `max_pour_s` runs out; then watches it for
//!   `rest_s`. Tracked from the moment the pour stops: the particles near the top and at mid-height on the axis,
//!   and on the mid-height flank, their mean position every tick (the CSV). Printed: the top's sag, the base's
//!   packing, the ringing (amplitude and period of each tracked set about its own slow drift), the time to sleep and
//!   the substep's GPU time by phase.
//! - `fall <material>`: a 0.2 s pour high up, then its centroid every tick until it nears the floor; the acceleration
//!   fitted by least squares against g.
//!
use jp_gpu::{Input, Live};
use jp_harness::run::{commands_at, new_sim};
use jp_harness::scenes::SceneId;
use std::fmt::Write as _;

const W: u32 = 1225;
const H: u32 = 672;

struct Run {
    live: Live,
    s: f32,
    hz: u32,
    mat: u16,
}

/// A still to `$STILLS/<name>.png` when STILLS is set, for the look only.
fn still(live: &mut Live, name: &str) -> Result<(), String> {
    let Ok(dir) = std::env::var("STILLS") else { return Ok(()) };
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let (cw, ch, rgba) = live.capture()?;
    jp_harness::media::png(std::path::Path::new(&format!("{dir}/{name}.png")), &jp_render::Image { w: cw as usize, h: ch as usize, rgba }, 1)
}

fn setup(name: &str) -> Result<Run, String> {
    // SCALE=k runs at k times the 1.5 cm pixel (the scale branch's x10 is k = 10), by the pixel size alone.
    let k: f32 = std::env::var("SCALE").ok().and_then(|v| v.parse().ok()).unwrap_or(1.0);
    let (mut sim, sc) = new_sim(SceneId::Sandbox, 0.015 * k)?;
    let mat = sim.table.id(name).ok_or("no such material")?.0;
    sim.advance_with(&commands_at(&sc, 0), |_, _, _, _| Ok::<_, String>(Default::default()))?;
    // Experiments only: CORR overrides the density correction's share a substep.
    if let Some(c) = std::env::var("CORR").ok().and_then(|v| v.parse().ok()) {
        sim.settings.matter.density_correction = c;
    }
    if let Some(n) = std::env::var("SWEEPS").ok().and_then(|v| v.parse().ok()) {
        sim.settings.matter.friction_iterations = n;
    }
    // JAM=rate,stress sets the jam (ADR 0101); JAM=0 turns it off, the before.
    if let Ok(v) = std::env::var("JAM") {
        let mut it = v.split(',').filter_map(|x| x.parse::<f32>().ok());
        sim.settings.matter.jam_rate_hz = it.next().unwrap_or(0.0);
        if let Some(st) = it.next() {
            sim.settings.matter.jam_stress_pa = st;
        }
        if let Some(v) = it.next() {
            sim.settings.matter.jam_speed_m_s = v;
        }
    }
    let mut live = Live::headless(W, H, &sim.world, &sim.table, &sim.settings, 600_000)?;
    live.show(&jp_harness::look::gpu_look(&sim, sc.view));
    Ok(Run { s: sim.settings.pixel_size_m, hz: sim.settings.tick_hz, live, mat })
}

/// Mean position (px) of the listed particles, or None if any is gone.
fn mean_of(p: &[([f32; 4], u16)], ids: &[usize], s: f32) -> Option<(f32, f32)> {
    let mut a = (0.0, 0.0);
    for &i in ids {
        let q = p.get(i)?;
        a.0 += q.0[0] / s;
        a.1 += q.0[1] / s;
    }
    let n = ids.len().max(1) as f32;
    Some((a.0 / n, a.1 / n))
}

/// The heap's top (px) within `half` px of `xc`, the 99th percentile of height there.
/// The heap's flank angle at rest, degrees: over 1 px columns, the rise from a quarter to three quarters of the heap's
/// height over the run between the outermost columns that reach them, averaged over the two sides.
fn flank_angle(p: &[([f32; 4], u16)], mat: u16, s: f32, floor: f32) -> f32 {
    let mut cols = std::collections::BTreeMap::<i32, f32>::new();
    for q in p.iter().filter(|q| q.1 == mat) {
        let h = cols.entry((q.0[0] / s) as i32).or_insert(0.0);
        *h = h.max(q.0[1] / s - floor);
    }
    let hmax = cols.values().copied().fold(0.0, f32::max);
    let (lo, hi) = (0.25 * hmax, 0.75 * hmax);
    let reach = |t: f32| {
        let x: Vec<i32> = cols.iter().filter(|c| *c.1 >= t).map(|c| *c.0).collect();
        (x.first().copied().unwrap_or(0) as f32, x.last().copied().unwrap_or(0) as f32)
    };
    let ((l25, r25), (l75, r75)) = (reach(lo), reach(hi));
    let run = 0.5 * ((l75 - l25) + (r25 - r75)).max(1.0);
    (hi - lo).atan2(run).to_degrees()
}

fn top_near(p: &[([f32; 4], u16)], mat: u16, xc: f32, half: f32, s: f32) -> f32 {
    let mut y: Vec<f32> = p.iter().filter(|q| q.1 == mat && (q.0[0] / s - xc).abs() < half).map(|q| q.0[1] / s).collect();
    if y.is_empty() {
        return 0.0;
    }
    y.sort_by(f32::total_cmp);
    y[y.len() * 99 / 100]
}

/// Amplitude (half the peak to peak, px) and period (s) of a series about its slow drift: the drift is the centred
/// moving mean over `win` samples, the period from the crossings of the residual through zero.
fn ring(y: &[f32], dt: f32, win: usize) -> (f32, f32, f32) {
    let n = y.len();
    if n < 2 * win + 4 {
        return (0.0, 0.0, 0.0);
    }
    let mut r = Vec::with_capacity(n);
    for i in win..n - win {
        let m: f32 = y[i - win..=i + win].iter().sum::<f32>() / (2 * win + 1) as f32;
        r.push(y[i] - m);
    }
    let (lo, hi) = r.iter().fold((f32::MAX, f32::MIN), |a, &v| (a.0.min(v), a.1.max(v)));
    let rms = (r.iter().map(|v| v * v).sum::<f32>() / r.len() as f32).sqrt();
    let ups: Vec<usize> = (1..r.len()).filter(|&i| r[i - 1] < 0.0 && r[i] >= 0.0).collect();
    let period = if ups.len() >= 2 { (ups[ups.len() - 1] - ups[0]) as f32 * dt / (ups.len() - 1) as f32 } else { 0.0 };
    (0.5 * (hi - lo), period, rms)
}

/// One tick's pour at the canvas centre, then one a quarter higher: the world x (px) under the canvas centre and the
/// canvas y for a world height (px), from where the rows landed. Both ticks' particles stay and join the heap.
fn calibrate(r: &mut Run) -> Result<(f32, f32, f32), String> {
    let dt = 1.0 / r.hz as f32;
    let mut at = [(0.0f32, 0.0f32); 2];
    let mut seen = 0usize;
    for (k, yc) in [H as f32 * 0.5, H as f32 * 0.25].into_iter().enumerate() {
        r.live.tick(dt, Input { x: W as f32 * 0.5, y: yc, pour: true, width_px: 8, material: r.mat, ..Input::default() })?;
        let p = r.live.read_particles_of()?;
        let new: Vec<_> = p[seen..].iter().filter(|q| q.1 == r.mat).collect();
        seen = p.len();
        let n = new.len().max(1) as f32;
        at[k] = (new.iter().map(|q| q.0[0] / r.s).sum::<f32>() / n, new.iter().map(|q| q.0[1] / r.s).fold(f32::MIN, f32::max));
    }
    // World y rises as canvas y falls: canvas = c0 - k world.
    let k = (H as f32 * 0.25) / (at[1].1 - at[0].1);
    let c0 = H as f32 * 0.5 + k * at[0].1;
    Ok((at[0].0, c0, k))
}

fn tower(a: &[String]) -> Result<(), String> {
    let name = a.get(2).map_or("ice", String::as_str);
    let nozzle: u32 = a.get(3).and_then(|v| v.parse().ok()).unwrap_or(32);
    let target_m: f32 = a.get(4).and_then(|v| v.parse().ok()).unwrap_or(4.0);
    let max_pour: f32 = a.get(5).and_then(|v| v.parse().ok()).unwrap_or(30.0);
    let rest_s: f32 = a.get(6).and_then(|v| v.parse().ok()).unwrap_or(10.0);
    let csv = a.get(7).cloned();
    let mut r = setup(name)?;
    let (s, hz, mat) = (r.s, r.hz, r.mat);
    let dt = 1.0 / hz as f32;
    let target_px = target_m / s;
    let (xc, c0, kc) = calibrate(&mut r)?;
    let to_canvas = |y: f32| c0 - kc * y;
    let (mut top, mut floor) = (0.0f32, 0.0f32);
    let mut fit = String::from("t_s,height_px,u,v,spin,strain,base_u,base_v,base_spin,base_strain\n");
    let mut t = 2u32;
    let mut stop = None;
    // The pour: the nozzle 40 px over the top, checked every quarter second.
    while stop.is_none() {
        let y_canvas = to_canvas((top + 40.0 + 0.5 * nozzle as f32).max(120.0)).max(8.0);
        let input = Input { x: W as f32 * 0.5, y: y_canvas, pour: true, width_px: nozzle, material: mat, ..Input::default() };
        r.live.tick(dt, input)?;
        t += 1;
        if t.is_multiple_of(hz / 10) {
            let p = r.live.read_particles_of()?;
            top = top_near(&p, mat, xc, nozzle as f32, s);
            floor = p.iter().filter(|q| q.1 == mat).map(|q| q.0[1] / s).fold(f32::MAX, f32::min).min(top);
            if let Ok(dir) = std::env::var("AFFINE") {
                let (u, v, w, e) = affine(&p, mat, s, floor + 0.25 * (top - floor), top - 30.0);
                let (bu, bv, bw, be) = affine(&p, mat, s, floor, floor + 0.25 * (top - floor));
                let _ = writeln!(fit, "{:.3},{:.1},{u:.3},{v:.3},{w:.4},{e:.4},{bu:.3},{bv:.3},{bw:.4},{be:.4}", t as f32 * dt, top - floor);
                if t.is_multiple_of(hz) {
                    std::fs::write(&dir, &fit).map_err(|e| e.to_string())?;
                }
            }
            if t.is_multiple_of(hz) {
                println!("pour {:5.2} s top {:6.1} px bands mean/p90 px/s{}", t as f32 * dt, top - floor, bands(&p, mat, s, floor, top));
                println!("     rows util/at_yield/div 1/s/p/W/|v| px/s/|corr| px/s{}", rows(&r.live, floor, top, s)?);
                still(&mut r.live, &format!("pour{:02}", t / hz))?;
            }
            if top - floor >= target_px || t as f32 * dt >= max_pour {
                stop = Some(t);
            }
        }
    }
    let pour_s = t as f32 * dt;
    let p = r.live.read_particles_of()?;
    // Tracked sets: the axis's top 20 px and its middle 20 px, within a quarter nozzle of the axis; the flank at mid
    // height, the outermost 10 px of the heap's width there.
    let ax: Vec<usize> = (0..p.len()).filter(|&i| p[i].1 == mat && (p[i].0[0] / s - xc).abs() < 0.25 * nozzle as f32).collect();
    let pick = |lo: f32, hi: f32| -> Vec<usize> { ax.iter().copied().filter(|&i| (lo..hi).contains(&(p[i].0[1] / s))).collect() };
    let mid = 0.5 * (top + floor);
    let top_ids = pick(top - 25.0, top - 5.0);
    let mid_ids = pick(mid - 10.0, mid + 10.0);
    let band: Vec<usize> = (0..p.len()).filter(|&i| p[i].1 == mat && ((p[i].0[1] / s) - mid).abs() < 10.0).collect();
    let right = band.iter().map(|&i| p[i].0[0] / s).fold(f32::MIN, f32::max);
    let flank_ids: Vec<usize> = band.iter().copied().filter(|&i| p[i].0[0] / s > right - 10.0).collect();
    let n_mat = p.iter().filter(|q| q.1 == mat).count();
    let base_ppx = packing(&p, mat, s, floor, floor + 0.15 * (top - floor));
    let all_ppx = packing(&p, mat, s, 0.0, f32::MAX);
    let mut series = String::from("t_s,top_x,top_y,mid_x,mid_y,flank_x,flank_y,top_px,asleep\n");
    let (mut ty, mut my, mut fx, mut tx) = (vec![], vec![], vec![], vec![]);
    let mut slept_at = None;
    let mut half_at = None;
    let mut asleep_share = 0.0;
    let ticks = (rest_s * hz as f32) as u32;
    let mut last_top = top;
    for k in 1..=ticks {
        r.live.tick(dt, Input { x: W as f32 * 0.5, y: 8.0, ..Input::default() })?;
        let p = r.live.read_particles_of()?;
        let (Some(tp), Some(md), Some(fl)) = (mean_of(&p, &top_ids, s), mean_of(&p, &mid_ids, s), mean_of(&p, &flank_ids, s)) else {
            return Err("tracked particles moved in the buffer".into());
        };
        ty.push(tp.1);
        tx.push(tp.0);
        my.push(md.1);
        fx.push(fl.0);
        if k.is_multiple_of(hz) {
            println!("rest {:5.2} s top {:6.1} px bands mean/p90 px/s{}", k as f32 * dt, last_top - floor, bands(&p, mat, s, floor, last_top));
            println!("     rows util/at_yield/div 1/s/p/W/|v| px/s/|corr| px/s{}", rows(&r.live, floor, last_top, s)?);
            still(&mut r.live, &format!("rest{:02}", k / hz))?;
        }
        if k.is_multiple_of(hz / 4) {
            last_top = top_near(&p, mat, xc, nozzle as f32, s);
            let asleep = r.live.read_asleep()?;
            let (mut n, mut z) = (0usize, 0usize);
            for (q, a) in p.iter().zip(&asleep) {
                if q.1 == mat {
                    n += 1;
                    z += usize::from(*a);
                }
            }
            asleep_share = z as f32 / n.max(1) as f32;
            if half_at.is_none() && asleep_share >= 0.5 {
                half_at = Some(k as f32 * dt);
            }
            if slept_at.is_none() && asleep_share >= 0.9 {
                slept_at = Some(k as f32 * dt);
            }
        }
        let _ = writeln!(series, "{:.4},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{last_top:.1},{asleep_share:.3}", k as f32 * dt, tp.0, tp.1, md.0, md.1, fl.0, fl.1);
    }
    if let Some(path) = csv {
        std::fs::write(&path, series).map_err(|e| e.to_string())?;
    }
    // Ringing about a 0.5 s drift: periods up to about a second show.
    let win = (hz / 4) as usize;
    let (ta, tper, trms) = ring(&ty, dt, win);
    let (txa, txper, _) = ring(&tx, dt, win);
    let (ma, mper, _) = ring(&my, dt, win);
    let (fa, fper, frms) = ring(&fx, dt, win);
    // The tracked top's fall from the first sample to the last, as a share of the height.
    let sag = 100.0 * (ty.first().copied().unwrap_or(0.0) - ty.last().copied().unwrap_or(0.0)) / (top - floor).max(1.0);
    // The creep after the first second (the last of the pour landing): px/s of the tracked top's and mid's fall and the
    // flank's spread.
    let from = (hz as usize).min(ty.len().saturating_sub(1));
    let span = ((ty.len() - 1 - from) as f32 * dt).max(dt);
    let rate = |v: &[f32]| (v[v.len() - 1] - v[from]).abs() / span;
    let (ct, cm, cf) = (rate(&ty), rate(&my), rate(&fx));
    if std::env::var("RESID").is_ok() {
        let it = [0, 2, 4, 8, 16, 32, 64, 128];
        let rr = r.live.matter.pressure_residuals(&it)?;
        println!("pressure residual by iterations: {}", it.iter().zip(&rr).map(|(i, x)| format!("{i}:{x:.2e}")).collect::<Vec<_>>().join(" "));
    }
    let slope = flank_angle(&r.live.read_particles_of()?, mat, s, floor);
    let prof = r.live.matter.profile()?;
    let ms: Vec<String> = prof.iter().map(|(n, m, _)| format!("{n} {m:.3}")).collect();
    println!(
        "tower {name} nozzle {nozzle} pour {pour_s:.2} s n {n_mat} top {:.2} m sag {sag:.2} % base_ppx {base_ppx:.3} all_ppx {all_ppx:.3} \
         ring top_y {ta:.3} px {tper:.3} s rms {trms:.3} top_x {txa:.3} px {txper:.3} s mid_y {ma:.3} px {mper:.3} s flank_x {fa:.3} px {fper:.3} s rms {frms:.3} \
         creep_px_s top {ct:.3} mid {cm:.3} flank {cf:.3} flank_deg {slope:.1} asleep50 {} asleep90 {} final_asleep {asleep_share:.3} tracked {}/{}/{}",
        (top - floor) * s,
        half_at.map_or("never".into(), |v| format!("{v:.2} s")),
        slept_at.map_or("never".into(), |v| format!("{v:.2} s")),
        top_ids.len(),
        mid_ids.len(),
        flank_ids.len()
    );
    println!("phases ms/substep: {}", ms.join(", "));
    Ok(())
}

/// Mean and 90th percentile speed (px/s) of the material in four height bands between floor and top, as text.
fn bands(p: &[([f32; 4], u16)], mat: u16, s: f32, floor: f32, top: f32) -> String {
    let mut b: [Vec<f32>; 4] = Default::default();
    for q in p.iter().filter(|q| q.1 == mat) {
        let f = (q.0[1] / s - floor) / (top - floor).max(1.0);
        if (0.0..1.0).contains(&f) {
            b[(f * 4.0) as usize].push(q.0[2].hypot(q.0[3]) / s);
        }
    }
    let mut o = String::new();
    for v in &mut b {
        v.sort_by(f32::total_cmp);
        let mean = v.iter().sum::<f32>() / v.len().max(1) as f32;
        let p90 = v.get(v.len() * 9 / 10).copied().unwrap_or(0.0);
        let _ = write!(o, " {mean:5.1}/{p90:5.1}");
    }
    o
}

/// One grain cell's reading: yield share, divergence 1/s, projected pressure and weight above kPa, speed and
/// correction px/s.
type Row = (f32, f32, f32, f32, f32, f32);

/// The friction rows by height band (pixel-game-4#230 diagnosis): over the grain cells in each quarter of the heap,
/// the median of |stress| over the Mohr-Coulomb radius (1 is at yield) and the median strain rate, 1/s.
fn rows(live: &Live, floor: f32, top: f32, s: f32) -> Result<String, String> {
    let m = &live.matter;
    let (nx, ny) = m.cells;
    let (nc, nn, nf) = (nx * ny, (nx + 1) * (ny + 1), (nx + 1) * ny + nx * (ny + 1));
    let [_, fr, acc, vel] = m.friction_rows()?;
    let kind = m.kinds()?;
    let h = 2.0 * s;
    let dt = acc[(nc + nn) as usize];
    let q = dt / h;
    let law_at = (3 * nc + nn + nf) as usize;
    let nu = ((nx + 1) * ny) as usize;
    let corr = m.correction_faces()?;
    let mut b: [Vec<Row>; 4] = Default::default();
    for j in 1..ny - 1 {
        for i in 1..nx - 1 {
            let c = (j * nx + i) as usize;
            let bound = fr[(2 * nc) as usize + c];
            if kind[c] != 1 || bound <= 0.0 {
                continue;
            }
            let ypx = m.origin_px.1 as f32 + (j as f32 + 0.5) * 2.0;
            let f = (ypx - floor) / (top - floor).max(1.0);
            if !(0.0..1.0).contains(&f) {
                continue;
            }
            let k = (nc + j * (nx + 1) + i) as usize;
            let sv = acc[c] / q;
            let tau = 0.25 * (acc[k] + acc[k + 1] + acc[k + nx as usize + 1] + acc[k + nx as usize + 2]) / q;
            let l = &fr[law_at + 4 * c..law_at + 4 * c + 4];
            let sm = l[2].max(l[3] - sv);
            let radius = (l[0] * sm + l[1]).max(1e-3);
            let fu = (j * (nx + 1) + i) as usize;
            let fv = nu + c;
            let w = nx as usize;
            let cu = 0.5 * (corr[fu] + corr[fu + 1]);
            let cv = 0.5 * (corr[fv] + corr[fv + w]);
            let vu = 0.5 * (vel[fu] + vel[fu + 1]);
            let vv = 0.5 * (vel[fv] + vel[fv + w]);
            let div = ((vel[fu + 1] - vel[fu]) + (vel[fv + w] - vel[fv])) / h;
            b[(f * 4.0) as usize].push((sv.hypot(tau) / radius, div, l[2] / 1000.0, l[3] / 1000.0, vu.hypot(vv) / s, cu.hypot(cv) / s));
        }
    }
    let mut o = String::new();
    for v in &mut b {
        let n = v.len();
        if n == 0 {
            o.push_str(" -");
            continue;
        }
        let med = |k: fn(&Row) -> f32| {
            let mut x: Vec<f32> = v.iter().map(k).collect();
            x.sort_by(f32::total_cmp);
            x[n / 2]
        };
        let at = v.iter().filter(|x| x.0 > 0.95).count() as f32 / n as f32;
        let _ = write!(
            o,
            " {:.2}/{:.0}%/div{:.3}/p{:.1}k/W{:.1}k/v{:.2}/c{:.2}",
            med(|x| x.0),
            100.0 * at,
            med(|x| x.1),
            med(|x| x.2),
            med(|x| x.3),
            med(|x| x.4),
            med(|x| x.5)
        );
    }
    Ok(o)
}

/// The affine fit v = v0 + G (x - x0) to the material's particles between heights lo and hi (px), in px and px/s:
/// the mean velocity, the spin (G21 - G12) / 2 and the strain rate's size, |sym G| (Frobenius), both 1/s.
fn affine(p: &[([f32; 4], u16)], mat: u16, s: f32, lo: f32, hi: f32) -> (f32, f32, f32, f32) {
    let q: Vec<[f64; 4]> = p
        .iter()
        .filter(|q| q.1 == mat && (lo..hi).contains(&(q.0[1] / s)))
        .map(|q| q.0.map(|v| f64::from(v / s)))
        .collect();
    let n = q.len().max(1) as f64;
    let m = q.iter().fold([0.0; 4], |a, v| [a[0] + v[0] / n, a[1] + v[1] / n, a[2] + v[2] / n, a[3] + v[3] / n]);
    let (mut sxx, mut sxy, mut syy) = (0.0, 0.0, 0.0);
    let (mut ux, mut uy, mut vx, mut vy) = (0.0, 0.0, 0.0, 0.0);
    for v in &q {
        let (dx, dy, du, dv) = (v[0] - m[0], v[1] - m[1], v[2] - m[2], v[3] - m[3]);
        sxx += dx * dx;
        sxy += dx * dy;
        syy += dy * dy;
        ux += du * dx;
        uy += du * dy;
        vx += dv * dx;
        vy += dv * dy;
    }
    let det = sxx * syy - sxy * sxy;
    if det.abs() < 1e-9 {
        return (m[2] as f32, m[3] as f32, 0.0, 0.0);
    }
    // G = C S^-1, C = [[ux, uy], [vx, vy]], S = [[sxx, sxy], [sxy, syy]].
    let (i00, i01, i11) = (syy / det, -sxy / det, sxx / det);
    let g = [ux * i00 + uy * i01, ux * i01 + uy * i11, vx * i00 + vy * i01, vx * i01 + vy * i11];
    let spin = 0.5 * (g[2] - g[1]);
    let sym = (g[0] * g[0] + g[3] * g[3] + 0.5 * (g[1] + g[2]).powi(2)).sqrt();
    (m[2] as f32, m[3] as f32, spin as f32, sym as f32)
}

/// Particles per occupied pixel between heights lo and hi (px).
fn packing(p: &[([f32; 4], u16)], mat: u16, s: f32, lo: f32, hi: f32) -> f32 {
    let mut occ = std::collections::HashMap::new();
    let mut n = 0u32;
    for q in p.iter().filter(|q| q.1 == mat) {
        let y = q.0[1] / s;
        if y >= lo && y < hi {
            *occ.entry(((q.0[0] / s) as i32, y as i32)).or_insert(0u32) += 1;
            n += 1;
        }
    }
    n as f32 / occ.len().max(1) as f32
}

fn fall(a: &[String]) -> Result<(), String> {
    let name = a.get(2).map_or("ice", String::as_str);
    let mut r = setup(name)?;
    let (s, hz, mat) = (r.s, r.hz, r.mat);
    let dt = 1.0 / hz as f32;
    let pour = (0.2 * hz as f32) as u32;
    for _ in 0..pour {
        r.live.tick(dt, Input { x: W as f32 * 0.5, y: 40.0, pour: true, width_px: 32, material: mat, ..Input::default() })?;
    }
    let (mut ts, mut ys) = (vec![], vec![]);
    for k in 1..(3 * hz) {
        r.live.tick(dt, Input { x: W as f32 * 0.5, y: 8.0, ..Input::default() })?;
        let p = r.live.read_particles_of()?;
        let ids: Vec<f32> = p.iter().filter(|q| q.1 == mat).map(|q| q.0[1] / s).collect();
        let lowest = ids.iter().copied().fold(f32::MAX, f32::min);
        if lowest < 60.0 {
            break;
        }
        ts.push(k as f32 * dt);
        ys.push(ids.iter().sum::<f32>() / ids.len().max(1) as f32 * s);
    }
    // y = a + b t + c t^2 by least squares, g = -2c.
    let n = ts.len() as f64;
    let (mut m, mut v) = ([[0f64; 3]; 3], [0f64; 3]);
    for (&t, &y) in ts.iter().zip(&ys) {
        let b = [1.0, f64::from(t), f64::from(t * t)];
        for i in 0..3 {
            v[i] += b[i] * f64::from(y);
            for j in 0..3 {
                m[i][j] += b[i] * b[j];
            }
        }
    }
    let c = solve3(m, v).ok_or("singular fit")?;
    let g = -2.0 * c[2];
    println!("fall {name} samples {n} accel {g:.4} m/s2 against 9.81: {:+.2} %", 100.0 * (g / 9.81 - 1.0));
    Ok(())
}

fn solve3(mut m: [[f64; 3]; 3], mut v: [f64; 3]) -> Option<[f64; 3]> {
    for c in 0..3 {
        let p = (c..3).max_by(|&a, &b| m[a][c].abs().total_cmp(&m[b][c].abs()))?;
        m.swap(c, p);
        v.swap(c, p);
        if m[c][c].abs() < 1e-12 {
            return None;
        }
        for r in 0..3 {
            if r != c {
                let f = m[r][c] / m[c][c];
                let pivot = m[c];
                for (x, p) in m[r].iter_mut().zip(pivot) {
                    *x -= f * p;
                }
                v[r] -= f * v[c];
            }
        }
    }
    Some([v[0] / m[0][0], v[1] / m[1][1], v[2] / m[2][2]])
}

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().collect();
    match a.get(1).map(String::as_str) {
        Some("tower") => tower(&a),
        Some("fall") => fall(&a),
        _ => Err("usage: solid tower <material> <nozzle_px> <target_m> <max_pour_s> <rest_s> [csv] | solid fall <material>".into()),
    }
}
