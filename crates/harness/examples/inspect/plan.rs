//! The scenarios: what a person does in the viewer's `?flats=3` in its first ten seconds, one thing at a time. Pours are
//! the viewer's nozzle at shares of the frame (x from the left, y from the bottom), 40 px wide unless said; rects are in
//! the flat's own play pixels inside the walls.

pub enum Act {
    Pour { from: f32, to: f32, flat: u32, x: f32, y: f32, width: u32, material: String },
    Erase { at: f32, flat: u32, rect: [i32; 4] },
    Place { at: f32, flat: u32, rect: [i32; 4], material: String },
}

pub struct Scenario {
    pub name: &'static str,
    pub title: &'static str,
    pub seconds: f32,
    pub cross: bool,
    pub settle: bool,
    pub acts: Vec<Act>,
}

fn pour(from: f32, to: f32, flat: u32, x: f32, material: &str) -> Act {
    Act::Pour { from, to, flat, x, y: 0.7, width: 40, material: material.into() }
}

fn sc(name: &'static str, title: &'static str, acts: Vec<Act>) -> Scenario {
    Scenario { name, title, seconds: 10.0, cross: true, settle: true, acts }
}

/// The island's summit is at the middle of the frame; the front sea's open water at a fifth of it.
pub fn all() -> Vec<Scenario> {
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
        sc("gravel-middle", "Gravel poured on the middle flat, 3 s", vec![pour(0.0, 3.0, 1, 0.6, "gravel")]),
        sc(
            "erase-summit",
            "The front summit erased at 4 s, after the island has slept",
            vec![Act::Erase { at: 4.0, flat: 0, rect: [180, 50, 220, 90] }],
        ),
        sc(
            "erase-shore",
            "A cut through the front island's shore below the waterline at 4 s",
            vec![Act::Erase { at: 4.0, flat: 0, rect: [70, 0, 110, 50] }],
        ),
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
