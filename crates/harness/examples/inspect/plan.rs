//! The scenarios: what a person does in the viewer's `?flats=k` in its first seconds. Pointers are at shares of the
//! frame (x from the left, y from the bottom; the front sea's surface is at y 0.19, open water left of x 0.12 and
//! right of 0.88, the summit at 0.5) and widths in world pixels (one to a play pixel at 1.5 cm); rects and stroke paths are in
//! the flat's own play pixels inside the walls (400 by 220, the sea 40 deep in front and 46 behind, the island's
//! summit near 200, 80), stroke sizes in play pixels as the viewer's brush select.
//!
//! Round 1 is the island at three flats. Round 2 adds `k1-`, the same at one flat (the front 2D layer alone, no
//! crossing), `h-`, the hinterland's depth axis at three to five flats, and `x-`, forceful and extreme use: hose jets at
//! full pressure, aimed sideways and up, swept and underwater; push strokes; big drawn strokes in water and air.

use std::f32::consts::{FRAC_PI_2, PI};

pub enum Act {
    /// The nozzle over [from, to), moving from `at` to `end` and back `passes` legs; the hose with `aim` (radians from
    /// straight down, positive toward +x) or `pressure` (Pa; 1e30 is the most the viewer allows) non-zero.
    Pour {
        from: f32,
        to: f32,
        flat: u32,
        at: [f32; 2],
        end: [f32; 2],
        passes: u32,
        width: u32,
        material: String,
        aim: f32,
        pressure: f32,
    },
    /// The push brush (right- or alt-drag) over [from, to), moving as a pour does.
    Push {
        from: f32,
        to: f32,
        flat: u32,
        at: [f32; 2],
        end: [f32; 2],
        passes: u32,
    },
    Erase {
        at: f32,
        flat: u32,
        rect: [i32; 4],
    },
    Place {
        at: f32,
        flat: u32,
        rect: [i32; 4],
        material: String,
    },
    /// A drawn stroke released at `at`: the brush `size` play pixels across along `path`; "erase" for the eraser.
    Stroke {
        at: f32,
        flat: u32,
        path: Vec<[i32; 2]>,
        size: i32,
        material: String,
    },
}

pub struct Scenario {
    pub name: &'static str,
    pub title: &'static str,
    pub k: u32,
    pub seconds: f32,
    pub cross: bool,
    pub settle: bool,
    pub acts: Vec<Act>,
}

pub const MAX_PRESSURE: f32 = 1e30;

impl Scenario {
    /// When the last act ends, in seconds; 0 with none.
    pub fn acts_end(&self) -> f32 {
        self.acts
            .iter()
            .map(|a| match a {
                Act::Pour { to, .. } | Act::Push { to, .. } => *to,
                Act::Erase { at, .. } | Act::Place { at, .. } | Act::Stroke { at, .. } => *at,
            })
            .fold(0.0, f32::max)
    }
}

fn pour(from: f32, to: f32, flat: u32, x: f32, material: &str) -> Act {
    sweep(from, to, flat, [x, 0.7], [x, 0.7], 1, 40, material)
}

#[allow(clippy::too_many_arguments, reason = "a plan row, called from the scenario table")]
fn sweep(from: f32, to: f32, flat: u32, at: [f32; 2], end: [f32; 2], passes: u32, width: u32, material: &str) -> Act {
    Act::Pour { from, to, flat, at, end, passes, width, material: material.into(), aim: 0.0, pressure: 0.0 }
}

/// The hose at full pressure, aimed, still or swept.
#[allow(clippy::too_many_arguments, reason = "a plan row, called from the scenario table")]
fn hose(from: f32, to: f32, flat: u32, at: [f32; 2], end: [f32; 2], passes: u32, width: u32, aim: f32, material: &str) -> Act {
    Act::Pour { from, to, flat, at, end, passes, width, material: material.into(), aim, pressure: MAX_PRESSURE }
}

fn push(from: f32, to: f32, flat: u32, at: [f32; 2], end: [f32; 2], passes: u32) -> Act {
    Act::Push { from, to, flat, at, end, passes }
}

fn stroke(at: f32, flat: u32, path: &[[i32; 2]], size: i32, material: &str) -> Act {
    Act::Stroke { at, flat, path: path.to_vec(), size, material: material.into() }
}

fn sc(name: &'static str, title: &'static str, acts: Vec<Act>) -> Scenario {
    Scenario { name, title, k: 3, seconds: 10.0, cross: true, settle: true, acts }
}

fn k(k: u32, s: Scenario) -> Scenario {
    Scenario { k, ..s }
}

pub fn all() -> Vec<Scenario> {
    let mut v = round1();
    v.extend(front());
    v.extend(depth());
    v.extend(extreme());
    v.extend(pockets());
    v
}

/// pixel-game-4#160 and #161 (branch `pockets`): lava into water and under sand, liquids poured into a sand heap, at
/// one flat as the 2D viewer. Run at the viewer's high detail with `PIXEL_M=0.0075`.
fn pockets() -> Vec<Scenario> {
    let one = |s: Scenario| Scenario { cross: false, seconds: 16.0, ..k(1, s) };
    let heap_then = |name: &'static str, title: &'static str, m: &str| Scenario {
        seconds: 20.0,
        ..one(sc(name, title, vec![pour(0.0, 4.0, 0, 0.5, "sand"), pour(5.0, 8.0, 0, 0.5, m)]))
    };
    vec![
        one(sc(
            "pk-lava-drop",
            "Pockets: a block of lava dropped into the sea at 1 s",
            vec![Act::Place { at: 1.0, flat: 0, rect: [8, 70, 40, 100], material: "lava".into() }],
        )),
        one(sc("pk-lava-pour", "Pockets: lava poured into the sea, 3 s", vec![pour(0.0, 3.0, 0, 0.06, "lava")])),
        Scenario { seconds: 20.0, ..one(sc("pk-sand-heap", "Pockets: a sand heap on the summit, 4 s, left", vec![pour(0.0, 4.0, 0, 0.5, "sand")])) },
        one(sc(
            "pk-water-on-lava",
            "Pockets: a lava bed in the sea, water poured onto it 2-8 s",
            vec![Act::Place { at: 0.5, flat: 0, rect: [0, 2, 46, 22], material: "lava".into() }, pour(2.0, 8.0, 0, 0.06, "water")],
        )),
        heap_then("pk-lava-sand", "Pockets: a sand heap, then lava poured into it", "lava"),
        heap_then("pk-oil-sand", "Pockets: a sand heap, then oil poured into it", "oil"),
        heap_then("pk-water-sand", "Pockets: a sand heap, then water poured into it", "water"),
    ]
}

fn round1() -> Vec<Scenario> {
    vec![
        sc("idle", "The island left alone", vec![]),
        Scenario { settle: false, ..sc("idle-awake", "The island left alone, sleep off", vec![]) },
        Scenario { seconds: 30.0, ..sc("idle-30", "The island left alone for 30 s", vec![]) },
        sc("water-sea", "Water poured into the front sea, 3 s", vec![pour(0.0, 3.0, 0, 0.15, "water")]),
        Scenario { cross: false, ..sc("water-sea-nocross", "Water into the front sea, crossing off", vec![pour(0.0, 3.0, 0, 0.15, "water")]) },
        sc("water-summit", "Water poured on the front summit, 3 s", vec![pour(0.0, 3.0, 0, 0.5, "water")]),
        sc("sand-summit", "Sand poured on the front summit, 3 s", vec![pour(0.0, 3.0, 0, 0.5, "sand")]),
        sc("gravel-summit", "Gravel poured on the front summit, 3 s", vec![pour(0.0, 3.0, 0, 0.5, "gravel")]),
        Scenario { seconds: 20.0, ..sc("sand-summit-20", "Sand on the front summit, 3 s, watched for 20 s", vec![pour(0.0, 3.0, 0, 0.5, "sand")]) },
        sc("sand-sea", "Sand poured into the front sea, 3 s", vec![pour(0.0, 3.0, 0, 0.15, "sand")]),
        sc("soil-slope", "Soil poured on the front slope, 3 s", vec![pour(0.0, 3.0, 0, 0.4, "soil")]),
        sc("gravel-sea", "Gravel poured into the front sea, 3 s", vec![pour(0.0, 3.0, 0, 0.15, "gravel")]),
        sc("honey-summit", "Honey on the front summit, 3 s", vec![pour(0.0, 3.0, 0, 0.5, "honey")]),
        sc("lava-slope", "Lava on the front slope, 3 s", vec![pour(0.0, 3.0, 0, 0.4, "lava")]),
        sc("lava-sea", "Lava poured into the front sea, 2 s", vec![pour(0.0, 2.0, 0, 0.15, "lava")]),
        sc("oil-sea", "Oil poured into the front sea, 3 s", vec![pour(0.0, 3.0, 0, 0.15, "oil")]),
        sc("brine-sea", "Brine poured into the front sea, 3 s", vec![pour(0.0, 3.0, 0, 0.15, "brine")]),
        sc("water-back", "Water poured on the back flat's summit, 3 s", vec![pour(0.0, 3.0, 2, 0.5, "water")]),
        sc("water-sea-mid", "Water poured into the middle flat's left sea, 2 s", vec![pour(0.0, 2.0, 1, 0.2, "water")]),
        sc("gravel-middle", "Gravel poured on the middle flat, 3 s", vec![pour(0.0, 3.0, 1, 0.6, "gravel")]),
        sc("erase-summit", "The front summit erased at 4 s, after the island has slept", vec![Act::Erase { at: 4.0, flat: 0, rect: [180, 50, 220, 90] }]),
        sc("erase-shore", "A cut through the front island's shore below the waterline at 4 s", vec![Act::Erase { at: 4.0, flat: 0, rect: [70, 0, 110, 50] }]),
        sc(
            "sand-block",
            "A block of sand placed in the air over the front sea at 1 s",
            vec![Act::Place { at: 1.0, flat: 0, rect: [40, 120, 90, 160], material: "sand".into() }],
        ),
        sc(
            "water-block",
            "A block of water placed in the air over the front summit at 1 s",
            vec![Act::Place { at: 1.0, flat: 0, rect: [175, 140, 225, 190], material: "water".into() }],
        ),
    ]
}

/// Round 1's telling scenarios at one flat: what still happens here is the front 2D layer's own.
fn front() -> Vec<Scenario> {
    let one = |s: Scenario| Scenario { cross: false, ..k(1, s) };
    vec![
        one(sc("k1-idle", "One flat: the island left alone", vec![])),
        one(Scenario { settle: false, ..sc("k1-idle-awake", "One flat: the island left alone, sleep off", vec![]) }),
        one(Scenario { seconds: 30.0, ..sc("k1-idle-30", "One flat: the island left alone for 30 s", vec![]) }),
        one(sc("k1-water-sea", "One flat: water into the sea, 3 s", vec![pour(0.0, 3.0, 0, 0.15, "water")])),
        one(sc("k1-water-summit", "One flat: water on the summit, 3 s", vec![pour(0.0, 3.0, 0, 0.5, "water")])),
        one(Scenario { seconds: 20.0, ..sc("k1-sand-summit-20", "One flat: sand on the summit, watched 20 s", vec![pour(0.0, 3.0, 0, 0.5, "sand")]) }),
        one(sc("k1-gravel-summit", "One flat: gravel on the summit, 3 s", vec![pour(0.0, 3.0, 0, 0.5, "gravel")])),
        one(sc("k1-soil-slope", "One flat: soil on the slope, 3 s", vec![pour(0.0, 3.0, 0, 0.4, "soil")])),
        one(sc("k1-lava-sea", "One flat: lava into the sea, 2 s", vec![pour(0.0, 2.0, 0, 0.15, "lava")])),
        one(sc("k1-lava-slope", "One flat: lava on the slope, 3 s", vec![pour(0.0, 3.0, 0, 0.4, "lava")])),
        one(sc("k1-brine-sea", "One flat: brine into the sea, 3 s", vec![pour(0.0, 3.0, 0, 0.15, "brine")])),
        one(sc(
            "k1-sand-block",
            "One flat: a block of sand over the sea at 1 s",
            vec![Act::Place { at: 1.0, flat: 0, rect: [40, 120, 90, 160], material: "sand".into() }],
        )),
    ]
}

/// The depth axis: how the flats share water and grains when matter is added, taken away or dropped in any of them.
fn depth() -> Vec<Scenario> {
    let long = |s: Scenario| Scenario { seconds: 15.0, ..s };
    vec![
        k(4, Scenario { seconds: 30.0, ..sc("h4-idle-30", "Four flats left alone for 30 s", vec![]) }),
        k(5, Scenario { seconds: 30.0, ..sc("h5-idle-30", "Five flats left alone for 30 s", vec![]) }),
        long(sc("h3-water-sea", "Three flats: water into the front sea, 3 s, watched 15 s", vec![pour(0.0, 3.0, 0, 0.08, "water")])),
        k(4, long(sc("h4-water-sea", "Four flats: water into the front sea, 3 s, watched 15 s", vec![pour(0.0, 3.0, 0, 0.08, "water")]))),
        k(5, long(sc("h5-water-sea", "Five flats: water into the front sea, 3 s, watched 15 s", vec![pour(0.0, 3.0, 0, 0.08, "water")]))),
        k(5, long(sc("h5-water-middle", "Five flats: water into the middle flat's sea, 3 s", vec![pour(0.0, 3.0, 2, 0.1, "water")]))),
        k(5, long(sc("h5-water-back", "Five flats: water into the back flat's sea, 3 s", vec![pour(0.0, 3.0, 4, 0.2, "water")]))),
        long(sc("h3-water-flat1", "Three flats: water into the middle flat's sea, 3 s", vec![pour(0.0, 3.0, 1, 0.1, "water")])),
        long(sc(
            "h3-opposed",
            "Three flats: water into the front and the back sea at once, 3 s",
            vec![pour(0.0, 3.0, 0, 0.08, "water"), pour(0.0, 3.0, 2, 0.2, "water")],
        )),
        k(
            4,
            long(sc(
                "h4-each",
                "Four flats: water into each flat's sea in turn, 1.5 s each",
                (0..4).map(|f| pour(f as f32 * 1.5, f as f32 * 1.5 + 1.5, f, 0.1, "water")).collect(),
            )),
        ),
        long(sc("h3-sink-middle", "Three flats: the middle flat's sea taken out at 3 s", vec![Act::Erase { at: 3.0, flat: 1, rect: [0, 0, 400, 46] }])),
        k(5, long(sc("h5-sink-middle", "Five flats: flat 2's sea and island taken out at 3 s", vec![Act::Erase { at: 3.0, flat: 2, rect: [0, 0, 400, 140] }]))),
        long(sc(
            "h3-island-gone",
            "Three flats: the middle flat's island taken out at 3 s, its sea left",
            vec![Act::Erase { at: 3.0, flat: 1, rect: [0, 46, 400, 140] }],
        )),
        long(sc(
            "h3-dam-back",
            "Three flats: a block of water dropped on the back flat's sea at 1 s",
            vec![Act::Place { at: 1.0, flat: 2, rect: [10, 60, 120, 140], material: "water".into() }],
        )),
        long(sc(
            "h3-dam-front",
            "Three flats: a block of water dropped on the front sea at 1 s",
            vec![Act::Place { at: 1.0, flat: 0, rect: [0, 60, 60, 160], material: "water".into() }],
        )),
        sc("h3-sand-flat1", "Three flats: sand on the middle flat's shore, 3 s", vec![pour(0.0, 3.0, 1, 0.3, "sand")]),
        k(5, sc("h5-gravel-flat2", "Five flats: gravel on flat 2's summit, 4 s", vec![pour(0.0, 4.0, 2, 0.5, "gravel")])),
        sc(
            "h3-gravel-wall",
            "Three flats: gravel heaped against the front's left wall, 4 s",
            vec![sweep(0.0, 4.0, 0, [0.02, 0.8], [0.02, 0.8], 1, 24, "gravel")],
        ),
        sc(
            "h3-gravel-back-wall",
            "Three flats: gravel heaped against the back flat's left wall, 4 s",
            vec![sweep(0.0, 4.0, 2, [0.2, 0.8], [0.2, 0.8], 1, 24, "gravel")],
        ),
        sc("h3-honey-flat1", "Three flats: honey into the middle flat's sea, 3 s", vec![pour(0.0, 3.0, 1, 0.1, "honey")]),
        sc("h3-lava-flat1", "Three flats: lava into the middle flat's sea, 2 s", vec![pour(0.0, 2.0, 1, 0.1, "lava")]),
        sc("h3-oil-front", "Three flats: oil into the front sea, 3 s", vec![pour(0.0, 3.0, 0, 0.08, "oil")]),
        sc("h3-brine-back", "Three flats: brine into the back sea, 3 s", vec![pour(0.0, 3.0, 2, 0.2, "brine")]),
    ]
}

/// Forceful and extreme use. Most at three flats; the ones marked k1 again at one, to tell the front's faults from
/// the crossing's.
fn extreme() -> Vec<Scenario> {
    let one = |s: Scenario| Scenario { cross: false, ..k(1, s) };
    let side = |from: f32, to: f32, flat: u32, mat: &str| hose(from, to, flat, [0.03, 0.5], [0.03, 0.5], 1, 24, FRAC_PI_2, mat);
    vec![
        sc("x-hose-side", "A full-pressure hose fired sideways across the frame from the left wall, 3 s", vec![side(0.0, 3.0, 0, "water")]),
        one(sc("x-k1-hose-side", "One flat: the sideways hose, 3 s", vec![side(0.0, 3.0, 0, "water")])),
        k(5, sc("x-h5-hose-side", "Five flats: the sideways hose, 3 s", vec![side(0.0, 3.0, 0, "water")])),
        sc("x-hose-side-back", "The sideways hose on the back flat, 3 s", vec![hose(0.0, 3.0, 2, [0.2, 0.6], [0.2, 0.6], 1, 24, FRAC_PI_2, "water")]),
        sc("x-hose-up", "A full-pressure hose fired straight up from the sea, 3 s", vec![hose(0.0, 3.0, 0, [0.08, 0.25], [0.08, 0.25], 1, 24, PI, "water")]),
        sc(
            "x-hose-down",
            "A full-pressure 64 px hose fired straight down into the sea, 3 s",
            vec![hose(0.0, 3.0, 0, [0.08, 0.6], [0.08, 0.6], 1, 64, 0.0, "water")],
        ),
        sc(
            "x-hose-down-clear",
            "The 64 px hose fired straight down into the sea clear of the wall, 3 s",
            vec![hose(0.0, 3.0, 0, [0.16, 0.6], [0.16, 0.6], 1, 64, 0.0, "water")],
        ),
        sc(
            "x-hose-underwater",
            "A full-pressure 64 px hose under the sea, aimed at the island, 3 s",
            vec![hose(0.0, 3.0, 0, [0.04, 0.1], [0.04, 0.1], 1, 64, FRAC_PI_2, "water")],
        ),
        one(sc(
            "x-k1-hose-underwater",
            "One flat: the 64 px hose under the sea, 3 s",
            vec![hose(0.0, 3.0, 0, [0.04, 0.1], [0.04, 0.1], 1, 64, FRAC_PI_2, "water")],
        )),
        sc("x-hose-sand-side", "Sand from the full-pressure hose, sideways at the island, 3 s", vec![side(0.0, 3.0, 0, "sand")]),
        sc("x-hose-island", "The full-pressure hose aimed down at the summit, 3 s", vec![hose(0.0, 3.0, 0, [0.5, 0.7], [0.5, 0.7], 1, 24, 0.0, "water")]),
        Scenario {
            seconds: 50.0,
            ..one(sc(
                "x-k1-hose-blast",
                "One flat: the full-pressure hose swept along over the sea aimed down, 4 passes in 5 s, then 45 s at rest (pixel-game-4#88)",
                vec![hose(0.0, 5.0, 0, [0.05, 0.75], [0.95, 0.75], 4, 24, 0.0, "water")],
            ))
        },
        Scenario {
            seconds: 50.0,
            ..one(sc(
                "x-k1-hose-bursts",
                "One flat: five half-second full-pressure bursts aimed down from over the sea, one every 2 s, then 40 s at rest (pixel-game-4#88)",
                (0..5u8)
                    .map(|i| {
                        let x = 0.15 + 0.17 * f32::from(i);
                        hose(2.0 * f32::from(i), 2.0 * f32::from(i) + 0.5, 0, [x, 0.6], [x, 0.6], 1, 24, 0.0, "water")
                    })
                    .collect(),
            ))
        },
        Scenario {
            seconds: 50.0,
            ..one(sc(
                "x-k1-pour-gentle",
                "One flat: water poured with no pressure along the same path, 5 s, then 45 s at rest; the control for x-k1-hose-blast",
                vec![sweep(0.0, 5.0, 0, [0.05, 0.75], [0.95, 0.75], 4, 24, "water")],
            ))
        },
        sc("x-sweep", "Water poured while the pointer sweeps the frame, 6 passes in 4 s", vec![sweep(0.0, 4.0, 0, [0.05, 0.7], [0.95, 0.7], 6, 40, "water")]),
        one(sc("x-k1-sweep", "One flat: the sweeping pour", vec![sweep(0.0, 4.0, 0, [0.05, 0.7], [0.95, 0.7], 6, 40, "water")])),
        sc(
            "x-sweep-hose",
            "The full-pressure hose aimed sideways while sweeping, 6 passes in 4 s",
            vec![hose(0.0, 4.0, 0, [0.05, 0.6], [0.95, 0.6], 6, 24, FRAC_PI_2, "water")],
        ),
        sc(
            "x-sweep-fast",
            "Water poured while the pointer whips across, 24 passes in 3 s",
            vec![sweep(0.0, 3.0, 0, [0.05, 0.6], [0.95, 0.6], 24, 40, "water")],
        ),
        sc("x-sweep-sand", "Sand poured while sweeping, 6 passes in 4 s", vec![sweep(0.0, 4.0, 0, [0.05, 0.7], [0.95, 0.7], 6, 40, "sand")]),
        sc("x-sweep-back", "Water poured on the back flat while sweeping, 6 passes in 4 s", vec![sweep(0.0, 4.0, 2, [0.1, 0.7], [0.9, 0.7], 6, 40, "water")]),
        sc("x-push-sea", "The push brush dragged through the front sea, 8 passes in 3 s", vec![push(0.0, 3.0, 0, [0.02, 0.1], [0.98, 0.1], 8)]),
        one(sc("x-k1-push-sea", "One flat: the push through the sea", vec![push(0.0, 3.0, 0, [0.02, 0.1], [0.98, 0.1], 8)])),
        sc("x-push-whip", "The push brush whipped across the sea, 30 passes in 2 s", vec![push(0.0, 2.0, 0, [0.02, 0.12], [0.98, 0.12], 30)]),
        sc("x-push-island", "The push brush dragged through the island, 6 passes in 3 s", vec![push(0.0, 3.0, 0, [0.2, 0.3], [0.8, 0.3], 6)]),
        sc("x-push-back", "The push brush through the back flat's sea, 8 passes in 3 s", vec![push(0.0, 3.0, 2, [0.1, 0.25], [0.9, 0.25], 8)]),
        sc(
            "x-draw-water-sea",
            "A 128 px stroke of water drawn through the front sea and over the island at 1 s",
            vec![stroke(1.0, 0, &[[10, 20], [390, 20]], 128, "water")],
        ),
        one(sc("x-k1-draw-water-sea", "One flat: the 128 px stroke of water through the sea", vec![stroke(1.0, 0, &[[10, 20], [390, 20]], 128, "water")])),
        sc("x-draw-water-air", "A 64 px stroke of water drawn high across the frame at 1 s", vec![stroke(1.0, 0, &[[30, 180], [370, 180]], 64, "water")]),
        sc("x-draw-sand-sea", "A 96 px stroke of sand drawn under the front sea at 1 s", vec![stroke(1.0, 0, &[[10, 20], [390, 20]], 96, "sand")]),
        sc("x-draw-gravel-air", "A 128 px blob of gravel drawn over the summit at 1 s", vec![stroke(1.0, 0, &[[150, 170], [250, 170]], 128, "gravel")]),
        sc("x-draw-soil-sea", "A 64 px stroke of soil drawn in the left sea at 1 s", vec![stroke(1.0, 0, &[[0, 30], [60, 60]], 64, "soil")]),
        sc("x-draw-rock-sea", "A 24 px stroke of rock drawn through the front sea and island at 1 s", vec![stroke(1.0, 0, &[[0, 20], [400, 20]], 24, "rock")]),
        sc("x-draw-lava-sea", "A 64 px stroke of lava drawn into the left sea at 1 s", vec![stroke(1.0, 0, &[[0, 30], [50, 30]], 64, "lava")]),
        // pixel-game-4#106: lava with water over and under it, watched long enough for the heat to escalate; `HEAT=1`.
        one(Scenario {
            seconds: 60.0,
            ..sc("x-k1-lava-sea-60", "One flat: lava poured into the sea for 8 s, watched 60 s", vec![pour(0.0, 8.0, 0, 0.15, "lava")])
        }),
        one(Scenario {
            seconds: 60.0,
            ..sc(
                "x-k1-draw-lava-sea-60",
                "One flat: a 64 px stroke of lava in the left sea at 1 s, then water poured over it for 6 s, watched 60 s",
                vec![stroke(1.0, 0, &[[0, 30], [50, 30]], 64, "lava"), pour(2.0, 8.0, 0, 0.08, "water")],
            )
        }),
        sc("x-erase-big", "A 128 px eraser stroke through the island and sea at 2 s", vec![stroke(2.0, 0, &[[120, 20], [280, 60]], 128, "erase")]),
        sc(
            "x-draw-water-back",
            "A 128 px stroke of water drawn through the back flat's sea at 1 s",
            vec![stroke(1.0, 2, &[[10, 30], [390, 30]], 128, "water")],
        ),
        sc("x-draw-sand-flat1", "A 64 px stroke of sand drawn over the middle flat's sea at 1 s", vec![stroke(1.0, 1, &[[0, 60], [120, 60]], 64, "sand")]),
        sc(
            "x-draw-many",
            "Water, sand and gravel strokes drawn one a second over the front, 64 px",
            vec![
                stroke(1.0, 0, &[[20, 120], [380, 140]], 64, "water"),
                stroke(2.0, 0, &[[380, 160], [20, 170]], 64, "sand"),
                stroke(3.0, 0, &[[100, 190], [300, 190]], 64, "gravel"),
                stroke(4.0, 0, &[[0, 10], [400, 10]], 32, "water"),
            ],
        ),
    ]
}
