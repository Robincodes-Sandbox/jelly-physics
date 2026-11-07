use super::*;
use crate::{Cell, Props};
use jp_materials::Table;

struct Pool {
    table: Table,
    roof: bool,
}
impl Matter for Pool {
    fn table(&self) -> &Table {
        &self.table
    }
    fn size(&self) -> (i32, i32) {
        (80, 80)
    }
    fn pixel_m(&self) -> f32 {
        0.015
    }
    fn gravity_m_s2(&self) -> f32 {
        9.81
    }
    fn at(&self, x: i32, y: i32) -> Cell {
        Cell {
            kind: if x == 40 || (self.roof && y == 40) {
                Kind::Ground
            } else if y < 40 {
                Kind::Liquid
            } else {
                Kind::Empty
            },
            material: 1,
        }
    }
    fn props(&self, _: u16) -> Option<Props> {
        Some(Props { density_kg_m3: 1000.0, viscosity_pa_s: 0.001, ..Props::default() })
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
}

#[test]
fn small_bubbles_follow_stokes_and_larger_ones_satisfy_drag_balance() {
    for d in [0.00005, 0.0002, 0.0005, 0.001] {
        let v = rise_speed(d, 1000.0, 0.001, 9.81);
        let re = 1000.0 * v * d / 0.001;
        let stokes = (1000.0 - AIR_KG_M3) * 9.81 * d * d / 0.018;
        assert!((v * (1.0 + 0.15 * re.powf(0.687)) / stokes - 1.0).abs() < 1e-5);
        if d == 0.00005 {
            assert!((v / stokes - 1.0).abs() < 0.03);
        }
        println!("bubble {d:.6} m: {v:.6} m/s Re {re:.3}");
    }
    assert!(rise_speed(0.001, 1000.0, 1.0, 9.81) < rise_speed(0.001, 1000.0, 0.001, 9.81));
}

#[test]
fn shared_trails_rise_to_the_actual_surface_and_burst_only_there() {
    let pool = Pool { table: Table::builtin().unwrap(), roof: false };
    for diameter in [0.0057, 0.009, 0.040, 0.028, 0.001] {
        let mut b = Bubbles::default();
        b.trail(&pool, [20.0, 37.5], [25.0, 37.5], diameter);
        assert!(!b.rows.is_empty());
        let (y, v) = (b.rows[0].y, b.rows[0].rise_m_s);
        b.step(&pool, 1.0 / 60.0);
        assert!((b.rows[0].y - y - v / 60.0 / 0.015).abs() < 1e-5);
        for _ in 0..600 {
            b.step(&pool, 1.0 / 60.0);
        }
        assert!(b.rows.is_empty(), "all mover sizes reach the actual surface and pop");
    }
    let pool = Pool { table: Table::builtin().unwrap(), roof: true };
    let mut b = Bubbles::default();
    b.trail(&pool, [20.0, 39.5], [25.0, 39.5], 0.04);
    for _ in 0..120 {
        b.step(&pool, 1.0 / 60.0);
    }
    assert!(!b.rows.is_empty());
    assert!(b.rows.iter().all(|b| b.y < 40.0 && b.pop_s < 0.0), "ceiling blocks, never bursts through solid");
}

#[test]
fn swept_trails_skip_wall_cells_and_capacity_refusals_are_counted() {
    let pool = Pool { table: Table::builtin().unwrap(), roof: false };
    let mut b = Bubbles::default();
    b.trail(&pool, [35.0, 20.0], [45.0, 20.0], 0.04);
    assert!(b.rows.iter().all(|b| b.x.floor() != 40.0));
    for _ in 0..MAX_BUBBLES {
        b.trail(&pool, [10.0, 20.0], [20.0, 20.0], 0.04);
    }
    assert_eq!(b.rows.len(), MAX_BUBBLES);
    assert!(b.refused > 0);
}

#[test]
fn splitting_a_path_into_ticks_does_not_multiply_bubble_emission() {
    let pool = Pool { table: Table::builtin().unwrap(), roof: false };
    let (mut whole, mut split) = (Bubbles::default(), Bubbles::default());
    whole.trail(&pool, [10.0, 20.0], [30.0, 20.0], 0.04);
    for i in 0..200 {
        split.trail(&pool, [10.0 + i as f32 * 0.1, 20.0], [10.0 + (i + 1) as f32 * 0.1, 20.0], 0.04);
    }
    assert_eq!(whole.emitted, split.emitted);
    assert_eq!(whole.emitted, 8);
}
