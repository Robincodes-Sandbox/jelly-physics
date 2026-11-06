//! ADR 0096: mask contact replaces the former point's fixed embed/seat tests.
use jp_bodies::{Bodies, Mask, MassProps, Pose};
use jp_materials::{Family, Settings, Table};
use jp_play::impact::{ContactStrike, object_strike, poncelet_depth_m};
use jp_play::object::{Fuze, Motion};
use jp_play::{Cell, Draws, Flown, Impacts, Kind, Matter, Play, Props};
use jp_world::{FLAG_ANCHORED, Pixel, World};

const DT: f32 = 1.0 / 60.0;

struct Grid {
    table: Table,
    settings: Settings,
    world: World,
    bodies: Bodies,
    thermal_k: f32,
    heat_j: f64,
    width: i32,
}

impl Grid {
    fn new() -> Self {
        Self {
            table: Table::builtin().unwrap(),
            settings: Settings { pixel_size_m: 0.015, ..Settings::builtin().unwrap() },
            world: World::default(),
            bodies: Bodies::default(),
            thermal_k: 293.15,
            heat_j: 0.0,
            width: 2000,
        }
    }
    fn floor(&mut self, name: &str, height: i32) {
        let material = self.table.id(name).unwrap();
        for y in 0..height {
            for x in 0..self.width {
                self.world.set_pixel(x, y, Pixel { material, flags: FLAG_ANCHORED, ..Pixel::default() });
            }
        }
    }
    fn rigid_step(&mut self) {
        self.bodies.step(&self.world, &self.table, &self.settings, DT);
    }
}

impl Matter for Grid {
    fn table(&self) -> &Table {
        &self.table
    }
    fn size(&self) -> (i32, i32) {
        (self.width, 1000)
    }
    fn pixel_m(&self) -> f32 {
        self.settings.pixel_size_m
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
    fn calm_m_s(&self) -> f32 {
        7.2
    }
    fn body_insert(&mut self, mask: Mask, p: Pose) -> Result<u32, Mask> {
        let id = self.bodies.next_id();
        self.bodies.restore(&self.table, &self.settings, id, mask, p).unwrap();
        Ok(id)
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
    fn thermal_exchange(&mut self, r: jp_play::object::ThermalRequest) -> jp_play::object::ThermalReply {
        let q = (self.thermal_k - r.casing_k) * r.conductance_dt_j_k.min(r.capacity_j_k * 10000.0 / (r.capacity_j_k + 10000.0));
        self.heat_j -= f64::from(q);
        self.thermal_k -= q / 10000.0;
        jp_play::object::ThermalReply { received_j: q, submitted: true, wind_m_s: [0.0; 2], has_wind: true }
    }
}

fn play() -> (Play, usize) {
    let p = Play::new(1).unwrap();
    let k = p.guns.iter().position(|g| g.name == "launcher").unwrap();
    (p, k)
}

#[test]
fn mask_mass_and_forward_centre_are_derived_and_handover_has_one_owner() {
    let mut m = Grid::new();
    let (mut p, k) = play();
    p.guns[k].speed_m_s = 3.0;
    p.fire(k, 100.0, 300.0, 0.0);
    p.fly(&mut m, DT);
    let n = &p.flight.nades[0];
    let o = n.object.as_ref().unwrap();
    let Motion::Coupled(id) = o.motion else { panic!("calm round never transferred") };
    assert_eq!(o.handovers, 1);
    let mask = &m.bodies.get(id).unwrap().0.mask;
    assert_eq!(mask.total_units(), Some(230_000_000));
    assert_eq!(o.remaining_units, 230_000_000);
    assert!((o.mass.mass_kg - 0.23).abs() < 1e-12);
    assert!(o.mass.com_m[0] > f64::from(mask.w as f32 * m.pixel_m()) / 2.0, "mass {:?} mask {}x{} px {}", o.mass, mask.w, mask.h, m.pixel_m());
    assert_eq!(m.bodies.len(), 1);
    assert!((n.v[0] - 3.0).abs() < 0.1);
}

#[test]
fn refused_mask_capacity_keeps_its_integer_mass_accounted() {
    let mut m = Grid::new();
    m.settings.pixel_size_m = 1e-6;
    let (mut p, k) = play();
    p.fire(k, 100.0, 300.0, 0.0);
    p.fly(&mut m, DT);
    assert!(p.flight.nades.is_empty());
    assert_eq!(p.flight.refused_objects, 1);
    assert_eq!(p.flight.retired_units, 230_000_000);
}

#[test]
fn intact_contact_depth_matches_poncelet_for_two_materials_and_two_speeds() {
    for ground in ["packed sand", "packed soil"] {
        for speed in [76.0f32, 241.0] {
            let mut m = Grid::new();
            m.floor(ground, 20);
            let props = m.props(m.table.id(ground).unwrap().0).unwrap();
            let area = std::f32::consts::FRAC_PI_4 * 0.04f32.powi(2);
            let expected = poncelet_depth_m(speed, 0.23, area, props.density_kg_m3, props.impact_pa, 1.0);
            let mut v = speed;
            let mut depth = 0.0;
            let mut spent = 0.0;
            let (mut impacts, mut draws) = (Impacts::default(), Draws::new(1));
            // Constant material coefficients; reset the target pixel after each energy handover.
            for _ in 0..1024 {
                let dl = (expected - depth).clamp(0.0, expected / 512.0);
                if dl == 0.0 || v < 0.01 {
                    break;
                }
                let material = m.table.id(ground).unwrap();
                for y in 8..=12 {
                    for x in 8..=12 {
                        m.world.set_pixel(x, y, Pixel { material, flags: FLAG_ANCHORED, ..Pixel::default() });
                    }
                }
                let st = object_strike(
                    &mut m,
                    &mut impacts,
                    &mut draws,
                    ContactStrike { at_px: [10.5, 10.5], v: [v, 0.0], mass_kg: 0.23, area_m2: area, distance_m: dl },
                );
                spent += st.spent_j;
                v = st.end[2].hypot(st.end[3]);
                depth += dl;
            }
            assert!((depth - expected).abs() <= expected / 500.0, "{ground} {speed}: {depth} vs {expected}");
            assert!((spent / (0.5 * 0.23 * speed * speed) - 1.0).abs() < 0.001);
        }
    }
}

#[test]
fn calm_grenade_contacts_arm_the_fuze_and_rest_depends_on_launch_motion() {
    let mut rests = Vec::new();
    for (speed, angle) in [(2.0, 0.0), (4.0, 0.4)] {
        let mut m = Grid::new();
        m.floor("steel", 20);
        let (mut p, k) = play();
        p.guns[k].speed_m_s = speed;
        p.guns[k].fuse_s = Some(10.0);
        p.guns[k].object.as_mut().unwrap().self_destruct_s = 20.0;
        p.fire(k, 100.0, 35.0, angle);
        for _ in 0..300 {
            p.fly(&mut m, DT);
            m.rigid_step();
        }
        let n = &p.flight.nades[0];
        assert!(n.armed && n.object.as_ref().unwrap().contacted);
        assert_eq!(n.object.as_ref().unwrap().handovers, 1);
        assert!(n.y >= 20.0 && n.y < 25.0, "rest y {}", n.y);
        rests.push(n.x);
    }
    assert!((rests[1] - rests[0]).abs() > 2.0, "identical rest {rests:?}");
}

#[test]
fn superquick_fires_on_touch_and_delay_uses_physical_time() {
    let mut delays = Vec::new();
    for fuze in [Fuze::Superquick, Fuze::Delay] {
        let mut m = Grid::new();
        m.floor("packed soil", 40);
        let (mut p, k) = play();
        p.guns[k].frags = 0;
        let row = p.guns[k].object.as_mut().unwrap();
        row.fuze = fuze;
        row.delay_s = 0.01;
        p.fire(k, 100.0, 60.0, -std::f32::consts::FRAC_PI_2);
        let mut age = 0.0;
        let mut contact = None;
        let mut blast = None;
        for _ in 0..200 {
            for f in p.fly(&mut m, DT) {
                if let Flown::Blast { at, .. } = f {
                    blast = Some(at);
                }
            }
            if let Some(n) = p.flight.nades.first() {
                age = n.age_s;
                if n.object.as_ref().unwrap().contacted {
                    contact.get_or_insert(age);
                }
            }
            if blast.is_some() {
                break;
            }
            m.rigid_step();
        }
        assert!(blast.is_some());
        if fuze == Fuze::Superquick {
            assert!(contact.is_none());
        } else {
            assert!((p.flight.object_samples[0].contact_s - 0.01).abs() < 1e-6, "sample {:?}, age {age}, contact {contact:?}", p.flight.object_samples[0]);
        }
        assert_eq!(p.flight.burst_units, 230_000_000);
        assert!(m.bodies.is_empty());
        delays.push(blast.unwrap()[1]);
    }
    assert!(delays[1] < delays[0], "delay {delays:?}");
}

#[test]
fn filler_heating_conserves_energy_and_cookoff_bypasses_arming() {
    let mut m = Grid::new();
    m.thermal_k = 1500.0;
    let (mut p, k) = play();
    p.guns[k].speed_m_s = 0.0;
    let row = p.guns[k].object.as_mut().unwrap();
    row.arming_m = 100.0;
    row.self_destruct_s = 100.0;
    p.fire(k, 100.0, 300.0, 0.0);
    let mut burst = false;
    for _ in 0..3000 {
        for f in p.fly(&mut m, DT) {
            burst |= matches!(f, Flown::Blast { .. });
        }
        if burst {
            break;
        }
        let o = p.flight.nades[0].object.as_ref().unwrap();
        let heat = o.mass.mass_kg * (0.6 * 500.0 * f64::from(o.casing_k - 293.15) + 0.4 * 1000.0 * f64::from(o.filler_k - 293.15));
        assert!((heat + m.heat_j).abs() < 0.5, "body {heat}, environment {}", m.heat_j);
    }
    assert!(burst, "filler never reached cookoff");
}
