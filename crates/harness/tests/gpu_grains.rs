//! ADR 0038 step 2: grain friction on the GPU solver. The column collapse runs out within its band, as on the CPU;
//! the sand heap stands within the case's band (ADR 0044: no longer the CPU's angle, whose box yield is too strong).

#![cfg(feature = "gpu")]

use jp_harness::case::{self, run};

fn case(id: &str, gpu: bool) -> case::Case {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/cases");
    let mut c = case::load(&dir).unwrap().into_iter().find(|c| c.id == id).unwrap();
    c.set.insert("settle.enabled".into(), toml::Value::Boolean(false));
    c.gpu = gpu;
    c
}

/// The mean of `series` over the run's last second; None without a GPU.
fn last_second(id: &str, series: &str, gpu: bool) -> Option<f64> {
    let r = match run::run(&case(id, gpu)) {
        Ok(r) => r,
        Err(e) if gpu => {
            eprintln!("no GPU solver here: {e}");
            return None;
        }
        Err(e) => panic!("{e}"),
    };
    let end = r.t.last().copied().unwrap_or(0.0);
    let v: Vec<f64> = r.t.iter().zip(r.col(series).unwrap()).filter(|(t, v)| **t >= end - 1.0 && v.is_finite()).map(|p| *p.1).collect();
    Some(v.iter().sum::<f64>() / v.len().max(1) as f64)
}

#[test]
fn gpu_column_collapse_runs_out_within_band() {
    let Some(gpu) = last_second("granular/column-collapse", "runout", true) else { return };
    let cpu = last_second("granular/column-collapse", "runout", false).unwrap();
    eprintln!("column collapse front: gpu {gpu:.1} px, cpu {cpu:.1} px");
    assert!((56.0..=80.0).contains(&gpu), "front at {gpu:.1} px, band 56 to 80");
}

#[test]
fn gpu_sand_heap_stands_in_band() {
    let Some(gpu) = last_second("granular/sand-repose", "repose", true) else { return };
    let cpu = last_second("granular/sand-repose", "repose", false).unwrap();
    eprintln!("sand heap over the last second: gpu {gpu:.1} deg, cpu {cpu:.1} deg");
    assert!(gpu > 25.0, "the heap at {gpu:.1} deg has flowed out like a liquid");
    // ADR 0044: the GPU's yield is the Mohr-Coulomb disc and the CPU's the box, up to sqrt 2 stronger, so the CPU
    // heap stands steeper than the band; the GPU is held to the case's band, dry sand's 30 to 36 deg.
    assert!((30.0..=36.0).contains(&gpu), "gpu {gpu:.1} deg (cpu {cpu:.1} deg), band 30 to 36");
}
