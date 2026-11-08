//! The editor's round trips and refusals (pixel-game-4#229).

use super::{Overrides, Patch, json};
use crate::{MATERIALS_TOML, Table};

fn table_text(t: &Table) -> String {
    format!("{t:?}")
}

const CHANGES: &str = r#"
[[material]]
name = "water"
viscosity_pa_s = 0.5
absorption_per_m = ""

[[material]]
name = "sand"
friction_angle_deg = 20
colour_rgb = [200, 10, 10]

[[material]]
name = "salt"
grain_m = 2.5e-4
source = "a \"quoted\" source # with a hash"
"#;

#[test]
fn no_overrides_export_the_builtin_file() {
    let none = Overrides::default();
    assert_eq!(none.export(true, true).unwrap(), MATERIALS_TOML);
    assert_eq!(table_text(&none.table().unwrap()), table_text(&Table::builtin().unwrap()));
}

#[test]
fn builtin_is_sane() {
    super::sanity::check(&Table::builtin().unwrap()).unwrap();
}

#[test]
fn export_then_import_gives_the_same_table() {
    let o = Overrides::parse(CHANGES).unwrap();
    let water = &o.rows().iter().find(|(n, _)| n == "water").unwrap().1;
    assert_eq!(water.get("absorption_per_m"), Some(&Patch::Unset));
    let t = o.table().unwrap();
    let id = t.id("sand").unwrap();
    assert_eq!(t.get(id).unwrap().friction_angle_deg, 20.0);
    for (every, whole) in [(false, false), (false, true), (true, false), (true, true)] {
        let text = o.export(every, whole).unwrap();
        let back = Overrides::parse(&text).unwrap_or_else(|e| panic!("{every} {whole}: {e}\n{text}"));
        assert_eq!(table_text(&back.table().unwrap()), table_text(&t), "every {every} whole {whole}");
        if !every {
            assert_eq!(back, o, "every {every} whole {whole}");
        }
    }
    // A whole-file export is itself a table the loader reads.
    assert_eq!(table_text(&Table::parse(&o.export(true, true).unwrap()).unwrap()), table_text(&t));
}

#[test]
fn a_change_back_to_the_default_is_dropped() {
    let o = Overrides::parse("[[material]]\nname = \"rock\"\ndensity_kg_m3 = 2600\n").unwrap();
    assert!(o.rows()[0].1.is_empty());
    assert_eq!(o.export(false, false).unwrap(), "[[material]]\nname = \"rock\"\n");
}

#[test]
fn bad_values_are_refused_with_the_reason() {
    let bad = |row: &str, says: &str| {
        let src = format!("[[material]]\n{row}\n");
        let e = Overrides::parse(&src).and_then(|o| o.table()).expect_err(row);
        assert!(e.0.contains(says), "{row}: {}", e.0);
    };
    bad("name = \"sand\"\npoisson_ratio = 0.5", "poisson_ratio");
    bad("name = \"sand\"\ndensity_kg_m3 = -1", "density_kg_m3");
    // Rock, which does not compact: sand's own dense limit (ADR 0102) refuses 1e5 before the sanity bound does.
    bad("name = \"rock\"\ndensity_kg_m3 = 1e5", "osmium");
    bad("name = \"sand\"\ndensity_kg_m3 = 1e5", "dense_density_kg_m3");
    bad("name = \"sand\"\npore = { porosity = 0.95, residual = 0.045, vg_alpha_per_m = 14.5, vg_n = 2.68, suction_m = 0.0495 }", "pore");
    bad("name = \"sand\"\npore = { porosity = 0.4 }", "pore");
    bad("name = \"water\"\nwetting = { surface_tension_n_m = 0.07, contact_angle_deg = 0.0, tint = 1.0 }", "no part tint");
    bad("name = \"water\"\nwetting = 0.07", "wetting is {");
    bad("name = \"steel\"\nloosens = 1", "true or false");
    bad("name = \"water\"\nviscosity_pa_s = 0", "viscosity_pa_s");
    bad("name = \"water\"\nviscosity_pa_s = 1e8", "GPU");
    bad("name = \"water\"\nviscosity_pa_s = \"thick\"", "finite number");
    bad("name = \"water\"\nviscosity_pa_s = \"\"", "required");
    bad("name = \"sand\"\nviscosity_pa_s = 1.0", "no reader in the granular family");
    bad("name = \"sand\"\nwobble = 1.0", "no reader");
    bad("name = \"sand\"\nfamily = \"liquid\"", "cannot change family");
    bad("name = \"sandy\"\ndensity_kg_m3 = 1.0", "no built-in material");
    bad("name = \"sand\"\ncolour_rgb = [300, 0, 0]", "0 to 255");
    bad("name = \"sand\"\nfriction_angle_deg = 1e40", "finite number");
    bad("name = \"water\"\nboil_c = -5.0", "boil");
    bad("name = \"sand\"\nyoungs_modulus_pa = 5e12", "diamond");
    // The new kinds go through as the file writes them: a pore table, a wetting angle, a hold.
    let ok = "[[material]]\nname = \"sand\"\npore = { porosity = 0.4, residual = 0.045, vg_alpha_per_m = 14.5, vg_n = 2.68, suction_m = 0.0495 }\n\
              [[material]]\nname = \"water\"\nwetting = { surface_tension_n_m = 0.07274, contact_angle_deg = 120.0 }\n";
    let t = Overrides::parse(ok).unwrap().table().unwrap();
    assert_eq!(t.get(t.id("sand").unwrap()).unwrap().pore.as_ref().map(|p| p.porosity), Some(0.4));
    assert_eq!(t.get(t.id("water").unwrap()).unwrap().wetting.as_ref().map(|w| w.contact_angle_deg), Some(120.0));
    let twice = "[[material]]\nname = \"sand\"\n[[material]]\nname = \"sand\"\n";
    assert!(Overrides::parse(twice).unwrap_err().0.contains("twice"));
}

#[test]
fn a_whole_row_takes_out_the_keys_it_leaves_out() {
    let whole = Overrides::default().export(true, true).unwrap();
    let water = whole.split("[[material]]").find(|b| b.contains("name = \"water\"")).unwrap();
    let cut: String = water.lines().filter(|l| !l.starts_with("absorption_per_m")).map(|l| format!("{l}\n")).collect();
    let o = Overrides::parse(&format!("[[material]]{cut}")).unwrap();
    assert_eq!(o.rows()[0].1.get("absorption_per_m"), Some(&Patch::Unset));
    let cut: String = water.lines().filter(|l| !l.starts_with("viscosity_pa_s")).map(|l| format!("{l}\n")).collect();
    assert!(Overrides::parse(&format!("[[material]]{cut}")).unwrap_err().0.contains("viscosity_pa_s is missing"));
}

#[test]
fn the_panel_json_names_every_row() {
    let d = json::defaults().unwrap();
    assert!(d.starts_with("{\"version\":1,"));
    let t = Table::builtin().unwrap();
    assert_eq!(d.matches("\"family\":").count(), t.len());
    let o = json::overrides(&Overrides::parse(CHANGES).unwrap());
    assert!(o.contains("\"absorption_per_m\":null"), "{o}");
    assert!(o.contains("\"friction_angle_deg\":20.0"), "{o}");
}
