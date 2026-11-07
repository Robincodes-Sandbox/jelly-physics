//! A CPU-vs-CPU match run headless (pixel-game-4#273, #274): two tanks on a rock field at the game's scale, both seats
//! the CPU, in turns. The seam the page uses, without the page: the game asks each controller for its intent, this
//! harness applies it as the page's mounts do (lay on the aim point, the trigger through a reload), the shot is
//! flown by the game and the bodies stepped. It records the turns, where each shot landed and what it struck.

use jp_bodies::{Bodies, MBT, Mask, MassProps, Pose};
use jp_materials::{Family, Settings, Table};
use jp_play::control::{Intent, Preview, Vehicles};
use jp_play::game::{Game, Mode, Now, Phase};
use jp_play::{Cell, Kind, Matter, Play, Props, guns, world_scale_of};
use jp_world::{FLAG_ANCHORED, Pixel, World};

const DT: f32 = 1.0 / 60.0;
/// The game's scale (viewer.js GAME_SCALE): a 3.75 cm pixel.
const PIXEL_M: f32 = 0.0375;
const W: i32 = 408;
const H: i32 = 200;

struct Field {
    table: Table,
    settings: Settings,
    world: World,
    bodies: Bodies,
}

impl Field {
    /// Rock `ground(x)` pixels deep at every column.
    fn new(ground: impl Fn(i32) -> i32) -> Field {
        let table = Table::builtin().unwrap();
        let settings = Settings { pixel_size_m: PIXEL_M, play_pixel_m: PIXEL_M, ..Settings::builtin().unwrap() };
        let mut world = World::default();
        let rock = table.id("basalt").unwrap();
        for x in 0..W {
            for y in 0..ground(x) {
                world.set_pixel(x, y, Pixel { material: rock, flags: FLAG_ANCHORED, ..Pixel::default() });
            }
        }
        Field { table, settings, world, bodies: Bodies::default() }
    }
    fn tank(&mut self, x: f32, ground: i32, facing: f32) -> u32 {
        let b = guns::toy_factor(world_scale_of(PIXEL_M));
        self.bodies.add_tank(&self.table, &self.settings, MBT.at_scale(b), x * PIXEL_M, ground as f32 * PIXEL_M, facing).unwrap()
    }
    fn step(&mut self) {
        self.bodies.step(&self.world, &self.table, &self.settings, DT);
    }
}

impl Matter for Field {
    fn table(&self) -> &Table {
        &self.table
    }
    fn size(&self) -> (i32, i32) {
        (W, H)
    }
    fn pixel_m(&self) -> f32 {
        PIXEL_M
    }
    fn gravity_m_s2(&self) -> f32 {
        self.settings.gravity_m_s2
    }
    fn at(&self, x: i32, y: i32) -> Cell {
        let material = self.world.material_at(x, y);
        let kind = match self.table.family(material) {
            Some(Family::Solid) => Kind::Ground,
            Some(Family::Granular) => Kind::Grains,
            Some(Family::Liquid) => Kind::Liquid,
            _ => Kind::Empty,
        };
        Cell { material: material.0, kind }
    }
    fn props(&self, material: u16) -> Option<Props> {
        Props::of(&self.table, material)
    }
    fn cell_of(&self, x: i32, y: i32) -> (i32, i32) {
        (x & !1, y & !1)
    }
    fn room(&self) -> bool {
        true
    }
    fn kick(&mut self, _: i32, _: i32, _: [f32; 2]) -> bool {
        true
    }
    fn vacate(&mut self, _: i32, _: i32) {}
    fn break_cell(&mut self, _: (i32, i32), pixels: &[(i32, i32)]) {
        for &(x, y) in pixels {
            self.world.set_pixel(x, y, Pixel::default());
        }
    }
    fn place(&mut self, _: f32, _: f32, _: [f32; 2], _: u16) -> bool {
        true
    }
    fn body_insert(&mut self, mask: Mask, p: Pose) -> Result<u32, Mask> {
        let id = self.bodies.next_id();
        let back = mask.clone();
        self.bodies.restore(&self.table, &self.settings, id, mask, p).map(|()| id).ok_or(back)
    }
    fn body_state(&self, id: u32) -> Option<(MassProps, Pose)> {
        self.bodies.get(id).map(|(b, p)| (b.mass, p))
    }
    fn body_mask(&self, id: u32) -> Option<&Mask> {
        self.bodies.get(id).map(|(b, _)| &b.mask)
    }
    fn body_take(&mut self, id: u32) -> Option<(Mask, Pose)> {
        self.bodies.take(id)
    }
    fn body_hit(&self, x: f32, y: f32) -> Option<jp_bodies::Hit> {
        self.bodies.hit_at(x * PIXEL_M, y * PIXEL_M, PIXEL_M, |x, y| jp_play::matter_at(self, x / PIXEL_M, y / PIXEL_M))
    }
    fn body_impulse(&mut self, id: u32, (x, y): (f32, f32), p_ns: [f32; 2]) -> bool {
        self.bodies.impulse_at(id, [x * PIXEL_M, y * PIXEL_M], p_ns).is_some()
    }
    fn body_damage(&mut self, id: u32, at: &[[f32; 2]]) -> Option<jp_bodies::Damage> {
        let points: Vec<[f32; 2]> = at.iter().map(|q| [q[0] * PIXEL_M, q[1] * PIXEL_M]).collect();
        self.bodies.damage(&self.table, &self.settings, id, &points).ok()
    }
    fn body_lodge(&mut self, id: u32, at: (f32, f32), units: u64) -> Option<u32> {
        self.bodies.lodge(&self.table, &self.settings, id, [at.0 * PIXEL_M, at.1 * PIXEL_M], units).ok()
    }
    fn body_share(&self, id: u32) -> f32 {
        self.bodies.share_of(id)
    }
}

/// The page's mount, as small as it can be: the gun laid on the aim point, the trigger firing the weapon's row once
/// its reload is done. Returns whether it fired.
fn apply(f: &mut Field, play: &mut Play, ready_s: &mut [f32], clock_s: f32, host: u32, i: Intent) -> bool {
    f.bodies.steer(host, i.throttle, i.lay);
    f.bodies.aim(host, i.aim.map(|a| [a[0] * PIXEL_M, a[1] * PIXEL_M]));
    let Some(w) = play.hosts.iter().find(|h| h.kind == "tank").and_then(|h| h.weapon.get(i.weapon as usize)).cloned() else { return false };
    let Some(row) = guns::index(&play.guns, &w.row) else { return false };
    if !i.trigger || clock_s < ready_s[host as usize] {
        return false;
    }
    ready_s[host as usize] = clock_s + w.reload_s;
    play.host_fire(&mut f.bodies, PIXEL_M, host, row, i.power) > 0.0
}

#[test]
fn a_cpu_against_a_cpu_takes_turns_and_lands_its_shots() {
    let mut f = Field::new(|_| 10);
    let k = world_scale_of(PIXEL_M);
    let mut play = Play::new(3).unwrap();
    play.at_scale(k).unwrap();
    let a = f.tank(80.0, 10, 1.0);
    let b = f.tank(320.0, 10, -1.0);
    for _ in 0..120 {
        f.step();
    }
    let mut game = Game::new().unwrap();
    game.cpu.spread_m = 0.1;
    assert!(game.seat(&Vehicles { bodies: &f.bodies, s: PIXEL_M }, a, true, 1, 11) && game.seat(&Vehicles { bodies: &f.bodies, s: PIXEL_M }, b, true, 2, 12));
    game.turns.aim_s = 12.0;
    game.start(Mode::Turns);
    let mass0: Vec<f64> = game.seats.iter().map(|q| q.mass0).collect();
    let mut ready = vec![0.0f32; 2];
    let mut fired = Vec::new();
    let ticks = (60.0 * 120.0) as usize;
    for t in 0..ticks {
        game.observe(&Vehicles { bodies: &f.bodies, s: PIXEL_M }, &f.bodies, k);
        let intents = {
            let mut o = Preview { m: &f, play: &play, dt: DT, n: 0, figures: &[] };
            let in_flight = !play.flight.rounds.is_empty() || !play.flight.nades.is_empty();
            game.tick(&mut o, &play, Now { in_flight, vmax_m_s: 0.0, k, s: PIXEL_M, dt: DT })
        };
        if std::env::var("CPU_DEBUG").is_ok() && t % 15 == 0 {
            for q in &game.seats {
                let v = q.view.as_ref().unwrap();
                eprintln!("t{t} host{} bore {:.2} hull {:.3} {}", q.host, v.bore_rad.to_degrees(), v.hull_rad.to_degrees(), q.ctl.report().unwrap_or_default());
            }
        }
        for (host, i) in intents {
            if apply(&mut f, &mut play, &mut ready, game.clock_s, host, i) {
                game.fired(host, &play.flight);
                fired.push((t, host));
                if std::env::var("CPU_DEBUG").is_ok() {
                    let q = game.seats.iter().find(|q| q.host == host).unwrap();
                    let v = q.view.as_ref().unwrap();
                    eprintln!(
                        "FIRE t{t} host{host} bore {:.3} hull {:.3} {}",
                        v.bore_rad.to_degrees(),
                        v.hull_rad.to_degrees(),
                        q.ctl.report().unwrap_or_default()
                    );
                }
            }
        }
        play.fly(&mut f, DT);
        game.flown(&f, &play.flight, DT);
        play.place(&mut f);
        f.step();
        if matches!(game.phase, Phase::Over { .. }) {
            break;
        }
    }
    let order: Vec<u32> = game.log.iter().map(|t| t.host).collect();
    println!("turns {:?}", game.log);
    println!("landings {:?}", game.landings);
    let health: Vec<(f32, f64)> = game.seats.iter().zip(&mass0).map(|(q, m0)| (q.health, q.view.as_ref().map_or(0.0, |v| 1.0 - v.mass_kg / m0))).collect();
    println!("health and share lost {health:?}");
    let hits = |h: u32| game.landings.iter().filter(|l| l.struck == Some(h)).count().max(1) as f64;
    println!("share lost a hit {:?}", game.seats.iter().zip(&health).map(|(q, (_, lost))| lost / hits(q.host)).collect::<Vec<_>>());
    println!("phase {:?} after {} turns, {:.1} s", game.phase, game.log.len(), game.clock_s);
    assert_eq!(&order[..4], [a, b, a, b], "turns alternate");
    assert!(game.log.iter().all(|t| t.fired && t.settle_s > 0.0 && t.settle_s <= game.turns.settle_max_s + DT), "each fires and settles");
    // The first four shots struck the other tank within its length of its centre (a barrel pointing back is part of
    // it); over the match, as the tanks are shot to pieces, nearly all of them.
    let mut struck = 0;
    for (n, l) in game.landings.iter().enumerate() {
        let other = game.seats.iter().find(|q| q.host != l.host).and_then(|q| q.view.clone()).unwrap();
        let d_m = (l.at[0] - other.centre[0]).hypot(l.at[1] - other.centre[1]) * PIXEL_M;
        println!("shot by {} landed {d_m:.2} m from {}, struck {:?}", l.host, other.id, l.struck);
        struck += usize::from(l.struck == Some(other.id));
        if n < 4 {
            assert_eq!(l.struck, Some(other.id), "an early shot that missed");
            assert!(d_m < 2.0, "a landing {d_m} m off");
        }
    }
    assert!(game.landings.len() >= 4 && struck * 5 >= game.landings.len() * 4, "{struck} of {} struck", game.landings.len());
    assert!(health.iter().all(|(h, lost)| *lost > 0.0 && *h < 1.0), "both struck: {health:?}");
    // Played to the end: one tank knocked out, the other the winner.
    let Phase::Over { winner: Some(w) } = game.phase else { panic!("no winner: {:?}", game.phase) };
    assert!(game.seats.iter().all(|q| q.out != (q.team == w)), "the loser out, the winning team not");
}
