//! The game's rules end to end through `Play` (pixel-game-4#14, ADR 0066): a seed fixes every event; a shot carries
//! the momentum it reports as recoil; a grenade rests where it lands on concrete and bursts on its fuse into fragments at the
//! Gurney speed.

mod common;
use common::{Grid, TICK_S};
use jp_play::{Flown, Play};

/// Sand under water beside concrete, 3 cm pixels, gravity on.
fn world() -> Grid {
    let mut g = Grid::new(200, 100, 0.03, 9.81);
    g.fill("sand", (0, 0), (120, 30));
    g.fill("water", (0, 30), (120, 45));
    g.fill("concrete", (120, 0), (200, 50));
    g
}

/// Every event of a rifle, a shotgun and a grenade fired into [`world`] over two seconds, as text.
fn run(seed: u64) -> Vec<String> {
    let mut g = world();
    let mut p = Play::new(seed).unwrap();
    let mut out = Vec::new();
    for t in 0..120 {
        if t % 20 == 0 {
            for gun in 0..p.guns.len() {
                p.fire(gun, 20.0, 80.0, -0.4 - 0.1 * gun as f32);
            }
        }
        for f in p.fly(&mut g, TICK_S) {
            out.push(format!("{t} {f:?}"));
        }
        p.place(&mut g);
    }
    out
}

#[test]
fn a_seed_fixes_every_event() {
    let a = run(7);
    assert!(a.len() > 100, "{} events", a.len());
    assert!(a.iter().any(|e| e.contains("Blast")) && a.iter().any(|e| e.contains("Chip")), "a burst and a chip");
    assert_eq!(a, run(7));
    assert_ne!(a, run(8));
}

#[test]
fn a_shot_carries_the_momentum_it_reports() {
    let mut p = Play::new(3).unwrap();
    let shotgun = p.guns.iter().position(|g| g.name == "shotgun").unwrap();
    let recoil = p.fire(shotgun, 10.0, 10.0, 0.3);
    let carried: f32 = p.flight.bodies.iter().map(|b| b.momentum()[0].hypot(b.momentum()[1])).sum();
    assert_eq!(p.flight.bodies.len(), 9);
    assert!((carried / recoil - 1.0).abs() < 1e-5, "{carried} against {recoil}");
}

#[test]
fn a_grenade_rests_then_bursts_into_its_fragments() {
    let mut g = world();
    let mut p = Play::new(5).unwrap();
    let gun = p.guns.iter().position(|g| g.fuse_s.is_some()).unwrap();
    let (frags, speed) = (p.guns[gun].frags as usize, p.guns[gun].frag_speed_m_s());
    p.lob(160.0, 51.0, 1.0);
    let mut burst = None;
    for t in 1..=90 {
        let flown = p.fly(&mut g, TICK_S);
        if let Some(n) = p.flight.nades.first() {
            assert!((n.body.x - 160.0).abs() < 1.0 && n.body.y > 49.5 && n.body.y < 52.0, "tick {t}: at {} {}", n.body.x, n.body.y);
        }
        if flown.iter().any(|f| matches!(f, Flown::Blast { .. })) {
            burst = Some(t);
            let pieces: Vec<_> = p.flight.bodies.iter().filter(|b| b.id < 0).collect();
            assert_eq!(pieces.len(), frags);
            for b in pieces {
                assert!((b.speed() / speed - 1.0).abs() < 0.01, "fragment at {} m/s against {speed}", b.speed());
            }
            break;
        }
        p.place(&mut g);
    }
    assert_eq!(burst, Some(60), "the 1 s fuse");
}
