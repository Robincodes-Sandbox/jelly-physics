//! A contained soil bed with the same 20 C tar charge in each trial. Run with:
//! cargo run --release -p jp-harness --example soil_impact

use jp_gpu::{Input, Live};
use jp_materials::Table;
use jp_scene::start::{commands_at, new_sandbox_with};

const S: f32 = 0.015;
const WIDTH: i32 = 104;
const HEIGHT: i32 = 76;
const LEFT: i32 = 31;
const RIGHT: i32 = 81;
const BED_TOP: i32 = 22;
const TAR_LEFT: i32 = 48;
const TAR_RIGHT: i32 = 64;
const GUARD_M_S: f32 = 12.0;
const ACROSS: usize = (WIDTH as usize + 8) / 2;
const UP: usize = (HEIGHT as usize + 4) / 2;

fn height(positions: &[([f32; 4], u16)], soil: u16, turf: u16) -> [f32; WIDTH as usize + 8] {
    let mut tops = [0.0f32; WIDTH as usize + 8];
    for &(p, m) in positions {
        if m == soil || m == turf {
            let x = (p[0] / S).floor() as usize;
            if let Some(y) = tops.get_mut(x) {
                *y = y.max(p[1] / S);
            }
        }
    }
    tops
}

fn sample(positions: &[([f32; 4], u16)], sand: u16, turf: u16, tar: u16, before: &[f32]) -> (usize, usize, usize, f32, f32, f32) {
    let top = height(positions, sand, turf);
    let mut below_original = 0;
    let cell = |p: [f32; 4]| ((p[0] / (2.0 * S)) as usize, (p[1] / (2.0 * S)) as usize);
    let mut bins = [[(0usize, 0usize); ACROSS]; UP];
    for &(p, m) in positions {
        let (x, y) = cell(p);
        if x < ACROSS && y < UP {
            bins[y][x].0 += usize::from(m == sand || m == turf);
            bins[y][x].1 += usize::from(m == tar);
        }
    }
    let mut mixed = 0;
    let mut matrix = 0;
    let mut deepest_original = 0.0_f32;
    let mut deepest_local = 0.0_f32;
    for &(p, m) in positions {
        if m != tar {
            continue;
        }
        let x = (p[0] / S).floor() as usize;
        let y = p[1] / S;
        if x == 0 || x + 1 >= top.len() {
            continue;
        }
        // Median of three columns avoids calling one airborne grain an entire local ground surface.
        let mut local = [top[x - 1], top[x], top[x + 1]];
        local.sort_by(f32::total_cmp);
        below_original += usize::from(before[x] - y > 2.0);
        if local[1] - y > 2.0 {
            mixed += 1;
            let (i, j) = cell(p);
            if i < ACROSS && j < UP {
                let (grains, tar) = bins[j][i];
                matrix += usize::from(grains >= 2 && grains >= tar);
            }
        }
        deepest_original = deepest_original.max(before[x] - y);
        deepest_local = deepest_local.max(local[1] - y);
    }
    let span = TAR_LEFT as usize..TAR_RIGHT as usize;
    let crater = (before[span.clone()].iter().sum::<f32>() - top[span].iter().sum::<f32>()) / (TAR_RIGHT - TAR_LEFT) as f32;
    (below_original, mixed, matrix, deepest_original, deepest_local, crater)
}

fn tick(live: &mut Live, dt: f32) -> Result<(), String> {
    live.tick(dt, Input::default())?;
    if !live.vmax.is_finite() || live.vmax > GUARD_M_S {
        return Err(format!("unsafe soil-bed speed: {} m/s", live.vmax));
    }
    Ok(())
}

fn trial(name: &str, compact: bool, capped: bool, rooted: bool, drop_px: i32) -> Result<(), String> {
    let table = Table::builtin().map_err(|e| e.to_string())?;
    let (mut sim, sc) = new_sandbox_with(WIDTH, HEIGHT, S, S, table)?;
    let id = |name| sim.table.id(name).map(|m| m.0).ok_or_else(|| format!("missing {name}"));
    let (soil, turf, tar) = (id("soil")?, id("turf")?, id("tar")?);
    sim.advance_with(&commands_at(&sc, 0), |_, _, _, _| Ok::<_, String>(Default::default()))?;
    let mut live = Live::headless(112, 80, &sim.world, &sim.table, &sim.settings, 4096)?;
    live.show(&jp_scene::look::gpu_look(&sim, sc.view));
    let wall = Some([96, 92, 86]);
    live.set_ground(LEFT - 2, 2, 2, 48, &[wall; 96]);
    live.set_ground(RIGHT, 2, 2, 48, &[wall; 96]);
    live.set_ground(LEFT - 2, 2, (RIGHT - LEFT + 4) as usize, 2, &[wall; 108]);
    let dt = 1.0 / sim.settings.tick_hz as f32;
    live.place(LEFT, 4, RIGHT, BED_TOP, soil);
    for _ in 0..4 {
        tick(&mut live, dt)?;
    }
    if compact && !live.compact_shock(LEFT, 4, RIGHT, BED_TOP + 1, 1.0, 0) {
        return Err("compaction edit rejected".to_string());
    }
    if capped {
        live.place(LEFT, BED_TOP + 1, RIGHT, BED_TOP + 3, turf);
    }
    let hz = sim.settings.tick_hz;
    for _ in 0..2 * hz {
        tick(&mut live, dt)?;
    }
    let start = live.read_particles_of()?;
    let before = height(&start, soil, turf);
    let surface = before[TAR_LEFT as usize..TAR_RIGHT as usize].iter().copied().fold(0.0, f32::max);
    if rooted {
        roots(&live, (TAR_LEFT + TAR_RIGHT) / 2, surface.ceil() as i32);
    }
    let y = surface.ceil() as i32 + drop_px;
    live.set_spawn_temperature(Some(20.0));
    live.place(TAR_LEFT, y, TAR_RIGHT, y + 6, tar);

    print!("{name:15} surface={surface:5.2}px");
    for _ in 0..3 {
        for _ in 0..hz {
            tick(&mut live, dt)?;
        }
        let positions = live.read_particles_of()?;
        let n_tar = positions.iter().filter(|(_, m)| *m == tar).count();
        let expected = (TAR_RIGHT - TAR_LEFT) as usize * 6;
        if positions.len() != start.len() + expected || n_tar != expected {
            return Err(format!("{name}: mass changed ({} solids, {n_tar} tar)", positions.len() - n_tar));
        }
        let (under, mixed, matrix, deep, local, crater) = sample(&positions, soil, turf, tar, &before);
        print!(" | under={under:2}/{n_tar:2} mixed={mixed:2} matrix={matrix:2} deep={deep:5.2}px local={local:5.2}px crater={crater:5.2}px");
    }
    println!();
    Ok(())
}

fn roots(live: &Live, cx: i32, cy: i32) {
    let plant = jp_sim::growth::Plant::Tree;
    let stage = jp_sim::growth::MATURE;
    let (half, depth) = plant.root_size(stage);
    let (x0, y0) = live.cell_px(cx - half, cy - depth);
    for j in (y0..cy).step_by(2) {
        let row: Vec<_> = (x0..=cx + half).step_by(2).map(|i| plant.cohesion_pa(((i + 1 - cx) as f32, (cy - j - 1) as f32), stage)).collect();
        live.matter.root_cohesion_row(x0, j, &row);
    }
}

fn dry_bank(rooted: bool) -> Result<(usize, usize), String> {
    let table = Table::builtin().map_err(|e| e.to_string())?;
    let (mut sim, sc) = new_sandbox_with(WIDTH, HEIGHT, S, S, table)?;
    let loam = sim.table.id("loam").ok_or("missing loam")?;
    sim.advance_with(&commands_at(&sc, 0), |_, _, _, _| Ok::<_, String>(Default::default()))?;
    let mut live = Live::headless(112, 80, &sim.world, &sim.table, &sim.settings, 1024)?;
    live.show(&jp_scene::look::gpu_look(&sim, sc.view));
    let wall = Some([96, 92, 86]);
    // Hold a narrow loam bank until opening the right bank face. Left and floor are fixed.
    live.set_ground(43, 4, 2, 20, &[wall; 40]);
    live.set_ground(61, 4, 2, 20, &[wall; 40]);
    if rooted {
        roots(&live, 58, 18);
    }
    live.place(45, 4, 61, 18, loam.0);
    let hz = sim.settings.tick_hz;
    let dt = 1.0 / hz as f32;
    for _ in 0..hz {
        tick(&mut live, dt)?;
    }
    live.set_ground(61, 4, 2, 20, &[None; 40]);
    for _ in 0..2 * hz {
        tick(&mut live, dt)?;
    }
    let positions = live.read_particles_of()?;
    Ok((positions.len(), positions.iter().filter(|(p, _)| p[0] / S > 63.0).count()))
}

fn main() -> Result<(), String> {
    println!("Three samples at 1, 2 and 3 s after placement. Under and mixed exclude the top two pixels.");
    for (name, compact, capped, rooted, drop_px) in [
        ("loose/contact", false, false, false, 0),
        ("loose/drop", false, false, false, 24),
        ("compacted/drop", true, false, false, 24),
        ("turf/drop", false, true, false, 24),
        ("rooted/drop", false, false, true, 24),
    ] {
        trial(name, compact, capped, rooted, drop_px)?;
    }
    let (bare_count, bare_spread) = dry_bank(false)?;
    let (root_count, root_spread) = dry_bank(true)?;
    println!("Dry bank, loam particles beyond the cut after 2 s: {bare_spread}/{bare_count} bare, {root_spread}/{root_count} rooted.");
    if bare_count != 224 || root_count != bare_count || root_spread >= bare_spread {
        return Err("rooted loam did not retain more of the bank with the original particle count".to_string());
    }
    Ok(())
}
