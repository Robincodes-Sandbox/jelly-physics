//! Resolved coatings change contact, not material identity or mass ownership.
use jp_play::impact::{Coating, LiquidContact, SurfaceCapture, SurfaceContact, coating, liquid_exchange, surface_exchange, wet_stokes};
use jp_play::object::{Motion, Projectile};
use jp_play::{Matter, Play};
use jp_world::{FLAG_ANCHORED, Pixel};

#[allow(dead_code)]
#[path = "objects/grid.rs"]
mod grid;
use grid::{DT, Grid};

#[test]
fn wet_restitution_is_below_dry_and_low_stokes_has_no_rebound() {
    let mass = 0.23;
    let radius = 0.02;
    let mut rebound = Vec::new();
    for mu in [None, Some(7.4), Some(1e5)] {
        let st = surface_exchange(SurfaceContact {
            v: [10.0, -76.0],
            normal: [0.0, 1.0],
            mass_kg: mass,
            diameter_m: 2.0 * radius,
            restitution: 0.6,
            friction_mu: 0.4,
            coating: mu.map(|mu| Coating { material: 1, depth_m: 0.015, viscosity_pa_s: mu }),
        });
        assert!(st.velocity_m_s[0].hypot(st.velocity_m_s[1]) <= 10.0f32.hypot(76.0));
        assert_eq!(st.captured, mu == Some(1e5));
        rebound.push(st.velocity_m_s[1]);
    }
    assert!(rebound[0] > rebound[1] && rebound[1] > 0.0 && rebound[2] == 0.0, "{rebound:?}");
    assert!((wet_stokes(mass, 76.0, radius, 7.4) - 313.291_5).abs() < 0.001);
    println!("normal rebound dry/honey/tar: {rebound:?} m/s");
}

#[test]
fn low_reynolds_drag_retains_the_stokes_limit_without_a_viscosity_floor() {
    let mass = 0.23;
    let diameter = 0.04;
    let area = std::f32::consts::PI * diameter * diameter / 4.0;
    let speed = 0.001;
    let dt = 1e-6;
    for mu in [1e4, 1e5] {
        let answer = liquid_exchange(LiquidContact {
            speed_m_s: speed,
            distance_m: speed * dt,
            mass_kg: mass,
            diameter_m: diameter,
            area_m2: area,
            density_kg_m3: 1000.0,
            viscosity_pa_s: mu,
            tumbling: false,
            near_surface: false,
        });
        let expected = speed * (-3.0 * std::f32::consts::PI * mu * diameter / mass * dt).exp();
        assert!((answer.speed_m_s - expected).abs() < 1e-9);
        assert!(answer.lost_j >= 0.0);
    }
}

fn wall(m: &mut Grid, name: &str, x0: i32, x1: i32) {
    let material = m.table.id(name).unwrap();
    for y in 0..200 {
        for x in x0..x1 {
            m.world.set_pixel(x, y, Pixel { material, flags: FLAG_ANCHORED, ..Pixel::default() });
        }
    }
}

#[test]
fn coating_reads_its_actual_run_and_counts_an_exhausted_depth() {
    let mut m = Grid::new();
    wall(&mut m, "steel", 100, 110);
    wall(&mut m, "tar", 97, 100);
    let r = coating(&m, [100.5, 100.5], [-1.0, 0.0]);
    assert!(!r.exhausted);
    assert!((r.coating.unwrap().depth_m - 3.0 * m.pixel_m()).abs() < 1e-7);
    wall(&mut m, "tar", 60, 100);
    let r = coating(&m, [100.5, 100.5], [-1.0, 0.0]);
    assert!(r.exhausted && r.coating.is_none());
}

#[test]
fn resolved_wall_contact_reads_the_coating_and_captures_only_the_viscous_case() {
    use jp_play::impact::{ContactStrike, object_strike};
    use jp_play::{Draws, Impacts};
    let mut rebound = Vec::new();
    for coat in [None, Some("honey"), Some("tar")] {
        let mut m = Grid::new();
        wall(&mut m, "steel", 100, 110);
        if let Some(coat) = coat {
            wall(&mut m, coat, 97, 100);
        }
        let st = object_strike(
            &mut m,
            &mut Impacts::default(),
            &mut Draws::new(1),
            ContactStrike { at_px: [100.5, 100.5], v: [76.0, 0.0], mass_kg: 0.23, area_m2: 0.001, distance_m: 0.001, diameter_m: 0.04, near_surface: false },
        );
        assert_eq!(st.capture.is_some(), coat == Some("tar"));
        assert_eq!(st.film_exhausted, 0);
        rebound.push(st.end[2]);
    }
    assert!(rebound[0] < rebound[1] && rebound[1] < 0.0 && rebound[2] == 0.0, "{rebound:?}");
}

#[test]
fn captured_flight_dissipates_motion_and_releases_when_the_coating_is_erased() {
    let mut m = Grid::new();
    m.settings.gravity_m_s2 = 0.0;
    wall(&mut m, "steel", 100, 110);
    wall(&mut m, "tar", 97, 100);
    let mut play = Play::new(1).unwrap();
    let gun = play.guns.iter().position(|g| g.name == "launcher").unwrap();
    play.guns[gun].fuse_s = Some(100.0);
    play.guns[gun].object.as_mut().unwrap().self_destruct_s = 100.0;
    let mut p = Projectile::new(&m, &play.guns[gun], 0.0).unwrap();
    let Motion::Flight(mask) = &p.motion else { panic!() };
    let centre = 100.0 - (mask.w as f32 - p.mass.com_m[0] as f32 / m.pixel_m());
    let initial_j = 0.5 * p.mass.mass_kg + 0.5 * p.mass.inertia_kg_m2 * 0.2f64.powi(2);
    let initial_l = p.mass.inertia_kg_m2 * 0.2;
    p.spin_rad_s = 0.2;
    p.contact.film = Some(SurfaceCapture { at_px: [100.5 - centre, 0.0], normal: [-1.0, 0.0] });
    play.fire(gun, centre, 100.5, 0.0);
    let n = &mut play.flight.nades[0];
    n.v = [0.0, -1.0];
    n.object = Some(p);
    play.fly(&mut m, DT);
    let p = play.flight.nades[0].object.as_ref().unwrap();
    assert!(p.contact.film.is_some() && matches!(p.motion, Motion::Flight(_)));
    assert!((p.contact.shear_loss_j - initial_j).abs() < 1e-6);
    assert!((p.contact.wall_impulse_n_s[1] + 0.23).abs() < 1e-6);
    assert!((p.contact.wall_spin_impulse_kg_m2_s - initial_l).abs() < 1e-9);
    assert_eq!(p.remaining_units, 230_000_000);
    for y in 0..200 {
        for x in 97..100 {
            m.world.set_pixel(x, y, Pixel::default());
        }
    }
    play.fly(&mut m, DT);
    let p = play.flight.nades[0].object.as_ref().unwrap();
    assert!(p.contact.film.is_none() && matches!(p.motion, Motion::Coupled(_)));
    assert_eq!(play.flight.source_units, play.flight.owned_units());
}
