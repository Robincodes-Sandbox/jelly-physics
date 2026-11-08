//! Cases (ADR 0018): small worlds with a setup, parameters and expected outcomes, written as data in
//! `data/cases/*.toml`. Every case is recorded the same way: the default series, its own, a film in two views and its
//! verdicts. Parameters are overridden by key, so a case can switch a mechanism off or sweep a value without code.

pub mod air_look;
#[cfg(feature = "gpu")]
pub mod coupled;
#[cfg(feature = "gpu")]
pub mod flats;
pub mod flats_measure;
pub mod measure;
pub mod out;
pub mod run;
#[cfg(feature = "gpu")]
pub mod solver_log;

use crate::scenes::WALL;
use jp_materials::{MATERIALS_TOML, SETTINGS_TOML, Settings, Table};
use jp_sim::{Command, Launch, PixelRect, Stamped};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CaseFile {
    case: Vec<Case>,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Case {
    pub id: String,
    pub category: String,
    pub title: String,
    /// The law, or the reason for the expectations, in a sentence or two.
    pub about: String,
    #[serde(default = "default_pixel")]
    pub pixel_m: f32,
    /// The world scale `jp cases --scale` ran it at (pixel-game-4#218): its pixel and the play pixel both that many
    /// times the metres. Not for case files.
    #[serde(skip, default = "default_scale")]
    pub scale: f32,
    /// Inside the walls, in pixels. Walls are rock, WALL thick, on the floor and both sides. In a flats case with the
    /// `floor` setup, the basin in the middle of each flat and its rock sides' height (the whole box by default).
    #[serde(default = "default_world")]
    pub world: [i32; 2],
    #[serde(default)]
    pub lid: bool,
    pub seconds: f64,
    /// Series samples a second; the film keeps one frame per sample.
    #[serde(default = "default_rate")]
    pub sample_hz: f64,
    /// Overrides by key: "matter.elastic_cfl" for a setting, "sand.youngs_modulus_pa" for a material.
    #[serde(default)]
    pub set: BTreeMap<String, toml::Value>,
    /// One case per value of one key; ids get "/key=value".
    #[serde(default)]
    pub sweep: Option<Sweep>,
    #[serde(default, rename = "do")]
    pub actions: Vec<Action>,
    #[serde(default)]
    pub series: Vec<SeriesSpec>,
    #[serde(default)]
    pub expect: Vec<Expect>,
    /// Matter on the GPU solver (`jp cases --gpu`), settling off; the id gets "/gpu".
    #[serde(skip)]
    pub gpu: bool,
    /// Judges a mechanism only the GPU path has (ADR 0035): run with `--gpu` only.
    #[serde(default)]
    pub gpu_only: bool,
    /// Flats (ADR 0059): this many sandboxes stacked in depth, run on the live GPU path at the viewer's canvas with
    /// the 3D look on. Actions take `flat`; measures take `flat` (`flats_measure.rs`).
    pub flats: Option<u32>,
    /// The flats' start: "island" (the viewer's `?flats=k`) or "floor" (a bare floor and a sea `sea_px` deep in each).
    #[serde(default = "default_setup")]
    pub setup: String,
    /// The floor's sea, rows of each flat's own pixels.
    #[serde(default = "default_sea")]
    pub sea_px: i32,
    /// Liquid crossing between the flats (ADR 0050 stage C), on as in the viewer.
    #[serde(default = "yes")]
    pub cross: bool,
    /// The 3D look, on as in the viewer; off draws the flats as cards and the look's measures are NaN.
    #[serde(default = "yes")]
    pub depth_look: bool,
    /// Flats cases: the speed at which the runner stops, m/s (60 unless set). Raised only for a case that sets off an
    /// impact known to splash past it for a few ticks, as a full-pressure hose does; the viewer's own instant guard
    /// is 200.
    pub vmax_stop: Option<f32>,
    /// Bodies coupled to the matter on the live GPU path as the viewer runs them (`coupled.rs`, pixel-game-4#240):
    /// fills are loose matter placed on the GPU, bodies are made on the CPU, and only body measures are taken.
    #[serde(default)]
    pub coupled: bool,
}

fn default_scale() -> f32 {
    1.0
}

fn default_pixel() -> f32 {
    0.015
}
fn default_rate() -> f64 {
    20.0
}
fn default_world() -> [i32; 2] {
    [crate::scenes::SANDBOX_W, crate::scenes::SANDBOX_H]
}
fn default_setup() -> String {
    "island".into()
}
fn default_sea() -> i32 {
    12
}
fn yes() -> bool {
    true
}

#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Sweep {
    pub key: String,
    pub values: Vec<toml::Value>,
}

/// One command at a time in seconds. Coordinates are inside the walls: (0, 0) is the inner bottom-left pixel.
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(deny_unknown_fields)]
pub struct Action {
    #[serde(default)]
    pub at: f64,
    pub fill: Option<String>,
    pub body: Option<String>,
    /// A spout [x, y, width] pouring this material.
    pub pour: Option<String>,
    pub spout: Option<[i32; 3]>,
    pub rows_per_s: Option<f32>,
    pub for_s: Option<f64>,
    #[serde(default)]
    pub erase: bool,
    /// A steady force [fx, fy] in newtons at `point`, for `for_s`.
    pub push: Option<[f32; 2]>,
    pub point: Option<[f32; 2]>,
    /// x0, y0, x1, y1, end exclusive.
    pub rect: Option<[i32; 4]>,
    /// A body's launch: [vx, vy] in m/s and spin in rad/s. On a `fill` of loose matter, the velocity it is thrown at.
    pub v: Option<[f32; 2]>,
    pub spin: Option<f32>,
    /// The heat tool [x, y, width] in pixels, held for `for_s` (ADR 0048): the GPU's, not a command. GPU cases only.
    pub warm: Option<[f32; 3]>,
    /// The fire brush [x, y, width] in pixels, held for `for_s` (ADR 0074). GPU cases only.
    pub light: Option<[f32; 3]>,
    /// An igniter [x, y, width] in pixels, held for `for_s` (#154): a pilot flame, the air in the brush held at
    /// `heat.pilot_c`, and the heat tool at its high setting (a propane torch) on the surface under it. GPU cases only.
    pub pilot: Option<[f32; 3]>,
    /// Flats cases: the flat the action is aimed at, 0 the front. A `pour` there is the viewer's nozzle at `x`, a share
    /// of the frame's width, and `y`, a share of its height from the bottom, `width` world pixels wide; a `fill` is a
    /// rect in that flat's own pixels inside its walls.
    pub flat: Option<u32>,
    pub x: Option<f32>,
    pub y: Option<f32>,
    pub width: Option<u32>,
    /// Flats cases: a `pour` as the hose (ADR 0051), its pressure over the air in Pa (clamped to the hose's range)
    /// and its aim in degrees from straight down, positive toward +x.
    pub pressure_pa: Option<f32>,
    pub aim_deg: Option<f32>,
    /// A drawn shape of this material (ADR 0106): a `circle` [cx, cy, r] or a `polygon` of [x, y] in pixels, or the
    /// `rect`; packed to `compact` [centre, edge] as shares of the row's range, at `temp_c` [centre, edge]; `hang` lays
    /// it as held ground.
    pub shape: Option<String>,
    pub circle: Option<[f32; 3]>,
    pub polygon: Option<Vec<[f32; 2]>>,
    pub compact: Option<[f32; 2]>,
    pub temp_c: Option<[f32; 2]>,
    #[serde(default)]
    pub hang: bool,
    /// The eraser over `rect`, and then what lost its hold falls (`Command::Cut`).
    #[serde(default)]
    pub cut: bool,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct SeriesSpec {
    pub name: String,
    pub measure: String,
    pub material: Option<String>,
    /// x0, y0, x1, y1 inside the walls.
    pub region: Option<[i32; 4]>,
    /// Which body, in creation order, for body measures.
    pub body: Option<usize>,
    /// This series minus an earlier one, sample by sample.
    pub minus: Option<String>,
    /// Flats cases: the flat measured, 0 the front; all of them where omitted.
    pub flat: Option<u32>,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Expect {
    pub series: String,
    /// max, min, mean, last, span (max - min), or settle (the time from which the series stays at or below `below`).
    pub reduce: String,
    pub from: Option<f64>,
    pub to: Option<f64>,
    pub below: Option<f64>,
    pub range: [f64; 2],
    /// speed, look, law or conservation: Robin's order of priority (2026-10-05) is speed, look, accuracy.
    pub kind: String,
    pub basis: String,
    /// "key=value": judged only in a variant with that override, as a sweep's sleeping run.
    pub when: Option<String>,
}

impl Case {
    /// The case and its sweep variants, each with its overrides applied to the id.
    pub fn expand(&self) -> Vec<Case> {
        let Some(sw) = &self.sweep else { return vec![self.clone()] };
        sw.values
            .iter()
            .map(|v| {
                let mut c = self.clone();
                c.sweep = None;
                c.set.insert(sw.key.clone(), v.clone());
                c.id = format!("{}/{}={}", self.id, sw.key, toml_text(v));
                c
            })
            .collect()
    }

    /// Settings and table with the overrides applied; the overrides go through the same parser as the data files, so
    /// an unknown key or a wrong type is an error, not a silent default.
    pub fn data(&self) -> Result<(Table, Settings), String> {
        let (mut settings, mut materials) = (SETTINGS_TOML.to_string(), MATERIALS_TOML.to_string());
        for (k, v) in &self.set {
            let (head, key) = k.split_once('.').ok_or(format!("{}: override {k} needs section.key", self.id))?;
            let text = toml_text(v);
            if head == "settings" {
                settings = set_key(&settings, None, key, &text).ok_or(format!("{}: no setting {key}", self.id))?;
            } else if settings.lines().any(|l| l.trim() == format!("[{head}]")) {
                settings = set_key(&settings, Some(&format!("[{head}]")), key, &text).ok_or(format!("{}: no setting {k}", self.id))?;
            } else {
                materials = set_key(&materials, Some(&format!("name = \"{head}\"")), key, &text).ok_or(format!("{}: no material key {k}", self.id))?;
            }
        }
        let mut s = Settings::parse(&settings).map_err(|e| format!("{}: {e}", self.id))?;
        s.pixel_size_m = self.pixel_m;
        s.play_pixel_m *= self.scale;
        Ok((Table::parse(&materials).map_err(|e| format!("{}: {e}", self.id))?, s))
    }

    /// The heat tool's holds: the first tick and the tick past the last, its centre x, y and radius, m.
    pub fn warms(&self, tick_hz: u32) -> Vec<(u64, u64, [f32; 3])> {
        let (hz, s, w) = (f64::from(tick_hz), self.pixel_m, WALL as f32);
        let tick = |t: f64| (t * hz).round() as u64;
        self.actions
            .iter()
            .filter_map(|a| a.warm.map(|[x, y, d]| (tick(a.at), tick(a.at + a.for_s.unwrap_or(1.0)), [(x + w) * s, (y + w) * s, 0.5 * d * s])))
            .collect()
    }

    /// The igniter's holds, as `warms`.
    pub fn pilots(&self, tick_hz: u32) -> Vec<(u64, u64, [f32; 3])> {
        let (hz, s, w) = (f64::from(tick_hz), self.pixel_m, WALL as f32);
        let tick = |t: f64| (t * hz).round() as u64;
        self.actions
            .iter()
            .filter_map(|a| a.pilot.map(|[x, y, d]| (tick(a.at), tick(a.at + a.for_s.unwrap_or(1.0)), [(x + w) * s, (y + w) * s, 0.5 * d * s])))
            .collect()
    }

    /// The fire brush's holds, as `warms`.
    pub fn lights(&self, tick_hz: u32) -> Vec<(u64, u64, [f32; 3])> {
        let (hz, s, w) = (f64::from(tick_hz), self.pixel_m, WALL as f32);
        let tick = |t: f64| (t * hz).round() as u64;
        self.actions
            .iter()
            .filter_map(|a| a.light.map(|[x, y, d]| (tick(a.at), tick(a.at + a.for_s.unwrap_or(1.0)), [(x + w) * s, (y + w) * s, 0.5 * d * s])))
            .collect()
    }

    /// The commands: walls first, then the actions, stamped with their ticks.
    pub fn commands(&self, table: &Table, tick_hz: u32) -> Result<Vec<Stamped>, String> {
        let [w, h] = self.world;
        let rock = table.id("rock").ok_or("no rock")?;
        let wall = |x0, y0, x1, y1| Stamped { tick: 0, command: Command::Fill { material: rock, rect: PixelRect { x0, y0, x1, y1 } } };
        let mut out = vec![wall(0, 0, w + 2 * WALL, WALL), wall(0, WALL, WALL, WALL + h), wall(w + WALL, WALL, w + 2 * WALL, WALL + h)];
        if self.lid {
            out.push(wall(0, WALL + h, w + 2 * WALL, 2 * WALL + h));
        }
        let hz = f64::from(tick_hz);
        for a in &self.actions {
            let tick = (a.at * hz).round() as u64;
            let mat = |n: &str| table.id(n).ok_or(format!("{}: no material {n}", self.id));
            let rect = || {
                a.rect
                    .map(|[x0, y0, x1, y1]| PixelRect { x0: x0 + WALL, y0: y0 + WALL, x1: x1 + WALL, y1: y1 + WALL })
                    .ok_or(format!("{}: action needs rect", self.id))
            };
            let s = self.pixel_m;
            let command = if let Some(n) = &a.fill {
                let fill = Command::Fill { material: mat(n)?, rect: rect()? };
                match a.v {
                    // Thrown as it is placed: the fill, then the throw of what it made.
                    Some([vx_m_s, vy_m_s]) => {
                        out.push(Stamped { tick, command: fill });
                        Command::Throw { rect: rect()?, vx_m_s, vy_m_s }
                    }
                    None => fill,
                }
            } else if let Some(n) = &a.body {
                let [vx, vy] = a.v.unwrap_or([0.0, 0.0]);
                Command::Body { material: mat(n)?, rect: rect()?, launch: Launch { vx_m_s: vx, vy_m_s: vy, spin_rad_s: a.spin.unwrap_or(0.0) } }
            } else if let Some(n) = &a.pour {
                let [x, y, width] = a.spout.ok_or(format!("{}: pour needs spout", self.id))?;
                let duration_ticks = (a.for_s.unwrap_or(1.0) * hz).round() as u32;
                Command::Pour { material: mat(n)?, x: x + WALL, y: y + WALL, width, rows_per_s: a.rows_per_s.unwrap_or(30.0), duration_ticks }
            } else if let Some([fx_n, fy_n]) = a.push {
                let [x, y] = a.point.ok_or(format!("{}: push needs point", self.id))?;
                let duration_ticks = (a.for_s.unwrap_or(1.0) * hz).round() as u32;
                Command::Push { x_m: (x + WALL as f32) * s, y_m: (y + WALL as f32) * s, fx_n, fy_n, duration_ticks }
            } else if a.erase {
                Command::Erase { rect: rect()? }
            } else if a.cut {
                Command::Cut { rect: rect()? }
            } else if let Some(n) = &a.shape {
                use jp_sim::shape::{Gradient, Mask, Spec};
                let w = WALL as f32;
                let mask = match (&a.circle, &a.polygon) {
                    (Some([x, y, r]), _) => Mask::circle(x + w, y + w, *r),
                    (_, Some(p)) => Mask::polygon(&p.iter().map(|[x, y]| [x + w, y + w]).collect::<Vec<_>>()),
                    _ => {
                        let r = rect()?;
                        Mask::polygon(&[[r.x0 as f32, r.y0 as f32], [r.x1 as f32, r.y0 as f32], [r.x1 as f32, r.y1 as f32], [r.x0 as f32, r.y1 as f32]])
                    }
                };
                let [c, e] = a.compact.unwrap_or([0.0, 0.0]);
                let spec = Spec { compact: Gradient::new(c, e), temp_c: a.temp_c.map(|[c, e]| Gradient::new(c, e)) };
                Command::Shape { material: mat(n)?, mask: Box::new(mask), spec, hang: a.hang }
            } else if a.warm.is_some() || a.light.is_some() || a.pilot.is_some() {
                continue;
            } else {
                return Err(format!("{}: an action does nothing", self.id));
            };
            out.push(Stamped { tick, command });
        }
        Ok(out)
    }
}

/// A value as TOML source.
pub fn toml_text(v: &toml::Value) -> String {
    match v {
        toml::Value::String(s) => format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"")),
        toml::Value::Integer(i) => i.to_string(),
        toml::Value::Float(f) => format!("{f:?}"),
        toml::Value::Boolean(b) => b.to_string(),
        other => format!("{other:?}"),
    }
}

/// Replaces `key = ...` after the line `anchor` (before the next table header), or at the top level when no anchor.
pub fn set_key(src: &str, anchor: Option<&str>, key: &str, value: &str) -> Option<String> {
    let mut lines: Vec<String> = src.lines().map(str::to_string).collect();
    let mut inside = anchor.is_none();
    let mut done = false;
    for (i, l) in lines.clone().iter().enumerate() {
        let t = l.trim();
        if t.starts_with('[') {
            // A [[material]] header opens the next entry; the anchor for a material is its name line.
            inside = anchor == Some(t);
            if anchor.is_none() {
                break;
            }
            continue;
        }
        if anchor.is_some_and(|a| t == a) {
            inside = true;
            continue;
        }
        if inside && t.split('=').next().map(str::trim) == Some(key) {
            lines[i] = format!("{key} = {value}");
            done = true;
            break;
        }
    }
    done.then(|| lines.join("\n"))
}

/// Every case in `dir`, expanded, in file then listed order.
pub fn load(dir: &Path) -> Result<Vec<Case>, String> {
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "toml"))
        .collect();
    files.sort();
    let mut out = Vec::new();
    for f in files {
        let src = std::fs::read_to_string(&f).map_err(|e| format!("{}: {e}", f.display()))?;
        let file: CaseFile = toml::from_str(&src).map_err(|e| format!("{}: {e}", f.display()))?;
        out.extend(file.case.iter().flat_map(Case::expand));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overrides_reach_settings_and_materials() {
        let mut c: Case = toml::from_str(
            "id='t'\ncategory='c'\ntitle='t'\nabout='a'\nworld=[10,10]\nseconds=1\n[set]\n\"matter.elastic_cfl\"=0.25\n\"sand.youngs_modulus_pa\"=3e7\n",
        )
        .unwrap();
        let (table, s) = c.data().unwrap();
        assert_eq!(s.matter.elastic_cfl, 0.25);
        assert_eq!(table.get(table.id("sand").unwrap()).unwrap().youngs_modulus_pa, 3e7);
        c.set.insert("matter.no_such_key".into(), toml::Value::Float(1.0));
        assert!(c.data().is_err());
    }
}
