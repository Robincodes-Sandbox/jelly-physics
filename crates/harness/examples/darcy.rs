//! `cargo run --release -p jp-harness --features gpu --example darcy [case ...]`: liquid through a dry sand bed on the
//! live GPU path at the sandbox's 1.5 cm, against Darcy (pixel-game-4#182). Cases `<liquid>-<dir>-<head px>`, liquid
//! `water` or `lava`, dir `down` (a pond on a 40 px bed in a 120 px column) or `side` (a reservoir feeding a 30 px bed
//! under a lid through a grate that holds the sand back). Sand settles for 1 s, the liquid is placed, then 30 s.
//! Every tick to `target/darcy/<case>.csv`: liquid in the bed's pores (liquid particles in sand-majority 2 px bins
//! inside the bed), that as a depth F of liquid through the face, the front's reach, sand out of the bed, particle
//! counts for mass, the fastest liquid. At the end, F against Green-Ampt with no suction for the case's head and
//! k rho g / mu (porosity 0.4, Carsel and Parrish's sand class), and stills to `~/Movies/jelly-darcy/`. Non-zero when
//! a particle count changes or the measured flux is over the bound `DARCY_BOUND` times Green-Ampt's (default: report
//! only).
use jp_gpu::{Input, Live};
use jp_harness::media;
use jp_harness::run::{commands_at, new_sim};
use jp_harness::scenes::SceneId;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

/// The bed: 40 px deep going down, 30 px tall going sideways, and the run after the liquid lands.
const BED_DOWN_PX: i32 = 40;
const BED_SIDE_PX: i32 = 30;
const SETTLE_S: f32 = 1.0;
const RUN_S: f32 = 30.0;
const ROCK: Option<[u8; 3]> = Some([96, 92, 86]);
/// The game harness's runaway stop, m/s; diagnostics must stop before submitting another unsafe tick.
const VMAX_STOP_M_S: f32 = 50.0;
/// Quartz particle density, kg/m3 (USACE HEC-RAS sediment properties); only the optional grain-size experiment.
const QUARTZ_DENSITY_KG_M3: f32 = 2650.0;

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    /// A pond placed at rest on the bed, `head` px deep.
    Down,
    /// A reservoir `head` px over the bed's top feeding it sideways through a grate.
    Side,
    /// Poured onto the bed from 60 px above it for `head` seconds, the bed on the tank's floor.
    Pour,
    /// The same, the bed on a shelf with a 4 px hole in its middle.
    Hole,
    /// Robin's 5 Nov pile: a free heap 50 px high on a shelf with a 4 px hole under its summit, the tap (8 px wide, a
    /// row a tick) held 40 px over the summit for `head` seconds.
    Pile,
    /// Robin's 5 Nov lava: a pool `head` px deep with a heap 60 px high placed over it.
    Under,
}

struct Case {
    name: String,
    liquid: String,
    mode: Mode,
    head: i32,
}

/// The pour's rate, rows a second, 40 px wide. `pour_rows` spawns whole rows each tick and drops the fraction, so the
/// harness pours one row on every (tick rate / this)th tick.
const POUR_ROWS_PER_S: u32 = 20;
const POUR_W: i32 = 40;

/// Green-Ampt: the depth F infiltrated by t under a ponded head H plus the wetting-front suction (H + psi_f) into a
/// dry bed of porosity n, K t = F - H n ln(1 + F / (H n)), solved for F by bisection (60 halvings of a bracket that
/// holds it). The pond's fall as it soaks in is left out: the head is the one placed.
fn green_ampt(k_m_s: f64, head_m: f64, porosity: f64, t_s: f64) -> f64 {
    let hn = head_m * porosity;
    let f = |x: f64| x - hn * (x / hn).ln_1p() - k_m_s * t_s;
    let (mut lo, mut hi) = (0.0, k_m_s * t_s + (2.0 * k_m_s * hn * t_s).sqrt() + 1e-12);
    for _ in 0..60 {
        let mid = 0.5 * (lo + hi);
        if f(mid) > 0.0 { hi = mid } else { lo = mid }
    }
    0.5 * (lo + hi)
}

fn wall(live: &mut Live, x0: i32, y0: i32, x1: i32, y1: i32) {
    let (w, h) = ((x1 - x0) as usize, (y1 - y0) as usize);
    live.set_ground(x0, y0, w, h, &vec![ROCK; w * h]);
}

/// A heap of `mat`, `half` px either side of `cx` at its base on row `y0`, `height` rows high.
fn heap(live: &mut Live, cx: i32, y0: i32, half: i32, height: i32, mat: u16) {
    for r in 0..height {
        let hw = (half - r * half / height).max(1);
        live.place(cx - hw, y0 + r, cx + hw, y0 + r + 1, mat);
    }
}

fn run(c: &Case) -> Result<bool, String> {
    let (mut sim, sc) = new_sim(SceneId::Sandbox, 0.015)?;
    if let Ok(diameter) = std::env::var("DARCY_GRAIN_M") {
        let diameter: f32 = diameter.parse().map_err(|_| "DARCY_GRAIN_M must be metres")?;
        let data = jp_materials::MATERIALS_TOML
            .replace("name = \"sand\"\n", &format!("name = \"sand\"\ngrain_diameter_m = {diameter:?}\nparticle_density_kg_m3 = {QUARTZ_DENSITY_KG_M3:?}\n"));
        sim.table = jp_materials::Table::parse(&data).map_err(|e| e.to_string())?;
    }
    // DARCY_DRY: no row holds pore water, stage 0 as it was, for before-and-after.
    if std::env::var_os("DARCY_DRY").is_some() {
        let data: String = jp_materials::MATERIALS_TOML.lines().filter(|l| !l.starts_with("pore = ")).map(|l| format!("{l}\n")).collect();
        sim.table = jp_materials::Table::parse(&data).map_err(|e| e.to_string())?;
    }
    let sand = sim.table.id("sand").ok_or("no sand")?;
    let liq = sim.table.id(&c.liquid).ok_or("no such liquid")?;
    let basalt = sim.table.id("basalt").map(|m| m.0);
    let (sm, lm) = (sim.table.get(sand).ok_or("sand row")?, sim.table.get(liq).ok_or("liquid row")?);
    let k_m2 = f64::from(sm.permeability_m2);
    let rho = f64::from(lm.density_kg_m3);
    let mu = f64::from(lm.viscosity_pa_s);
    // The pores (pixel-game-4#160 stage 1): water held in the grains' state words, in pixels of liquid.
    let pores = sm.pore.filter(|_| c.liquid == "water");
    let (porosity, suction_m) = pores.map_or((0.4, 0.0), |p| (f64::from(p.porosity), f64::from(p.suction_m)));
    sim.advance_with(&commands_at(&sc, 0), |_, _, _, _| Ok::<_, String>(Default::default()))?;
    let (w, h) = (1225u32, 672u32);
    let mut live = Live::headless(w, h, &sim.world, &sim.table, &sim.settings, 400_000)?;
    live.dry_start();
    live.show(&jp_harness::look::gpu_look(&sim, sc.view));
    let s = sim.settings.pixel_size_m;
    let hz = sim.settings.tick_hz;
    let dt = 1.0 / hz as f32;
    let floor = 4;
    // The bed's box in pixels, the face the liquid comes through, and where the liquid goes.
    let (bx0, by0, bx1, by1, face_m, liquid_rect);
    let side = c.mode == Mode::Side;
    let shelf = if matches!(c.mode, Mode::Hole | Mode::Pile) { 24 } else { 0 };
    let pour_s = if matches!(c.mode, Mode::Pour | Mode::Hole | Mode::Pile) { c.head as f32 } else { 0.0 };
    let mut tap = None;
    let wall_top = floor + shelf + BED_DOWN_PX + 100;
    if side {
        (bx0, by0, bx1, by1) = (104, floor, 304, floor + BED_SIDE_PX);
        wall(&mut live, 104, by1, 308, by1 + 4);
        wall(&mut live, 304, floor, 308, by1);
        wall(&mut live, 40, floor, 44, floor + BED_SIDE_PX + c.head + 20);
        // The reservoir's right side above the lid, so its head bears only on the bed's face.
        wall(&mut live, 100, by1, 104, floor + BED_SIDE_PX + c.head + 20);
        // The grate: a cell of rock every other cell up the bed's left face.
        for y in (floor..by1).step_by(4) {
            wall(&mut live, 100, y, 104, y + 2);
        }
        face_m = f64::from(BED_SIDE_PX) * f64::from(s);
        liquid_rect = (44, floor, 100, floor + BED_SIDE_PX + c.head);
    } else if c.mode == Mode::Pile {
        (bx0, by0, bx1, by1) = (128, floor + shelf, 288, floor + shelf + 50);
        wall(&mut live, 60, by0 - 4, 206, by0);
        wall(&mut live, 210, by0 - 4, 356, by0);
        heap(&mut live, 208, by0, 80, 50, sand.0);
        tap = Some(jp_gpu::Rows {
            x: 204,
            y: by1 + std::env::var("DARCY_DROP").ok().and_then(|v| v.parse().ok()).unwrap_or(40),
            width: 8,
            rows_per_s: 1.5 * hz as f32,
        });
        face_m = 0.0;
        liquid_rect = (0, 0, 0, 0);
    } else if c.mode == Mode::Under {
        (bx0, by0, bx1, by1) = (108, floor + c.head, 308, floor + c.head + 60);
        heap(&mut live, 208, by0, 100, 60, sand.0);
        face_m = f64::from(bx1 - bx0) * f64::from(s);
        liquid_rect = (148, floor, 268, floor + c.head);
    } else {
        (bx0, by0, bx1, by1) = (104, floor + shelf, 224, floor + shelf + BED_DOWN_PX);
        wall(&mut live, 100, floor, 104, wall_top);
        wall(&mut live, 224, floor, 228, wall_top);
        if shelf > 0 {
            wall(&mut live, 104, by0 - 4, 162, by0);
            wall(&mut live, 166, by0 - 4, 224, by0);
        }
        face_m = f64::from(bx1 - bx0) * f64::from(s);
        liquid_rect = if c.mode == Mode::Down { (bx0, by1, bx1, by1 + c.head) } else { (0, 0, 0, 0) };
    }
    if !matches!(c.mode, Mode::Pile | Mode::Under) {
        live.place(bx0, by0, bx1, by1, sand.0);
    }
    let face_m = if c.mode == Mode::Pile { f64::from(bx1 - bx0) * f64::from(s) } else { face_m };
    if c.mode == Mode::Under {
        live.place(liquid_rect.0, liquid_rect.1, liquid_rect.2, liquid_rect.3, liq.0);
    }
    let idle = Input { x: 0.0, y: 0.0, pour: false, push: false, width_px: 0, rows: None, material: 0, aim_rad: 0.0, pressure_pa: 0.0 };
    for _ in 0..(SETTLE_S * hz as f32) as u32 {
        live.tick(dt, idle)?;
    }
    if liquid_rect.2 > liquid_rect.0 && c.mode != Mode::Under {
        live.place(liquid_rect.0, liquid_rect.1, liquid_rect.2, liquid_rect.3, liq.0);
    }
    let rows = tap.unwrap_or(jp_gpu::Rows { x: (bx0 + bx1 - POUR_W) / 2, y: by1 + 60, width: POUR_W, rows_per_s: 1.5 * hz as f32 });
    let pouring = Input { pour: true, rows: Some(rows), material: liq.0, ..idle };
    let out = Path::new("target/darcy");
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let movies = std::env::var_os("DARCY_STILLS")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| Path::new(&std::env::var("HOME").expect("HOME for stills")).join("Movies/jelly-darcy"));
    std::fs::create_dir_all(&movies).map_err(|e| e.to_string())?;
    let mut csv =
        String::from("t_s,liquid_n,sand_n,basalt_n,pore_n,held_px,bed_held_px,wet_theta,f_m,front_px,sand_out_n,liquid_out_n,liquid_vmax_m_s,substeps\n");
    let ticks = (RUN_S * hz as f32) as u32;
    let (mut n0, mut f_end, mut mass_ok, mut front_end, mut out_end) = (None, 0.0, true, 0, 0);
    let mut units0: Option<u64> = None;
    // The particle counts are judged from 2 s after the last liquid joins: placing and pouring take ticks.
    let judged = ((pour_s + 2.0) * hz as f32) as u32;
    for k in 1..=ticks {
        let t = k as f32 * dt;
        let every = if tap.is_some() { 1 } else { (hz / POUR_ROWS_PER_S).max(1) };
        let pour_now = t <= pour_s && k % every == 0;
        live.tick(dt, if pour_now { pouring } else { idle })?;
        let q = live.read_particles_of()?;
        let st = live.read_heat()?;
        if live.substeps >= sim.settings.matter.max_substeps || q.iter().any(|(p, _)| p.iter().any(|v| !v.is_finite()) || p[2].hypot(p[3]) > VMAX_STOP_M_S) {
            return Err(format!("{}: runaway or substep guard at {t}s", c.name));
        }
        // 2 px bins: sand and liquid mass, the reference's pixel as 1.
        let mut bins: BTreeMap<(i32, i32), (f64, f64)> = BTreeMap::new();
        let (mut nl, mut ns, mut nb, mut out_n, mut lout, mut vmax) = (0u32, 0u32, 0u32, 0u32, 0u32, 0f32);
        for &([x, y, vx, vy], m) in &q {
            let (px, py) = ((x / s).floor() as i32, (y / s).floor() as i32);
            let e = bins.entry((px.div_euclid(2), py.div_euclid(2))).or_default();
            if m == sand.0 {
                ns += 1;
                e.0 += 1.6;
                // Over a shelf, the sand through its hole; else the sand out of the bed's box.
                let gone = if shelf > 0 { py < by0 - 4 } else { px < bx0 || px >= bx1 || py >= by1 + 2 || py < by0 };
                if gone {
                    out_n += 1;
                }
            } else if m == liq.0 {
                nl += 1;
                e.1 += rho / 1000.0;
                if py < by0 - shelf.min(1) * 4 {
                    lout += 1;
                }
                vmax = vmax.max(vx.hypot(vy));
            } else if Some(m) == basalt {
                nb += 1;
            }
        }
        // Held water: all of it, the bed's, its units for the balance, and the mean theta of the wetted grains with
        // the deepest wetted pixel as the front.
        let (mut held, mut bed_held, mut units, mut wet, mut wet_n) = (0f64, 0f64, 0u64, 0f64, 0u32);
        let (mut pore, mut front) = (0u32, 0i32);
        for (&([x, y, _, _], m), &(_, w)) in q.iter().zip(&st) {
            let th = f64::from(jp_gpu::pore::theta(w));
            if m != sand.0 || th == 0.0 {
                continue;
            }
            let (px, py) = ((x / s).floor() as i32, (y / s).floor() as i32);
            units += u64::from(w & 0x00ff_ffff);
            held += th;
            if px >= bx0 && px < bx1 && py >= by0 && py < by1 + 2 {
                bed_held += th;
                if th > 0.02 {
                    (wet, wet_n) = (wet + th, wet_n + 1);
                    front = front.max(match c.mode {
                        Mode::Side => px - bx0 + 1,
                        Mode::Under => py - by0 + 1,
                        _ => by1 - py,
                    });
                }
            }
        }
        let wet_theta = wet / f64::from(wet_n.max(1));
        for &([x, y, _, _], m) in &q {
            if m != liq.0 {
                continue;
            }
            let (px, py) = ((x / s).floor() as i32, (y / s).floor() as i32);
            let (sm, lm) = bins[&(px.div_euclid(2), py.div_euclid(2))];
            if px >= bx0 && px < bx1 && py >= by0 && py < by1 && sm > lm {
                pore += 1;
                front = front.max(match c.mode {
                    Mode::Side => px - bx0 + 1,
                    Mode::Under => py - by0 + 1,
                    _ => by1 - py,
                });
            }
        }
        let f = (f64::from(pore) + bed_held) * f64::from(s * s) / face_m;
        let counts = (nl, ns + nb);
        let all = u64::from(nl) * (1 << 23) + units;
        match units0 {
            None if k >= judged => units0 = Some(all),
            Some(u0) if pores.is_some() && u0 != all && shelf == 0 => mass_ok = false,
            _ => {}
        }
        match n0 {
            None if k >= judged => n0 = Some(counts),
            None => {}
            Some(c0) if (pores.is_some() && c0.1 != counts.1) || (pores.is_none() && c0 != counts && (c.liquid != "lava" || c0.0 + c0.1 != nl + ns + nb)) => {
                mass_ok = false
            }
            _ => {}
        }
        let _ = writeln!(csv, "{t:.4},{nl},{ns},{nb},{pore},{held:.4},{bed_held:.4},{wet_theta:.4},{f:.6e},{front},{out_n},{lout},{vmax:.4},{}", live.substeps);
        (f_end, front_end, out_end) = (f, front, lout);
        if k == hz || k == 10 * hz || k == ticks {
            let (cw, ch, rgba) = live.capture()?;
            let still = movies.join(format!("{}-{}s.png", c.name, k / hz));
            media::png(&still, &jp_render::Image { w: cw as usize, h: ch as usize, rgba }, 1)?;
        }
        if k % hz == 0 && std::env::var_os("DARCY_PROBE").is_some() {
            let cells = live.matter.pore_cells()?;
            let (nx, _) = live.matter.cells;
            let (ox, oy) = live.matter.origin_px;
            let mut rows = String::from("x_px,y_px,mass_ref,grain_mass_ref,pore,pressure_eff_pa,weight_pa\n");
            for (c, p) in cells.iter().enumerate() {
                let (x, y) = (ox + 2 * (c as i32 % nx as i32), oy + 2 * (c as i32 / nx as i32));
                if x < bx0 || x >= bx1 || y < by0 || y >= by1 || p.grain_mass_ref == 0.0 {
                    continue;
                }
                let _ = writeln!(
                    rows,
                    "{x},{y},{},{},{},{},{}",
                    p.mass_ref,
                    p.grain_mass_ref,
                    u8::from(p.inverse_permeability_m2 > 0.0),
                    p.effective_pressure_pa,
                    p.grain_weight_pa
                );
            }
            std::fs::write(out.join(format!("{}-cells-{}s.csv", c.name, k / hz)), rows).map_err(|e| e.to_string())?;
        }
    }
    std::fs::write(out.join(format!("{}.csv", c.name)), csv).map_err(|e| e.to_string())?;
    let kd = k_m2 * rho * 9.81 / mu;
    // The head over the face: the pond's depth going down, the reservoir's mean head over the bed's face sideways, and
    // for a pour the depth all of it would stand at over the bed, the most it could press with.
    let head_m = f64::from(s)
        * match c.mode {
            Mode::Side => f64::from(c.head) + 0.5 * f64::from(BED_SIDE_PX),
            Mode::Down => f64::from(c.head),
            Mode::Under => f64::from(c.head),
            Mode::Pour | Mode::Hole | Mode::Pile => f64::from(n0.map_or(0, |n: (u32, u32)| n.0)) / f64::from(bx1 - bx0),
        };
    let ga = green_ampt(kd, head_m + suction_m, porosity, f64::from(RUN_S));
    let ratio = f_end / ga.max(1e-30);
    println!(
        "{:16} K {kd:9.3e} m/s  F {f_end:9.3e} m  Green-Ampt F {ga:9.3e} m  ratio {ratio:9.3e}  mean flux {:9.3e} m/s  front {front_end:3} px  out {out_end:5}  mass {}",
        c.name,
        f_end / f64::from(RUN_S),
        if mass_ok { "exact" } else { "CHANGED" }
    );
    let bound: Option<f64> = std::env::var("DARCY_BOUND").ok().and_then(|v| v.parse().ok());
    // One particle through the face is the resolution: the bound never asks for less than that.
    let floor_f = f64::from(s * s) / face_m;
    Ok(mass_ok && n0.is_some() && bound.is_none_or(|b| f_end <= (b * ga).max(floor_f)))
}

fn main() -> Result<(), String> {
    let mut names: Vec<String> = std::env::args().skip(1).collect();
    if names.is_empty() {
        names = [
            "water-pour-4",
            "water-pour-8",
            "water-hole-4",
            "water-side-20",
            "water-side-80",
            "water-down-20",
            "lava-pour-4",
            "lava-hole-4",
            "lava-side-20",
            "water-pile-4",
            "lava-under-12",
        ]
        .map(String::from)
        .to_vec();
    }
    let mut ok = true;
    for n in names {
        let p: Vec<&str> = n.split('-').collect();
        let [liquid, dir, head] = p[..] else { return Err(format!("case {n}: <liquid>-<down|side|pour|hole|pile|under>-<head px or pour s>")) };
        let head = head.parse().map_err(|_| format!("case {n}: head"))?;
        let mode = match dir {
            "down" => Mode::Down,
            "side" => Mode::Side,
            "pour" => Mode::Pour,
            "hole" => Mode::Hole,
            "pile" => Mode::Pile,
            "under" => Mode::Under,
            _ => return Err(format!("case {n}: down, side, pour, hole, pile or under")),
        };
        ok &= run(&Case { name: n.clone(), liquid: liquid.into(), mode, head })?;
    }
    if ok { Ok(()) } else { Err("a case broke mass or the flux bound".into()) }
}
