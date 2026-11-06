use jp_bodies::{Bodies, Mask, MassProps, Pose};
use jp_materials::{Family, Settings, Table};
use jp_play::{Cell, Kind, Matter, Props};
use jp_world::{FLAG_ANCHORED, Pixel, World};

pub(crate) const DT: f32 = 1.0 / 60.0;

pub(crate) struct Grid {
    pub(crate) table: Table,
    pub(crate) settings: Settings,
    pub(crate) world: World,
    pub(crate) bodies: Bodies,
    pub(crate) thermal_k: f32,
    pub(crate) heat_j: f64,
    pub(crate) width: i32,
    pub(crate) pushed: Vec<[f32; 2]>,
}

impl Grid {
    pub(crate) fn new() -> Self {
        Self {
            table: Table::builtin().unwrap(),
            settings: Settings { pixel_size_m: 0.015, ..Settings::builtin().unwrap() },
            world: World::default(),
            bodies: Bodies::default(),
            thermal_k: 293.15,
            heat_j: 0.0,
            width: 2000,
            pushed: Vec::new(),
        }
    }
    pub(crate) fn floor(&mut self, name: &str, height: i32) {
        let material = self.table.id(name).unwrap();
        for y in 0..height {
            for x in 0..self.width {
                self.world.set_pixel(x, y, Pixel { material, flags: FLAG_ANCHORED, ..Pixel::default() });
            }
        }
    }
    pub(crate) fn rigid_step(&mut self) {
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
    fn push(&mut self, _: i32, _: i32, dv: [f32; 2], _: u8) -> bool {
        self.pushed.push(dv);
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
