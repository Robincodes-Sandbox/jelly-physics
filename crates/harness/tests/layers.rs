//! ADR 0002: dependencies between workspace crates point downwards only.

use std::path::Path;

const RANKS: [(&str, u32); 11] = [
    ("jp-base", 0),
    ("jp-materials", 1),
    ("jp-world", 2),
    ("jp-matter", 3),
    ("jp-gpu", 3),
    ("jp-bodies", 3),
    ("jp-sim", 4),
    ("jp-render", 5),
    ("jp-harness", 6),
    ("jp-web", 7),
    ("jp-webgpu", 7),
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

#[test]
fn an_upward_edge_is_caught() {
    let m = "[package]\nname = \"jp-world\"\n[dependencies]\njp-base.workspace = true\njp-sim = { path = \"../sim\" }\n";
    assert_eq!(upward(m), vec!["jp-world (rank 2) depends on jp-sim (rank 4)".to_string()]);
}
