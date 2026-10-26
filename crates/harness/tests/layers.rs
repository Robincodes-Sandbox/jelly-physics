//! ADR 0002: dependencies between workspace crates point downwards only.

use std::path::Path;

const RANKS: [(&str, u32); 14] = [
    ("jp-base", 0),
    ("jp-materials", 1),
    ("jp-world", 2),
    ("jp-matter", 3),
    ("jp-gpu", 3),
    ("jp-bodies", 3),
    ("jp-sim", 4),
    ("jp-render", 5),
    ("jp-scene", 6),
    ("jp-play", 6),
    ("jp-character", 7),
    ("jp-harness", 7),
    ("jp-web", 8),
    ("jp-webgpu", 8),
];

fn rank(name: &str) -> Option<u32> {
    RANKS.iter().find(|(n, _)| *n == name).map(|(_, r)| *r)
}

/// The upward edges in one manifest, as messages.
fn upward(text: &str) -> Vec<String> {
    let name = text.lines().find_map(|l| l.strip_prefix("name = \"")).unwrap().trim_end_matches('"');
    let own = rank(name).unwrap_or_else(|| panic!("{name} has no rank in ADR 0002"));
    text.lines()
        .filter_map(|l| {
            let dep = l.split(['.', ' ', '=']).next().unwrap_or("");
            rank(dep).filter(|r| *r >= own && dep != name).map(|r| format!("{name} (rank {own}) depends on {dep} (rank {r})"))
        })
        .collect()
}

#[test]
fn every_crate_depends_only_downwards() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut seen = 0;
    for entry in std::fs::read_dir(&crates).unwrap() {
        let manifest = entry.unwrap().path().join("Cargo.toml");
        if manifest.exists() {
            let bad = upward(&std::fs::read_to_string(&manifest).unwrap());
            assert!(bad.is_empty(), "{bad:?}");
            seen += 1;
        }
    }
    assert_eq!(seen, RANKS.len(), "a crate is missing from the rank table or the workspace");
}

/// The shells: what a player runs. They take the engine and the scenes, never the harness (pixel-game-4#15), so a
/// shell ships nothing of the judging and the harness can change without touching them.
const SHELLS: [&str; 2] = ["jp-web", "jp-webgpu"];

/// The dependency names in a manifest's dependency tables, dev and build dependencies included.
fn deps(text: &str) -> Vec<String> {
    let mut on = false;
    let mut out = vec![];
    for l in text.lines() {
        let t = l.trim();
        if t.starts_with('[') {
            on = t.contains("dependencies");
            continue;
        }
        if on && let Some(d) = t.split(['.', ' ', '=']).next().filter(|d| !d.is_empty() && !d.starts_with('#')) {
            out.push(d.to_string());
        }
    }
    out
}

#[test]
fn no_shell_depends_on_the_harness() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    for shell in SHELLS {
        let dir = shell.trim_start_matches("jp-");
        let text = std::fs::read_to_string(crates.join(dir).join("Cargo.toml")).unwrap();
        assert!(text.contains(&format!("name = \"{shell}\"")), "{dir}/Cargo.toml is not {shell}");
        assert!(!deps(&text).iter().any(|d| d == "jp-harness"), "{shell} depends on jp-harness");
    }
}

#[test]
fn a_shell_on_the_harness_is_caught() {
    let m = "[package]\nname = \"jp-web\"\n[dependencies]\njp-sim.workspace = true\n[dev-dependencies]\njp-harness = { path = \"../harness\" }\n";
    assert!(deps(m).iter().any(|d| d == "jp-harness"));
    assert!(!deps("[package]\nname = \"jp-harness\"\n").iter().any(|d| d == "jp-harness"));
}

#[test]
fn an_upward_edge_is_caught() {
    let m = "[package]\nname = \"jp-world\"\n[dependencies]\njp-base.workspace = true\njp-sim = { path = \"../sim\" }\n";
    assert_eq!(upward(m), vec!["jp-world (rank 2) depends on jp-sim (rank 4)".to_string()]);
}
