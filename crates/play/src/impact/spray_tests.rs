use super::*;

/// Recorded launch and flight data, same 45-degree launch and 5 cm-mass budget for both revisions.
#[test]
fn fragment_size_table() {
    for (lo, hi) in [(0.001, 0.002), (0.004, 0.006), (0.010, 0.015)] {
        let mut draws = Draws::new(41);
        let mut events = Vec::new();
        let mut row = debris(Kind::Ground, 2300.0, 0.0);
        row.range = (lo, hi);
        let b = Budget {
            at: (0.0, 0.0),
            n: (0.0, 1.0),
            d: (0.0, -1.0),
            mass_kg: 0.05,
            ke_j: row.share * 100.0,
            density: 2300.0,
            material: 1,
            debris: row,
            froude_m_s: 0.0,
            seeds: Vec::new(),
        };
        spray(&mut events, &mut draws, &b);
        let mut speed = Vec::new();
        let mut range = Vec::new();
        for e in events.as_chunks::<6>().0 {
            let d = (e[5] % 32.0) * 0.001;
            let (mut x, mut y, mut vx, mut vy) = (0.0f32, 0.0f32, e[3], e[4]);
            speed.push(vx.hypot(vy));
            // Same quadratic drag as the viewer; 1 ms flight until the launch plane, at most ten seconds.
            let k = 3.0 * 1.2 / (4.0 * b.density * d);
            for _ in 0..10000 {
                let f = 1.0 / (1.0 + k * vx.hypot(vy) * 0.001);
                vx *= f;
                vy = vy * f - 9.81 * 0.001;
                x += vx * 0.001;
                y += vy * 0.001;
                if y < 0.0 {
                    break;
                }
            }
            range.push(x.abs());
        }
        speed.sort_by(f32::total_cmp);
        range.sort_by(f32::total_cmp);
        println!(
            "fragment {}-{} mm: n={} median_speed={:.4} m/s max_speed={:.4} m/s median_range={:.4} m max_range={:.4} m",
            lo * 1000.0,
            hi * 1000.0,
            speed.len(),
            speed[speed.len() / 2],
            speed.last().unwrap(),
            range[range.len() / 2],
            range.last().unwrap()
        );
    }
}

#[test]
fn one_impulse_launches_larger_fragments_more_slowly() {
    let impulse_ns = 0.001;
    let small = impulse_speed(impulse_ns, 0.0001);
    let large = impulse_speed(impulse_ns, 0.001);
    assert!((small / large - 10.0).abs() < 1e-5);
    assert!((small * 0.0001 - impulse_ns).abs() < 1e-8);
}

#[test]
fn spray_cannot_spend_more_than_its_energy_partition() {
    let mut row = debris(Kind::Ground, 2300.0, 0.0);
    // Equal 1 mm pieces avoid quantisation of event diameters in the energy measurement.
    row.range = (0.001, 0.001);
    let b = Budget {
        at: (0.0, 0.0),
        n: (0.0, 1.0),
        d: (0.0, -1.0),
        mass_kg: 0.05,
        ke_j: row.share * 100.0,
        density: 2300.0,
        material: 1,
        debris: row,
        froude_m_s: 0.0,
        seeds: Vec::new(),
    };
    let mut events = Vec::new();
    let drawn = spray(&mut events, &mut Draws::new(41), &b);
    let m = b.density * std::f32::consts::PI / 6.0 * 0.001f32.powi(3);
    let energy: f32 = events.as_chunks::<6>().0.iter().map(|e| 0.5 * m * (e[3] * e[3] + e[4] * e[4])).sum();
    assert!(energy <= b.ke_j * drawn / b.mass_kg * (1.0 + 1e-5));
}

/// A budget of `kind` whose energy is ample for its mass, for a crater whose sqrt(g R) is `froude_m_s`.
fn ample(kind: Kind, density: f32, froude_m_s: f32) -> Budget {
    let debris = debris(kind, density, 0.0);
    Budget { at: (0.0, 0.0), n: (0.0, 1.0), d: (0.0, -1.0), mass_kg: 0.002, ke_j: 50.0, density, material: 1, debris, froude_m_s, seeds: Vec::new() }
}

fn median_speed(events: &[f32]) -> f32 {
    let mut v: Vec<f32> = events.as_chunks::<6>().0.iter().map(|e| e[3].hypot(e[4])).collect();
    v.sort_by(f32::total_cmp);
    v[v.len() / 2]
}

/// Grains and droplets with energy to spare leave at the gravity regime's median for the crater (Housen and Holsapple
/// 2011), and ten times the crater throws them sqrt(10) times faster: the ejecta land in the same pixels.
#[test]
fn ample_energy_leaves_at_the_papers_median() {
    for (kind, density, row) in [(Kind::Grains, 1600.0, crate::ejecta::SAND), (Kind::Liquid, 1000.0, crate::ejecta::WATER)] {
        let mut medians = Vec::new();
        for froude_m_s in [0.5, 0.5 * 10f32.sqrt()] {
            let b = ample(kind, density, froude_m_s);
            let mut events = Vec::new();
            spray(&mut events, &mut Draws::new(3), &b);
            let m = median_speed(&events) / froude_m_s;
            assert!((m - row.median()).abs() < 0.02 * row.median(), "{kind:?}: median {m} sqrt(gR), paper {}", row.median());
            medians.push(m);
        }
        assert!((medians[0] - medians[1]).abs() < 1e-3 * medians[0], "{kind:?}: {medians:?}");
    }
}

/// Droplets short of energy are fewer, not slower: the median holds and they carry no more than the budget.
#[test]
fn droplets_short_of_energy_are_fewer_not_slower() {
    let mut b = ample(Kind::Liquid, 1000.0, 1.0);
    // Equal 1 mm drops, the size the events carry exactly.
    b.debris.range = (0.001, 0.001);
    let mut full = Vec::new();
    spray(&mut full, &mut Draws::new(3), &b);
    b.ke_j = 2e-6;
    let mut short = Vec::new();
    spray(&mut short, &mut Draws::new(3), &b);
    assert!(short.len() < full.len() && !short.is_empty());
    let n = short.len() / 6;
    assert!(n > 1, "a droplet or none");
    let e: f32 = short
        .as_chunks::<6>()
        .0
        .iter()
        .map(|e| {
            let d = (e[5] % 32.0) * 1e-3;
            0.5 * 1000.0 * std::f32::consts::PI / 6.0 * d * d * d * (e[3] * e[3] + e[4] * e[4])
        })
        .sum();
    println!("droplets: {} of {} at {:.3} m/s, {e:.2e} of {:.2e} J", n, full.len() / 6, median_speed(&short), b.ke_j);
    assert!(e <= b.ke_j * (1.0 + 1e-3), "{e} J of {} J", b.ke_j);
    // The survivors are the first drawn, so their own median strays from the whole's by the sample alone.
    let m = median_speed(&short);
    assert!(m > crate::ejecta::WATER.median() / 2.0 && m < crate::ejecta::WATER.median() * 2.0, "median {m}");
}
