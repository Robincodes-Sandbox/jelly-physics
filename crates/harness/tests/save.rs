//! Save files (ADR 0031): a sim saved mid-run and restored into a fresh one hashes as the saved one did, and matter
//! steps on from it bit for bit, the friction's warm start included. Bodies come back in pose; rapier's contact
//! caches do not, so a body's later steps are only close.

use jp_harness::run::{commands_at, new_sim};
use jp_harness::scenes::{SceneId, WALL};
use jp_sim::{Command, Launch, PixelRect, SaveHeader, Sim};

const S: f32 = 0.015;

fn busy(body: bool) -> (Sim, jp_harness::scenes::Scene) {
    let (mut sim, sc) = new_sim(SceneId::Sandbox, S).unwrap();
    let (water, gravel, sand, rock) = ["water", "gravel", "sand", "rock"].map(|n| sim.table.id(n).unwrap()).into();
    sim.advance(&commands_at(&sc, 0));
    let mut cmds = vec![
        Command::Fill { material: gravel, rect: PixelRect { x0: 60, y0: WALL, x1: 120, y1: WALL + 30 } },
        Command::Fill { material: water, rect: PixelRect { x0: 140, y0: WALL, x1: 200, y1: WALL + 40 } },
        Command::Pour { material: sand, x: 90, y: WALL + 80, width: 6, rows_per_s: 60.0, duration_ticks: 200 },
    ];
    if body {
        cmds.push(Command::Body { material: rock, rect: PixelRect { x0: 230, y0: WALL + 20, x1: 240, y1: WALL + 28 }, launch: Launch::default() });
    }
    sim.advance(&cmds);
    for t in 2..120 {
        sim.advance(&commands_at(&sc, t));
    }
    (sim, sc)
}

fn reload(bytes: &[u8]) -> Sim {
    let head = SaveHeader::read(bytes).unwrap();
    let (mut sim, _) = new_sim(SceneId::from_index(head.scene).unwrap(), head.pixel_size_m).unwrap();
    sim.restore(bytes).unwrap();
    sim
}

#[test]
fn matter_round_trips_and_steps_on_exactly() {
    let (mut a, sc) = busy(false);
    let bytes = a.save(3, "sandbox");
    let mut b = reload(&bytes);
    assert_eq!(a.hash(), b.hash());
    assert_eq!(b.save(3, "sandbox"), bytes);
    for _ in 0..90 {
        let t = a.tick;
        a.advance(&commands_at(&sc, t));
        b.advance(&commands_at(&sc, t));
    }
    assert_eq!(a.hash(), b.hash(), "a restored sim diverged within 90 ticks");
}

#[test]
fn bodies_come_back_in_pose() {
    let (a, _) = busy(true);
    let b = reload(&a.save(3, "sandbox"));
    assert_eq!(a.hash(), b.hash());
    assert_eq!(b.bodies.next_id(), a.bodies.next_id());
}

#[test]
fn damaged_files_are_refused() {
    let (a, _) = busy(false);
    let bytes = a.save(3, "sandbox");
    let (mut b, _) = new_sim(SceneId::Sandbox, S).unwrap();
    assert!(b.restore(&bytes[..bytes.len() / 2]).is_err());
    assert!(b.restore(b"not a save").is_err());
    let (mut c, _) = new_sim(SceneId::Sandbox, 0.01).unwrap();
    assert!(c.restore(&bytes).is_err(), "a save at another pixel size must not load");
}
