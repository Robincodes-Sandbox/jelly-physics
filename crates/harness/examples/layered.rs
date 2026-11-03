//! `cargo run --release -p jp-harness --features gpu --example layered -- run <label>` then `-- compare <a> <b>`:
//! layers poured into the sandbox on the live GPU path at the viewer's canvas (pixel-game-4#49), and every tick the
//! picture read back and judged for background inside matter as opposed to open air. Sand, water over it, gravel,
//! sand into the water, oil, then a sand stream landing on the gravel heap, ending while things still move; a rest
//! after it. Per tick and material: the background inside the material's region (its mask closed by a square of
//! radius 1, holes up to 2 px), inside all matter's region with the walls (radius 1 and 2: between materials too), and
//! the liquid pixels lying lone on grains, each judged real (a liquid particle within a pixel of it) or the picture's.
//! The sim does not read the picture, so two builds of the view see the same particles at the same tick: `run` under
//! each, then `compare` prints the table and writes the contact sheet. Out to `target/layered/<label>/`.
use jp_gpu::{Input, Live, Look};
use jp_harness::run::{commands_at, new_sim};
use jp_harness::scenes::{PLAY_PIXEL_M, SceneId};
use jp_render::Image;
use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// (material, from s, to s, x share of the canvas): what is poured when, through the 64 px nozzle.
const PLAN: &[(&str, f32, f32, f32)] = &[
    ("sand", 0.0, 2.5, 0.5),
    ("water", 2.5, 5.0, 0.45),
    ("gravel", 5.0, 7.0, 0.3),
    ("sand", 7.0, 9.0, 0.65),
    ("oil", 9.0, 11.0, 0.5),
    ("sand", 11.0, 13.5, 0.28),
];
const END_S: f32 = 17.0;
/// The rest window, after everything has settled.
const REST_S: f32 = 16.0;
/// Ticks whose frames are kept for the contact sheet.
const SHEET_S: &[f32] = &[2.0, 4.5, 6.5, 8.5, 10.5, 12.5, 13.5, 16.5];

#[derive(Clone, Copy, PartialEq)]
enum Px {
    Bg,
    Wall,
    Grain(u16),
    Body(u16),
    Drop(u16),
    Other,
}

fn mat(p: Px) -> Option<u16> {
    match p {
        Px::Grain(m) | Px::Body(m) | Px::Drop(m) => Some(m),
        _ => None,
    }
}
fn liquid(p: Px) -> bool {
    matches!(p, Px::Body(_) | Px::Drop(_))
}

/// Colour to what draws it, from the look's own tables; the first entry wins a collision.
fn palette(look: &Look) -> HashMap<[u8; 3], Px> {
    let mut m = HashMap::new();
    for (id, g) in look.grains.iter().enumerate() {
        g.iter().for_each(|c| _ = m.entry(*c).or_insert(Px::Grain(id as u16)));
    }
    for (id, r) in look.ramps.iter().enumerate().skip(1) {
        r.iter().for_each(|c| _ = m.entry(*c).or_insert(Px::Body(id as u16)));
        if !r.is_empty() {
            m.entry(look.spray[id]).or_insert(Px::Drop(id as u16));
        }
    }
    m.remove(&look.background);
    m
}

/// A square max filter of radius r over a mask, separably.
fn dilate(m: &[bool], w: usize, h: usize, r: usize) -> Vec<bool> {
    let mut a = vec![false; w * h];
    for y in 0..h {
        for x in 0..w {
            a[y * w + x] = (x.saturating_sub(r)..=(x + r).min(w - 1)).any(|i| m[y * w + i]);
        }
    }
    let mut b = vec![false; w * h];
    for y in 0..h {
        for x in 0..w {
            b[y * w + x] = (y.saturating_sub(r)..=(y + r).min(h - 1)).any(|j| a[j * w + x]);
        }
    }
    b
}
fn close(m: &[bool], w: usize, h: usize, r: usize) -> Vec<bool> {
    let d = dilate(m, w, h, r);
    let inv: Vec<bool> = d.iter().map(|v| !v).collect();
    dilate(&inv, w, h, r).iter().map(|v| !v).collect()
}

/// One frame's numbers: per material (id, region r1, bg in it, region r3), then all matter's bg at r1 and r2, then
/// lone liquid on grains as (real, picture's).
struct Frame {
    mats: Vec<(u16, usize, usize, usize)>,
    all_bg: [usize; 2],
    lone: [usize; 2],
    lone_px: Vec<usize>,
    inside: Vec<bool>,
}

fn judge(px: &[Px], w: usize, h: usize, parts: &[([f32; 4], u16)], look: &Look, liquids: &[u16]) -> Frame {
    let bg: Vec<bool> = px.iter().map(|p| *p == Px::Bg).collect();
    let mut ids: Vec<u16> = px.iter().filter_map(|p| mat(*p)).collect();
    ids.sort_unstable();
    ids.dedup();
    let mut mats = vec![];
    for &id in &ids {
        let m: Vec<bool> = px.iter().map(|p| mat(*p) == Some(id)).collect();
        let n = m.iter().filter(|v| **v).count();
        if n < 50 {
            continue;
        }
        let f = close(&m, w, h, 1);
        let region = (0..w * h).filter(|&i| f[i] && (m[i] || bg[i])).count();
        let hole = (0..w * h).filter(|&i| f[i] && bg[i]).count();
        let f3 = close(&m, w, h, 3);
        mats.push((id, region, hole, (0..w * h).filter(|&i| f3[i] && (m[i] || bg[i])).count()));
    }
    let any: Vec<bool> = px.iter().map(|p| !matches!(p, Px::Bg | Px::Other)).collect();
    let c1 = close(&any, w, h, 1);
    let c2 = close(&any, w, h, 2);
    let inside: Vec<bool> = (0..w * h).map(|i| c2[i] && bg[i]).collect();
    let all_bg = [(0..w * h).filter(|&i| c1[i] && bg[i]).count(), inside.iter().filter(|v| **v).count()];
    // A liquid particle's pixel, rows from the top as the picture's.
    let mut wet = vec![false; w * h];
    for (q, _) in parts.iter().filter(|(_, m)| liquids.contains(m)) {
        let (x, y) = ((q[0] / PLAY_PIXEL_M).floor() as i64 - i64::from(look.x0), (q[1] / PLAY_PIXEL_M).floor() as i64 - i64::from(look.y0));
        if x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h {
            wet[(h - 1 - y as usize) * w + x as usize] = true;
        }
    }
    let at = |x: i64, y: i64| -> Option<usize> { (x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h).then(|| y as usize * w + x as usize) };
    let mut lone = [0, 0];
    let mut lone_px = vec![];
    for y in 0..h as i64 {
        for x in 0..w as i64 {
            let i = (y as usize) * w + x as usize;
            if !liquid(px[i]) {
                continue;
            }
            let near = |r: i64, f: &dyn Fn(usize) -> bool| {
                (-r..=r).flat_map(|b| (-r..=r).map(move |a| (a, b))).filter(|(a, b)| at(x + a, y + b).is_some_and(f)).count()
            };
            // Lone: three liquid pixels at most in its 5 x 5, and a grain beside or under it (rows grow downward).
            if near(2, &|j| liquid(px[j])) > 3 {
                continue;
            }
            let on = [(-1, 0), (1, 0), (0, 1), (0, 2), (-1, 1), (1, 1)].iter().any(|(a, b)| at(x + a, y + b).is_some_and(|j| matches!(px[j], Px::Grain(_))));
            if !on {
                continue;
            }
            let real = near(2, &|j| wet[j]) > 0;
            lone[usize::from(!real)] += 1;
            lone_px.push(i);
        }
    }
    Frame { mats, all_bg, lone, lone_px, inside }
}

fn run(label: &str, out: &Path) -> Result<(), String> {
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let (cw, ch) = (1225u32, 672u32);
    let (mut sim, scene) = new_sim(SceneId::Sandbox, PLAY_PIXEL_M)?;
    sim.advance_with(&commands_at(&scene, 0), |_, _, _, _| Ok::<_, String>(Default::default()))?;
    let look = jp_harness::look::gpu_look(&sim, scene.view);
    let pal = palette(&look);
    let names: Vec<String> = (0..=sim.table.len()).map(|i| sim.table.get(jp_materials::MaterialId(i as u16)).map_or("?".into(), |m| m.name.clone())).collect();
    let liquids: Vec<u16> = (1..look.ramps.len()).filter(|&i| !look.ramps[i].is_empty()).map(|i| i as u16).collect();
    let (vw, vh) = (look.w, look.h);
    let mut live = Live::headless(cw, ch, &sim.world, &sim.table, &sim.settings, 600_000)?;
    live.show(&look);
    let hz = sim.settings.tick_hz;
    let scale = (cw as f32 / vw as f32).min(ch as f32 / vh as f32);
    let (ox, oy) = (0.5 * (cw as f32 - vw as f32 * scale), 0.5 * (ch as f32 - vh as f32 * scale));
    let mut csv = String::from("tick,s,material,region_r1,bg_r1,region_r3\n");
    let mut all = String::from("tick,s,all_bg_r1,all_bg_r2,lone_real,lone_picture,other_px\n");
    let ticks = (END_S * hz as f32) as usize;
    for t in 0..ticks {
        let s0 = t as f32 / hz as f32;
        let pour = PLAN.iter().find(|p| s0 >= p.1 && s0 < p.2);
        let id = match pour {
            Some(p) => sim.table.id(p.0).ok_or(format!("no {}", p.0))?.0,
            None => 0,
        };
        let input =
            Input { x: cw as f32 * pour.map_or(0.5, |p| p.3), y: ch as f32 * 0.15, pour: pour.is_some(), width_px: 64, material: id, ..Input::default() };
        live.tick(1.0 / hz as f32, input)?;
        let s = (t + 1) as f32 / hz as f32;
        let (w, _, rgba) = live.capture()?;
        let mut px = vec![Px::Other; vw * vh];
        let mut img = Image::new(vw, vh);
        for j in 0..vh {
            for i in 0..vw {
                let k = (((oy + (j as f32 + 0.5) * scale) as usize) * w as usize + (ox + (i as f32 + 0.5) * scale) as usize) * 4;
                let c = [rgba[k], rgba[k + 1], rgba[k + 2]];
                img.rgba[(j * vw + i) * 4..][..3].copy_from_slice(&c);
                px[j * vw + i] = if look.terrain[(vh - 1 - j) * vw + i].is_some() {
                    Px::Wall
                } else if c == look.background {
                    Px::Bg
                } else {
                    pal.get(&c).copied().unwrap_or(Px::Other)
                };
            }
        }
        let parts = live.read_particles_of()?;
        let f = judge(&px, vw, vh, &parts, &look, &liquids);
        for (id, region, hole, r3) in &f.mats {
            let _ = writeln!(csv, "{},{s:.3},{},{region},{hole},{r3}", t + 1, names[*id as usize]);
        }
        let other = px.iter().filter(|p| **p == Px::Other).count();
        let _ = writeln!(all, "{},{s:.3},{},{},{},{},{other}", t + 1, f.all_bg[0], f.all_bg[1], f.lone[0], f.lone[1]);
        if SHEET_S.iter().any(|q| (q - s).abs() < 0.5 / hz as f32) {
            let mut raw = img.rgba.clone();
            for (i, v) in f.inside.iter().enumerate() {
                raw[i * 4 + 3] = if *v {
                    1
                } else if f.lone_px.contains(&i) {
                    2
                } else {
                    0
                };
            }
            std::fs::write(out.join(format!("f{}.raw", t + 1)), raw).map_err(|e| e.to_string())?;
        }
    }
    std::fs::write(out.join("materials.csv"), csv).map_err(|e| e.to_string())?;
    std::fs::write(out.join("all.csv"), all).map_err(|e| e.to_string())?;
    println!("{label}: {ticks} ticks, {vw} x {vh} px, to {}", out.display());
    Ok(())
}

fn read_csv(p: &Path) -> Result<Vec<Vec<String>>, String> {
    let s = std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?;
    Ok(s.lines().skip(1).map(|l| l.split(',').map(String::from).collect()).collect())
}

/// Means over motion (pouring, 1 s to the end of the last pour) and rest, per material and for all matter.
fn table(a: &Path, b: &Path) -> Result<String, String> {
    let mut out = String::from("window   what         a bg %   b bg %   a bg px  b bg px  a reg r3  b reg r3\n");
    let pour_end = PLAN.last().map_or(0.0, |p| p.2);
    let windows = [("motion", 1.0, pour_end), ("rest", REST_S, END_S)];
    let m = [read_csv(&a.join("materials.csv"))?, read_csv(&b.join("materials.csv"))?];
    let al = [read_csv(&a.join("all.csv"))?, read_csv(&b.join("all.csv"))?];
    let mut names: Vec<String> = m[0].iter().map(|r| r[2].clone()).collect();
    names.sort();
    names.dedup();
    for (wn, s0, s1) in windows {
        let inw = |r: &Vec<String>| r[1].parse::<f32>().is_ok_and(|s| s > s0 && s <= s1);
        for n in &names {
            let sum = |k: usize, col: usize| -> f64 { m[k].iter().filter(|r| inw(r) && &r[2] == n).map(|r| r[col].parse::<f64>().unwrap_or(0.0)).sum() };
            let rows = m[0].iter().filter(|r| inw(r) && &r[2] == n).count().max(1) as f64;
            let (ra, ha, ta, rb, hb, tb) = (sum(0, 3), sum(0, 4), sum(0, 5), sum(1, 3), sum(1, 4), sum(1, 5));
            if ra == 0.0 {
                continue;
            }
            let _ = writeln!(
                out,
                "{wn:<8} {n:<10} {:8.2} {:8.2} {:9.1} {:8.1} {:9.0} {:9.0}",
                100.0 * ha / ra,
                100.0 * hb / rb.max(1.0),
                ha / rows,
                hb / rows,
                ta / rows,
                tb / rows
            );
        }
        for (col, what) in [(2, "all r1 px"), (3, "all r2 px"), (4, "lone real"), (5, "lone pict"), (6, "other px")] {
            let mean = |k: usize| -> f64 {
                let r: Vec<f64> = al[k].iter().filter(|r| inw(r)).map(|r| r[col].parse::<f64>().unwrap_or(0.0)).collect();
                r.iter().sum::<f64>() / r.len().max(1) as f64
            };
            let _ = writeln!(out, "{wn:<8} {what:<10} {:>8} {:>8} {:9.1} {:8.1}", "", "", mean(0), mean(1));
        }
    }
    Ok(out)
}

/// The contact sheet: per kept tick a crop around where `a` shows most background inside matter, four times up, as
/// a, b, then each with that background in magenta and lone liquid in green.
fn sheet(a: &Path, b: &Path, out: &Path, vw: usize, vh: usize) -> Result<(), String> {
    let (cw, chh, z) = (120usize, 64usize, 4usize);
    let ticks: Vec<usize> = SHEET_S.iter().map(|s| (s * 60.0).round() as usize).collect();
    let mut img = Image::new(4 * cw * z + 3 * 4, ticks.len() * (chh * z + 4));
    for (row, t) in ticks.iter().enumerate() {
        let ra = std::fs::read(a.join(format!("f{t}.raw"))).map_err(|e| e.to_string())?;
        let rb = std::fs::read(b.join(format!("f{t}.raw"))).map_err(|e| e.to_string())?;
        // The window with the most marked pixels in a, on an 8 px lattice.
        let (mut best, mut at) = (0, (0, 0));
        for y0 in (0..vh - chh).step_by(8) {
            for x0 in (0..vw - cw).step_by(8) {
                let n = (y0..y0 + chh).flat_map(|y| (x0..x0 + cw).map(move |x| y * vw + x)).filter(|&i| ra[i * 4 + 3] != 0).count();
                if n > best {
                    (best, at) = (n, (x0, y0));
                }
            }
        }
        for (col, (raw, mark)) in [(&ra, false), (&rb, false), (&ra, true), (&rb, true)].iter().enumerate() {
            for y in 0..chh * z {
                for x in 0..cw * z {
                    let i = (at.1 + y / z) * vw + at.0 + x / z;
                    let mut c = [raw[i * 4], raw[i * 4 + 1], raw[i * 4 + 2]];
                    if *mark && raw[i * 4 + 3] == 1 {
                        c = [255, 0, 255];
                    } else if *mark && raw[i * 4 + 3] == 2 {
                        c = [0, 255, 0];
                    }
                    let o = ((row * (chh * z + 4) + y) * img.w + col * (cw * z + 4) + x) * 4;
                    img.rgba[o..o + 3].copy_from_slice(&c);
                }
            }
        }
    }
    jp_harness::media::png(out, &img, 1)
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/layered");
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["run", label] => run(label, &root.join(label)),
        ["compare", a, b] => {
            let t = table(&root.join(a), &root.join(b))?;
            print!("{t}");
            std::fs::write(root.join(format!("{a}-{b}.txt")), &t).map_err(|e| e.to_string())?;
            let out = root.join(format!("{a}-{b}.png"));
            sheet(&root.join(a), &root.join(b), &out, 408, 224)?;
            println!("sheet {}", out.display());
            Ok(())
        }
        _ => Err("layered run <label> | layered compare <a> <b>".into()),
    }
}
