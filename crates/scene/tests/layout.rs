//! pixel-game-4#224, BRIEF 5.8: the platforms layout, laid in metres and fitted to the sandbox, and its ground falling
//! where a cut leaves it without a root.

use jp_scene::layout::{self, Laid};
use jp_scene::scenes::{PLAY_PIXEL_M, SceneId};
use jp_scene::start::{commands_at, new_sim};
use jp_sim::{Command, PixelRect, Sim};

fn platforms(pixel_size_m: f32) -> (Sim, Laid) {
    let (mut sim, sc) = new_sim(SceneId::Sandbox, pixel_size_m).unwrap();
    sim.advance_with(&commands_at(&sc, 0), |_, _, _, _| Ok::<_, String>(Default::default())).unwrap();
    let laid = layout::lay("platforms", &sim.table, pixel_size_m).unwrap();
    layout::apply(&mut sim, &laid);
    (sim, laid)
}

fn cut(sim: &mut Sim, rect: PixelRect) -> jp_sim::Detached {
    sim.edit(&Command::Erase { rect });
    sim.detach(&[rect])
}

/// Layout metres to world pixels at the play pixel's fit, each edge on a whole 2 px cell as the layout lays it.
fn at(laid: &Laid, x_m: f32, y_m: f32) -> (i32, i32) {
    let o = jp_scene::scenes::WALL;
    let px = |m: f32| ((m * laid.px_per_m / 2.0).round() * 2.0) as i32 + o;
    (px(x_m), px(y_m))
}

#[test]
fn the_layout_is_the_same_at_any_pixel_the_sandbox_takes_whole() {
    // At 1.5 cm and at 15 cm the sandbox is 400 by 220 pixels inside, so the fitted layout is the same pixels: 1:1 at
    // 15 cm, a 1:10 model at 1.5 cm. At 0.75 cm (density 2) it is twice the pixels, each edge within one.
    let (a, b) = (layout::lay("platforms", &new_sim(SceneId::Sandbox, PLAY_PIXEL_M).unwrap().0.table, PLAY_PIXEL_M).unwrap(), {
        let t = new_sim(SceneId::Sandbox, 0.15).unwrap().0.table;
        layout::lay("platforms", &t, 0.15).unwrap()
    });
    assert_eq!(a, b);
    assert!((a.px_per_m - 400.0 / 60.0).abs() < 1e-4);
    let t = new_sim(SceneId::Sandbox, PLAY_PIXEL_M / 2.0).unwrap().0.table;
    let c = layout::lay("platforms", &t, PLAY_PIXEL_M / 2.0).unwrap();
    assert_eq!(a.solid.len(), c.solid.len());
    for ((m, r), (n, q)) in a.solid.iter().zip(&c.solid) {
        assert_eq!(m, n);
        // The wall is WALL pixels a density: 4 at 1, 8 at 2.
        let two = |v: i32| 2 * (v - 4) + 8;
        for (u, v) in [(r.x0, q.x0), (r.x1, q.x1), (r.y0, q.y0), (r.y1, q.y1)] {
            assert!((two(u) - v).abs() <= 1, "{r:?} at density 2 is {q:?}");
        }
    }
}

#[test]
fn nothing_falls_until_something_is_cut() {
    let (mut sim, laid) = platforms(PLAY_PIXEL_M);
    let everything: Vec<PixelRect> = laid.solid.iter().map(|(_, r)| *r).collect();
    let d = sim.detach(&everything);
    assert_eq!(d.pixels, 0, "{d:?}");
    assert_eq!(laid.loose.len(), 1, "the pool's water");
}

#[test]
fn an_edge_hit_on_the_concrete_drops_its_end() {
    let (mut sim, laid) = platforms(PLAY_PIXEL_M);
    // Concrete over the chasm, x 21..35 m at 17..18.2 m, anchors to 28.5 m: a cut at 32 m drops 32.3..35 m.
    let (x, y) = at(&laid, 32.0, 17.0);
    let (_, top) = at(&laid, 0.0, 18.2);
    let d = cut(&mut sim, PixelRect { x0: x, y0: y - 1, x1: x + 2, y1: top + 1 });
    assert_eq!(d.bodies.len(), 1, "{d:?}");
    assert!(d.loose.is_empty());
    let (end, _) = at(&laid, 35.0, 0.0);
    assert_eq!(d.rects[0].x0, x + 2);
    assert_eq!(d.rects[0].x1, end);
}

#[test]
fn the_bridge_keeps_both_halves_after_one_cut_and_drops_its_span_after_two() {
    let (mut sim, laid) = platforms(PLAY_PIXEL_M);
    let (_, y0) = at(&laid, 0.0, 25.9);
    let (_, y1) = at(&laid, 0.0, 26.5);
    let (a, _) = at(&laid, 28.0, 0.0);
    let (b, _) = at(&laid, 32.0, 0.0);
    let d = cut(&mut sim, PixelRect { x0: a, y0, x1: a + 2, y1 });
    assert_eq!(d.pixels, 0, "each half still reaches its pier: {d:?}");
    let d = cut(&mut sim, PixelRect { x0: b, y0, x1: b + 2, y1 });
    assert_eq!(d.bodies.len(), 1);
    assert_eq!(d.pixels as i32, (b - a - 2) * (y1 - y0));
}

#[test]
fn sand_on_rock_pours_off_when_its_support_is_cut() {
    let (mut sim, laid) = platforms(PLAY_PIXEL_M);
    // Sand on rock, x 35..47 m, anchors 38..39.5 and 42.5..44: a cut through the whole thickness at 36.5 m drops
    // 35..36.5 m, its rock as a body and its packed sand as sand.
    let (x, y) = at(&laid, 36.5, 11.0);
    let (_, top) = at(&laid, 0.0, 13.7);
    let (x0, _) = at(&laid, 35.0, 0.0);
    let d = cut(&mut sim, PixelRect { x0: x, y0: y - 1, x1: x + 2, y1: top + 1 });
    assert_eq!(d.bodies.len(), 1);
    let sand = sim.table.id("sand").unwrap();
    let rows = top - at(&laid, 0.0, 12.5).1;
    assert_eq!(d.loose.len() as i32, (x - x0) * rows);
    assert!(d.loose.iter().all(|l| l.material == sand));
}

#[test]
fn undercutting_the_left_ledge_drops_the_overhang() {
    let (mut sim, laid) = platforms(PLAY_PIXEL_M);
    // The ledge, x 0..8 m and 8.45 m high, and the ground after it, 5.05 m, rest on the floor. A tunnel 1..2 m up
    // under 0..12 m leaves the rock over it held through what is beside it; cuts down from the top at 6 m and 11 m
    // leave 6..11 m over the tunnel joined to nothing.
    let (x0, y0) = at(&laid, 0.0, 1.0);
    let (x1, y1) = at(&laid, 12.0, 2.0);
    let d = cut(&mut sim, PixelRect { x0, y0, x1, y1 });
    assert_eq!(d.pixels, 0, "the rock above still meets the wall: {d:?}");
    let (a, _) = at(&laid, 6.0, 0.0);
    let (b, _) = at(&laid, 11.0, 0.0);
    let (_, top) = at(&laid, 0.0, 8.45);
    assert_eq!(cut(&mut sim, PixelRect { x0: b, y0: y1, x1: b + 2, y1: top + 1 }).pixels, 0);
    let d = cut(&mut sim, PixelRect { x0: a, y0: y1, x1: a + 2, y1: top + 1 });
    assert!(d.bodies.len() == 1 && !d.loose.is_empty(), "rock as a body, soil and turf as grains: {d:?}");
    assert_eq!(d.rects.iter().map(|r| r.x0).min(), Some(a + 2));
}

#[cfg(feature = "gpu")]
#[test]
fn laid_ground_shows_its_edges_and_anchors_and_other_ground_looks_as_before() {
    let (sim, laid) = platforms(PLAY_PIXEL_M);
    let luma = |x: i32, y: i32| {
        let c = jp_scene::look::ground_colours(&sim, x, y, x + 1, y + 1)[0].unwrap();
        c.iter().map(|&v| u32::from(v)).sum::<u32>()
    };
    let plain = |x: i32, y: i32| {
        let p = sim.world.pixel(x, y);
        jp_render::pixel_rgb(sim.table.get(p.material).unwrap(), p.seed)
    };
    // The concrete platform, 21..33 m at 17 m, 1.2 m thick: its underside rim against its middle row, column by column.
    let (x0, y0) = at(&laid, 26.0, 17.0);
    let (_, y1) = at(&laid, 26.0, 18.2);
    let mid = (y0 + y1) / 2;
    let darker = (x0..x0 + 10).filter(|&x| luma(x, y0) * 100 < luma(x, mid) * 80).count();
    assert!(darker >= 9, "the underside reads darker: {darker} of 10");
    // An anchor span, 22.5..24 m, darker than the held concrete beside it, in the same middle row on average.
    let (a0, _) = at(&laid, 22.6, 17.0);
    let (h0, _) = at(&laid, 25.0, 17.0);
    let (anchor, held): (u32, u32) = ((a0..a0 + 6).map(|x| luma(x, mid)).sum(), (h0..h0 + 6).map(|x| luma(x, mid)).sum());
    assert!(anchor * 100 < held * 95, "anchor {anchor} held {held}");
    // The sandbox's own floor is not laid: its colours are the material's as before.
    assert_eq!(jp_scene::look::ground_colours(&sim, 100, 1, 101, 2)[0], Some(plain(100, 1)));
}
