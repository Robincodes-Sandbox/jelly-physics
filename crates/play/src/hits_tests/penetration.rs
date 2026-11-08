use super::*;

/// Lanz-Odermatt's long-rod fit (longrods.ch/peneq.php, the equation image, read 7 Nov 2026), tungsten: `P / L = a /
/// tanh(b0 + b1 L/D) sqrt(rho_p / rho_t) exp(-s^2 / v^2)`, `s^2 = (c0 + c1 BHN) BHN / rho_p`, rho kg/m3, v km/s.
/// Fitted to 148 tests at 3.9 % standard deviation, for L/D from 4 and BHN 150 to 500.
const LO_A: f32 = 0.921;
const LO_B0: f32 = 0.283;
const LO_B1: f32 = 0.0656;
const LO_C0: f32 = 138.0;
const LO_C1: f32 = -0.10;
/// Sintered tungsten heavy alloy, kg/m3 (Lanz-Odermatt's own range for tungsten penetrators is 17 000 to 19 300).
const TUNGSTEN_KG_M3: f32 = 17_600.0;
/// Brinell hardness of rolled homogeneous armour, the middle of the fit's range.
const RHA_BHN: f32 = 300.0;
/// How far the bodies' law may stray from the fit: a rigid nose against an eroding rod (docs/plans/hits.md).
const LO_BAND: f32 = 0.35;

fn lanz_odermatt_m(l_m: f32, d_m: f32, v_m_s: f32, rho_t: f32) -> f32 {
    let s2 = (LO_C0 + LO_C1 * RHA_BHN) * RHA_BHN / TUNGSTEN_KG_M3;
    let v = v_m_s * 1e-3;
    l_m * LO_A / (LO_B0 + LO_B1 * l_m / d_m).tanh() * (TUNGSTEN_KG_M3 / rho_t).sqrt() * (-s2 / (v * v)).exp()
}

/// The law a round bores a body by, with steel's own row (its density and `target_resistance_pa`) and nothing fitted
/// for bodies, goes as deep into steel as Lanz-Odermatt's long-rod fit has tungsten rods go into armour, within the band.
#[test]
fn a_rod_bores_steel_as_deep_as_lanz_odermatt_within_the_band() {
    let table = Table::builtin().unwrap();
    let steel = Props::of(&table, table.id("steel").unwrap().0).unwrap();
    assert!(steel.target_resistance_pa > 0.0);
    let d_m = 0.025;
    let calibre = std::f32::consts::FRAC_PI_4 * d_m * d_m;
    for ld in [15.0f32, 25.0] {
        for v in [1400.0f32, 1600.0, 1800.0] {
            let mass = TUNGSTEN_KG_M3 * calibre * ld * d_m;
            let ours = poncelet_depth_m(v, mass, calibre * GROUND_AREA, steel.density_kg_m3, steel.target_resistance_pa, CD_SOLID);
            let fit = lanz_odermatt_m(ld * d_m, d_m, v, steel.density_kg_m3);
            println!("L/D {ld} at {v} m/s: {:.0} mm against Lanz-Odermatt's {:.0} mm", ours * 1e3, fit * 1e3);
            assert!((ours / fit - 1.0).abs() <= LO_BAND, "L/D {ld} at {v} m/s: {ours} m against {fit} m");
        }
    }
}

/// The main gun's round over-matches a 6 cm plate: it leaves the far face along its line at the speed the law gives
/// for 6 cm of steel (to 1e-3), the plate takes exactly the momentum it lost (to 1e-3), and in an 18 cm plate it stops
/// at the law's closed-form depth (to a step). That plate is free and 19 kg, too light to stop a 4 kg round at 2.9
/// km/s to rest (ADR 0118): the round stays in it at the speed the two share, `m v0 / (m + M)` (to 1e-3), the plate
/// taking what it lost and moving as fast.
#[test]
fn the_main_gun_bores_a_plate_and_the_plate_takes_what_it_lost() {
    let steel = {
        let t = Table::builtin().unwrap();
        Props::of(&t, t.id("steel").unwrap().0).unwrap()
    };
    for (w_px, through) in [(4, true), (12, false)] {
        let (mut m, mut r, id) = plate(w_px);
        let (v0, kg) = (r.v[0], r.mass_kg);
        let area = std::f32::consts::FRAC_PI_4 * r.diameter_m * r.diameter_m * GROUND_AREA;
        let before = body_p(&m.bodies, id);
        let mut out = Strike::default();
        let met = meet(&mut m, &mut Draws::new(3), &mut r, 1.0 / 60.0, &mut out).expect("the plate is met");
        let after = body_p(&m.bodies, id);
        let took = [after[0] - before[0], after[1] - before[1]];
        let lost = [f64::from(kg * (v0 - r.v[0])), f64::from(kg * -r.v[1])];
        assert!(met.taken && met.body == id);
        for k in 0..2 {
            assert!((took[k] - lost[k]).abs() <= 1e-3 * lost[0].abs(), "axis {k}: the plate took {} of {} N s", took[k], lost[k]);
        }
        let thick = w_px as f32 * m.s;
        if through {
            let law = poncelet_speed(v0, thick, kg, area, steel.density_kg_m3, steel.target_resistance_pa, CD_SOLID);
            assert!(!met.stopped && (met.bored_m - thick).abs() <= 1e-4, "bored {} m of {thick}", met.bored_m);
            assert!((r.v[0] / law - 1.0).abs() <= 1e-3 && r.v[1] == 0.0, "left at {:?} m/s, the law {law}", r.v);
            assert!(r.x >= (3.0 + thick) / m.s, "it left the plate at {} px", r.x);
        } else {
            let depth = poncelet_depth_m(v0, kg, area, steel.density_kg_m3, steel.target_resistance_pa, CD_SOLID);
            let plate_kg = m.bodies.get(id).unwrap().0.mass.mass_kg as f32;
            let shared = kg * v0 / (kg + plate_kg);
            let plate_v = (after[0] / f64::from(plate_kg)) as f32;
            assert!(met.stopped && (r.v[0] / shared - 1.0).abs() <= 1e-3 && r.v[1].abs() <= 1e-3 * shared, "stopped at {:?} m/s, shared {shared}", r.v);
            assert!((plate_v / shared - 1.0).abs() <= 1e-3, "the plate moves at {plate_v} m/s, shared {shared}");
            assert!((met.bored_m - depth).abs() <= m.s / 2.0, "stopped after {} m, the law {depth}", met.bored_m);
        }
        println!("{} cm plate: in at {v0:.0} m/s, out at {:.0}, bored {:.3} m, took {:.1} N s", thick * 100.0, r.v[0], met.bored_m, took[0]);
    }
}

/// The same round meeting the plate's face at 5 degrees, under `GLANCE_DEG`, glances off it: nothing bored, the round
/// turned away, and the plate still takes what it lost.
#[test]
fn a_round_glances_off_steel_it_meets_under_the_glance_angle() {
    let (mut m, mut r, id) = plate(4);
    let speed = r.v[0];
    let a = 5.0f32.to_radians();
    // Down the plate's left face, from above it, closing on it at 5 degrees.
    (r.x, r.y, r.v) = (3.0 / m.s - 20.0 * a.tan() - 0.25, 1.1 / m.s, [speed * a.sin(), -speed * a.cos()]);
    let before = body_p(&m.bodies, id);
    let met = meet(&mut m, &mut Draws::new(3), &mut r, 1.0 / 60.0, &mut Strike::default()).expect("the face is met");
    let after = body_p(&m.bodies, id);
    assert!(!met.stopped && met.bored_m == 0.0, "{met:?}");
    assert!(r.v[0] < 0.0, "turned away from the face: {:?}", r.v);
    assert!((after[0] - before[0] - f64::from(met.p_ns[0])).abs() <= 1e-3 * f64::from(met.p_ns[0].abs()));
}

/// The laser held on the plate from 1 m off: every ray stops at its face, the plate's steel absorbing by its
/// emissivity and reflecting the rest, and the slab's share of the beam is all accounted for (to 1e-9).
#[test]
fn the_laser_stops_at_a_body_and_books_what_it_absorbs() {
    let (mut m, _, _) = plate(4);
    let mut play = Play::new(7).unwrap();
    let (power_w, d_m, dt) = (play.laser.row.power_w, play.laser.row.diameter_mm * 1e-3, 1.0 / 60.0);
    let from = (2.0 / m.s, 0.75 / m.s);
    let shot = play.laser.fire(&mut m, from, 0.0, power_w, d_m, None, 0.0, dt);
    let face = 3.0 / m.s;
    assert!(shot.rays.iter().all(|r| r[2] >= face && r[2] < face + 1.0), "rays stopped at {:?}", shot.rays);
    let g = play.laser.ledger;
    let e = f64::from(Props::of(&m.table, m.table.id("steel").unwrap().0).unwrap().emissivity);
    assert!((g.body_j - e * g.slab_j).abs() <= 1e-9 * g.slab_j && g.body_j > 0.0);
    assert!((g.body_j + g.reflected_j - g.slab_j).abs() <= 1e-9 * g.slab_j);
    println!("laser {power_w} W: the plate absorbed {:.1} J of the slab's {:.1} J this tick", g.body_j, g.slab_j);
}
