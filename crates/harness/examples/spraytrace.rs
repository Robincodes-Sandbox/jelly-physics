//! Where a rebound's speed goes (#179): `spraytrace material step [warm_ticks] [trace_ticks] [drop_m]`.
//! Same canvas and nozzle as spraymeasure. After the warm-up every substep is read back; a parcel the closure picks
//! (IMPACT newly set) is tagged and followed for ten ticks: its speed and flags each substep, its rise in pixels.
//! Incident jet parcels that reach the bed and lose speed without being picked are counted as left to MPM.
use jp_gpu::{Input, Live, TracePart};
use jp_harness::run::{commands_at, new_sim};
use jp_harness::scenes::{SceneId, WALL};

const CANVAS: (u32, u32) = (1225, 672);
const WIDTH: u32 = 8;
const JET: u32 = 1;
const IMPACT: u32 = 4;
const LOOSE: u32 = 16;
/// granular_contact.wgsl SPRAY_FROUDE_MIN and SPRAY_EJECT_SPEED.
const FROUDE_MIN: f32 = 20.0;
const EJECT_SPEED: f32 = 0.2;
const FOLLOW_TICKS: u32 = 10;

#[derive(Clone, Default)]
struct Track {
    k: usize,
    m: u32,
    incident: bool,
    nominal: f32,
    y0: f32,
    top: f32,
    loose0: bool,
    /// Speed after the tagged substep, after one tick of substeps, after five ticks.
    s0: f32,
    s_tick: Option<f32>,
    s_five: Option<f32>,
    /// Substeps taken since the tag, and ticks.
    sub: u32,
    ticks: u32,
    /// Why it stopped flying: 0 still loose, 1 never loose, 2 landed in matter (fast), 3 came to rest on solid.
    end: u8,
    end_sub: u32,
    lost: bool,
    done: bool,
    x: [f32; 2],
}

/// A row of the loss table: its label and which tracks it holds.
type Group = fn(&Track) -> bool;

fn speed(p: &TracePart) -> f32 {
    p.v[0].hypot(p.v[1])
}

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().collect();
    let name = a.get(1).map(String::as_str).unwrap_or("gravel");
    let step: f32 = a.get(2).and_then(|v| v.parse().ok()).unwrap_or(6.0);
    let warm: u32 = a.get(3).and_then(|v| v.parse().ok()).unwrap_or(150);
    let traced: u32 = a.get(4).and_then(|v| v.parse().ok()).unwrap_or(25);
    let drop_m: f32 = a.get(5).and_then(|v| v.parse().ok()).unwrap_or(3.0);
    let (mut sim, sc) = new_sim(SceneId::Sandbox, 0.015)?;
    let m = sim.table.id(name).ok_or("no such material")?;
    let d = sim.table.get(m).map(|p| p.median_grain_m).unwrap_or(0.0);
    let e = sim.table.get(m).map(|p| p.restitution).unwrap_or(0.0);
    sim.advance_with(&commands_at(&sc, 0), |_, _, _, _| Ok::<_, String>(Default::default()))?;
    let look = jp_harness::look::gpu_look(&sim, sc.view);
    let mut live = Live::headless(CANVAS.0, CANVAS.1, &sim.world, &sim.table, &sim.settings, 400_000)?;
    live.show(&look);
    let dt = 1.0 / sim.settings.tick_hz as f32;
    let s = sim.settings.pixel_size_m;
    let g = 9.81f32;
    let floor_m = WALL as f32 * s;
    let nozzle = [0.5 * look.w as f32 * s, floor_m + drop_m];
    let scale = (CANVAS.0 as f32 / look.w as f32).min(CANVAS.1 as f32 / look.h as f32);
    let off = [0.5 * (CANVAS.0 as f32 - look.w as f32 * scale), 0.5 * (CANVAS.1 as f32 - look.h as f32 * scale)];
    let [lo, hi] = live.hose_range(dt, WIDTH);
    let pressure_pa = lo * (hi / lo).powf(step / 23.0);
    let exit = live.hose_speed(pressure_pa, m.0, dt, WIDTH);
    let input = Input {
        x: off[0] + (nozzle[0] / s - look.x0 as f32) * scale,
        y: off[1] + (look.h as f32 + look.y0 as f32 - nozzle[1] / s) * scale,
        pour: true,
        width_px: WIDTH,
        material: m.0,
        pressure_pa,
        ..Input::default()
    };
    let froude2 = FROUDE_MIN * FROUDE_MIN * g * d;
    let mut tracks: Vec<Track> = Vec::new();
    let mut prev: Vec<TracePart> = Vec::new();
    // Incident-grade jet parcels that reached the bed: picked by the closure, or slowed by MPM without a pick.
    let (mut arrivals, mut picked_incidents, mut absorbed) = (0u64, 0u64, 0u64);
    let mut substeps_seen = 0u64;
    for t in 0..warm + traced + FOLLOW_TICKS {
        let tracing = t >= warm;
        if tracing && live.matter.trace.is_none() {
            live.matter.trace = Some(Vec::new());
        }
        live.tick(dt, input)?;
        live.wait()?;
        let Some(snaps) = live.matter.trace.as_mut().map(std::mem::take) else { continue };
        let n = snaps.len() as u32;
        let tagging = t < warm + traced;
        for (i, now) in snaps.iter().enumerate() {
            substeps_seen += 1;
            let dts = dt / n.max(1) as f32;
            // Follow the tracks: same slot, same material word, a plausible move; else the leavers moved it.
            for tr in tracks.iter_mut().filter(|tr| !tr.done && !tr.lost) {
                let ok = now.get(tr.k).is_some_and(|p| p.m == tr.m && (p.x[0] - tr.x[0]).hypot(p.x[1] - tr.x[1]) < 30.0 * dts + 4.0 * s);
                if !ok {
                    tr.lost = true;
                    continue;
                }
                let p = &now[tr.k];
                tr.sub += 1;
                tr.x = p.x;
                tr.top = tr.top.max(p.x[1]);
                if i as u32 + 1 == n {
                    tr.ticks += 1;
                }
                if tr.sub == n {
                    tr.s_tick = Some(speed(p));
                }
                if tr.ticks == 5 && i as u32 + 1 == n {
                    tr.s_five = Some(speed(p));
                }
                if tr.end == 0 && p.r & LOOSE == 0 {
                    tr.end = if speed(p) * speed(p) < g * s { 3 } else { 2 };
                    tr.end_sub = tr.sub;
                }
                if tr.ticks >= FOLLOW_TICKS {
                    tr.done = true;
                }
            }
            if !prev.is_empty() {
                // Arrivals: a jet parcel at incident speed going down last substep that this substep is no longer.
                let incident_m = |p: &TracePart| p.b == 0 && p.r & JET != 0 && p.v[1] < 0.0 && p.v[0] * p.v[0] + p.v[1] * p.v[1] > froude2;
                let mut fresh: Vec<(usize, f32, bool)> = Vec::new();
                for (k, p) in now.iter().enumerate().take(prev.len()) {
                    let q = &prev[k];
                    if q.m != p.m || q.x[1] < 0.0 || p.x[1] < 0.0 || q.x[1] > nozzle[1] {
                        continue;
                    }
                    let was_incident = incident_m(q);
                    let picked = p.r & IMPACT != 0 && q.r & IMPACT == 0;
                    if was_incident && (picked || speed(p) < 0.5 * speed(q)) {
                        arrivals += 1;
                        if picked {
                            picked_incidents += 1;
                        } else {
                            absorbed += 1;
                        }
                    }
                    if picked && tagging {
                        fresh.push((k, speed(q), was_incident));
                    }
                }
                for &(k, before, inc) in &fresh {
                    let p = &now[k];
                    let nominal = if inc {
                        e * (before + g * dts)
                    } else {
                        // Paired with the fastest incident picked within a 2x2 contact cell this substep.
                        let near = fresh
                            .iter()
                            .filter(|f| f.2 && (now[f.0].x[0] - p.x[0]).abs() < 4.0 * s && (now[f.0].x[1] - p.x[1]).abs() < 4.0 * s)
                            .map(|f| f.1)
                            .fold(0.0f32, f32::max);
                        EJECT_SPEED * near
                    };
                    tracks.push(Track {
                        k,
                        m: p.m,
                        incident: inc,
                        nominal,
                        y0: p.x[1],
                        top: p.x[1],
                        loose0: p.r & LOOSE != 0,
                        s0: speed(p),
                        end: if p.r & LOOSE != 0 { 0 } else { 1 },
                        x: p.x,
                        ..Track::default()
                    });
                }
            }
            prev = now.clone();
        }
    }
    println!(
        "{name} step{step}: exit{exit:.2}m/s, d{:.1}mm, e{e}, Froude speed{:.2}m/s, pixel{s}m, {substeps_seen} substeps traced",
        d * 1000.0,
        froude2.sqrt()
    );
    println!(
        "incident-grade arrivals at the bed {arrivals}: picked by the closure {picked_incidents} ({:.1}%), slowed by MPM without a pick {absorbed}",
        100.0 * picked_incidents as f64 / arrivals.max(1) as f64
    );
    let med = |mut v: Vec<f32>| -> String {
        if v.is_empty() {
            return "-".into();
        }
        v.sort_by(f32::total_cmp);
        format!("{:.2}", v[v.len() / 2])
    };
    println!("group                         n  nominal  1sub  1tick  5ticks  rise_med_px  rise_p90_px");
    let groups: [(&str, Group); 7] = [
        ("incident, all", |t: &Track| t.incident),
        ("ejecta, all", |t: &Track| !t.incident),
        ("never loose (MPM at once)", |t: &Track| t.end == 1),
        ("loose, landed in matter", |t: &Track| t.end == 2),
        ("loose, rest on solid", |t: &Track| t.end == 3),
        ("loose, still flying", |t: &Track| t.loose0 && t.end == 0),
        ("all", |_: &Track| true),
    ];
    for (label, f) in &groups {
        let sel: Vec<&Track> = tracks.iter().filter(|t| f(t)).collect();
        let rise: Vec<f32> = sel.iter().map(|t| (t.top - t.y0) / s).collect();
        let mut r = rise.clone();
        r.sort_by(f32::total_cmp);
        let p90 = r.get(((r.len() as f32 - 1.0) * 0.9) as usize).copied().unwrap_or(0.0);
        println!(
            "{label:<28} {:>4}  {:>6}  {:>5}  {:>5}  {:>6}  {:>10}  {:>10.1}",
            sel.len(),
            med(sel.iter().map(|t| t.nominal).collect()),
            med(sel.iter().map(|t| t.s0).collect()),
            med(sel.iter().filter_map(|t| t.s_tick).collect()),
            med(sel.iter().filter_map(|t| t.s_five).collect()),
            med(rise),
            p90
        );
    }
    let landed: Vec<f32> = tracks.iter().filter(|t| t.end == 2).map(|t| t.end_sub as f32).collect();
    println!("loose landed in matter after a median of {} substeps", med(landed));
    let lost = tracks.iter().filter(|t| t.lost).count();
    println!("tracks lost to the leavers' compaction {lost} of {}", tracks.len());
    // Rise histogram, px, all tagged parcels.
    let edges = [0.0f32, 1.0, 2.0, 4.0, 8.0, 16.0, 32.0, 64.0, f32::MAX];
    let mut hist = vec![0u32; edges.len() - 1];
    for t in &tracks {
        let r = (t.top - t.y0) / s;
        if let Some(b) = edges.windows(2).position(|w| r >= w[0] && r < w[1]) {
            hist[b] += 1;
        }
    }
    println!(
        "rise px histogram [0,1) [1,2) [2,4) [4,8) [8,16) [16,32) [32,64) 64+: {}",
        hist.iter().map(|h| h.to_string()).collect::<Vec<_>>().join(" ")
    );
    Ok(())
}
