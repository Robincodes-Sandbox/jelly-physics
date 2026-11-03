//! Every loop in every shader has a fixed ceiling (docs/learnings/gpu-hangs.md). A loop whose count comes from data
//! can hold the GPU for seconds, and on macOS that freezes the whole machine: g2p's walk once took its step count
//! from a particle's speed, and a body thrown at 84 m/s froze Robin's Mac.
//!
//! A `for` is bounded when one of its condition's `&&` terms compares the loop variable with a bound made only of
//! literals, UPPERCASE constants and the box's own sizes. Anything else must be in `REVIEWED` with the reason its
//! count has a ceiling. `while` and `loop` are not allowed.

use std::fs;
use std::path::Path;

/// Sizes fixed when the box is made, or counts set from settings.
const SIZES: &[&str] = &["P.nx", "P.ny", "P.ncell", "ctl.vw", "ctl.vh", "cfg.n", "cfg.a", "cfg.b"];

/// (file, bound) pairs checked by hand, with why each has a ceiling.
const REVIEWED: &[(&str, &str, &str)] = &[
    ("g2p.wgsl", "steps", "2 |dx| / s + 1, with |dx| cut to WALK cells just above: at most 4 WALK h / s + 1"),
    ("bodies.wgsl", "r", "-r..=r inside r <= REACH"),
    ("friction.wgsl", "i", "i - 1..=i, two passes"),
    ("tiles.wgsl", "n", "the level's tile count, from its cell sizes, fixed when the box is made"),
];

fn bounded(term: &str, var: &str) -> bool {
    let term = term.trim();
    for op in ["<=", ">=", "<", ">"] {
        if let Some((l, r)) = term.split_once(op) {
            let (l, r) = (l.trim(), r.trim());
            let bound = if l == var {
                r
            } else if r == var {
                l
            } else {
                return false;
            };
            return fixed(bound);
        }
    }
    false
}

/// Only literals, UPPERCASE constants, the box's sizes, casts and arithmetic.
fn fixed(expr: &str) -> bool {
    let mut rest = expr.to_string();
    for s in SIZES {
        rest = rest.replace(s, " ");
    }
    for cast in ["i32(", "u32(", "f32("] {
        rest = rest.replace(cast, "(");
    }
    rest.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '.'))
        .filter(|t| !t.is_empty())
        .all(|t| t.chars().next().is_some_and(|c| c.is_ascii_digit()) || t.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_'))
}

#[test]
fn every_shader_loop_has_a_ceiling() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/shaders");
    let (mut bad, mut loops) = (Vec::new(), 0);
    let mut entries: Vec<_> = fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).collect();
    entries.sort();
    for path in entries.into_iter().filter(|p| p.extension().is_some_and(|e| e == "wgsl")) {
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let text = fs::read_to_string(&path).unwrap();
        for (n, line) in text.lines().enumerate() {
            let code = line.split("//").next().unwrap_or("");
            let words: Vec<&str> = code.split(|c: char| !(c.is_alphanumeric() || c == '_')).collect();
            if words.contains(&"while") || words.contains(&"loop") {
                bad.push(format!("{name}:{}: while or loop", n + 1));
            }
            let Some(at) = code.find("for (") else { continue };
            loops += 1;
            let inner = &code[at + 5..];
            let parts: Vec<&str> = inner.splitn(3, ';').collect();
            let (Some(init), Some(cond)) = (parts.first(), parts.get(1)) else {
                bad.push(format!("{name}:{}: unreadable for", n + 1));
                continue;
            };
            let var = init.trim().trim_start_matches("var ").split([' ', '=']).next().unwrap_or("");
            let ok = cond.split("&&").any(|t| bounded(t, var))
                || REVIEWED.iter().any(|(f, b, _)| *f == name && cond.split("&&").any(|t| t.contains(b) && t.contains(var)));
            if !ok {
                bad.push(format!("{name}:{}: `{}` is not bounded by a constant or the box size", n + 1, cond.trim()));
            }
        }
    }
    assert!(loops >= 30, "found only {loops} loops: is the scan reading the shaders?");
    assert!(bad.is_empty(), "shader loops without a ceiling:\n{}", bad.join("\n"));
}

#[test]
fn the_check_catches_a_loop_from_data() {
    assert!(bounded(" k < 4u", "k"));
    assert!(bounded(" y >= 0", "y"));
    assert!(bounded(" c < cfg.n", "c"));
    assert!(bounded(" r <= REACH", "r"));
    assert!(!bounded(" n < steps", "n"));
    assert!(!bounded(" n < count[c]", "n"));
    assert!(!bounded(" n < u32(p.v.x)", "n"));
}
