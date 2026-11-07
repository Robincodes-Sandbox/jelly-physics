//! The preview against the shot (pixel-game-4#266): a round's and a grenade's arc end where the fired shot first meets
//! the ground, and the game is left as it was; a clump's arc against the parabola.

use super::*;
use crate::{Kind, guns};
use jp_materials::Table;

/// A flat floor of basalt below row `floor_px` in a world `w` by `h` pixels; every write a no-op.
struct Floor {
    table: Table,
    s: f32,
    g: f32,
    floor_px: i32,
    w: i32,
    h: i32,
}

impl Matter for Floor {
    fn table(&self) -> &Table {
        &self.table
    }
    fn size(&self) -> (i32, i32) {
        (self.w, self.h)
    }
    fn pixel_m(&self) -> f32 {
        self.s
    }
    fn gravity_m_s2(&self) -> f32 {
        self.g
    }
    fn at(&self, _: i32, y: i32) -> Cell {
        if y < self.floor_px {
            Cell { kind: Kind::Ground, material: self.table.id("basalt").map_or(1, |m| m.0) }
        } else {
            Cell { kind: Kind::Empty, material: 0 }
        }
    }
    fn props(&self, material: u16) -> Option<Props> {
        Props::of(&self.table, material)
    }
    fn cell_of(&self, x: i32, y: i32) -> (i32, i32) {
        (x, y)
    }
    fn room(&self) -> bool {
        true
    }
    fn kick(&mut self, _: i32, _: i32, _: [f32; 2]) -> bool {
        false
    }
    fn vacate(&mut self, _: i32, _: i32) {}
    fn break_cell(&mut self, _: (i32, i32), _: &[(i32, i32)]) {}
    fn place(&mut self, _: f32, _: f32, _: [f32; 2], _: u16) -> bool {
        false
    }
    /// The solver's calm speed at one substep a tick of 1/60 s, a CFL of 0.4 (`Matter::calm_m_s`): below it a grenade
    /// at rest becomes a body.
    fn calm_m_s(&self) -> f32 {
        0.4 * self.s * 60.0
    }
}

fn floor(s: f32) -> Floor {
    Floor { table: Table::builtin().unwrap(), s, g: 9.81, floor_px: 40, w: 4000, h: 1200 }
}

/// Fires `row` for real after previewing it and flies it until its path first meets the floor: that point, and the
/// preview.
fn shot_and_preview(play: &mut Play, m: &mut Floor, row: usize, at: (f32, f32), aim: f32, power: f32, dt: f32) -> ([f32; 2], Arc) {
    let draws = play.draws.count();
    let arc = play.preview(m, row, at, aim, power, None, dt);
    assert_eq!(play.draws.count(), draws, "the preview drew from the game's draws");
    assert!(play.flight.rounds.is_empty() && play.flight.nades.is_empty(), "the preview left something in flight");
    let g = powered(&play.guns[row], power);
    play.flight.fire(row, &g, at, aim, &mut play.draws);
    play.flight.rounds.truncate(1);
    play.flight.nades.truncate(1);
    let nade = !play.flight.nades.is_empty();
    for _ in 0..PREVIEW_TICKS_MAX {
        let Some((from, v)) = lead_shot(&play.flight, nade) else { break };
        let flown = play.fly(m, dt);
        let to = lead_shot(&play.flight, nade).map(|(x, _)| x);
        let met = flown.iter().any(|f| match f {
            crate::Flown::Round { strike, ricochet, done, .. } => *done || *ricochet || strike.surface || !strike.events.is_empty(),
            _ => false,
        });
        let contacted = play.flight.nades.first().and_then(|n| n.object.as_ref()).is_some_and(|p| p.contacted);
        if let Some((p, hit)) = landing(m, from, v, to, met || contacted || to.is_none(), None, dt) {
            assert!(hit, "the shot burst or left at {p:?}");
            return (p, arc);
        }
    }
    panic!("the shot never landed; the preview ended at {:?} after {} s", arc.end, arc.t_s);
}

/// A round lobbed from the main gun at a tenth of its power and a grenade from the launcher (at x10 the x1 launcher ten
/// times over, ADR 0110, so a tenth to a fifth of its power keeps it in the floor), landing
/// before it self-destructs, at x10:
/// each preview ends within 2 px of where the fired shot first meets the floor, and says it hit.
#[test]
fn the_preview_lands_where_the_shot_lands() {
    let s = 0.15;
    let dt = 1.0 / 60.0;
    let mut play = Play::new(3).unwrap();
    play.at_scale(10.0).unwrap();
    let mut m = floor(s);
    for (name, power, aim_deg) in [("rifle", 0.1, -8.0f32), ("rifle", 0.1, -30.0), ("launcher", 0.1, 30.0), ("launcher", 0.2, 10.0)] {
        let row = guns::index(&play.guns, name).unwrap();
        let (landed, arc) = shot_and_preview(&mut play, &mut m, row, (100.0, 60.0), aim_deg.to_radians(), power, dt);
        let off = (landed[0] - arc.end[0]).hypot(landed[1] - arc.end[1]);
        let range = landed[0] - 100.0;
        eprintln!("{name} {aim_deg} deg power {power}: landed {landed:?}, preview {:?}, {off:.3} px over {range:.0} px", arc.end);
        assert!(arc.hit, "{name} at {aim_deg}: the preview did not hit, ended at {:?}", arc.end);
        assert!(off <= 2.0, "{name} at {aim_deg} power {power}: landed {landed:?}, preview {:?}, {off} px off over {range} px", arc.end);
        play.flight.clear();
    }
}

/// The clump's arc with no band lands where the parabola meets the floor's leading edge, within 2 px or 2% of the
/// range, at any number of substeps; with the band's drag it falls short.
#[test]
fn the_matter_arc_is_the_parabola_in_the_grid() {
    let s = 0.0375;
    let m = floor(s);
    let dt = 1.0 / 60.0;
    let (from, lead) = ([200.0f32, 300.0f32], 4.0f32);
    for (speed, deg) in [(9.5f32, 45.0f32), (9.5, 10.0), (19.0, 60.0), (4.0, -20.0)] {
        let v = [speed * deg.to_radians().cos(), speed * deg.to_radians().sin()];
        // The parabola's centre reaches the floor row plus the lead: the leading edge is then on the floor, near enough
        // for a steep fall.
        let y_end = m.floor_px as f32 + lead * 0.5;
        let (a, b, c) = (-0.5 * m.g, v[1], (from[1] - y_end) * s);
        let t = (-b - (b * b - 4.0 * a * c).sqrt()) / (2.0 * a);
        let x_exact = from[0] + v[0] * t / s;
        for n in [1u32, 2, 4] {
            let arc = matter_arc(&m, from, v, dt, n, lead, None);
            assert!(arc.hit, "{speed} m/s at {deg}");
            let range = (x_exact - from[0]).abs();
            let tol = 2.0f32.max(0.02 * range) + lead;
            assert!((arc.end[0] - x_exact).abs() <= tol, "{speed} m/s at {deg}, {n} substeps: ended at {:?}, the parabola at {x_exact}", arc.end);
        }
        let band = Band { top_px: from[1], ceil_px: m.h as f32, kd_per_m: 0.5 };
        let dragged = matter_arc(&m, from, v, dt, 2, lead, Some(band));
        if deg > 0.0 {
            assert!((dragged.end[0] - from[0]).abs() < (x_exact - from[0]).abs(), "drag above {deg}");
        }
    }
}

/// A round fired up out of the world at full power: the arc ends on the world's edge, not met, and is drawn there.
#[test]
fn a_shot_leaving_the_world_ends_on_its_edge() {
    let mut play = Play::new(3).unwrap();
    play.at_scale(10.0).unwrap();
    let m = floor(0.15);
    let row = guns::index(&play.guns, "rifle").unwrap();
    let arc = play.preview(&m, row, (100.0, 60.0), 60f32.to_radians(), 1.0, None, 1.0 / 60.0);
    let on_edge = (arc.end[1] - m.h as f32).abs() < 1.0 || (arc.end[0] - m.w as f32).abs() < 1.0;
    assert!(!arc.hit && on_edge && arc.points.len() >= 2, "ended at {:?} after {} points, hit {}", arc.end, arc.points.len(), arc.hit);
}
