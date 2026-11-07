//! The CPU's wet darkening against the GPU view's (pixel-game-4#160): the same constants, and the curve's ends.

#[test]
fn wet_matches_the_view_shader() {
    let src = include_str!("../../gpu/src/shaders/view.wgsl");
    assert!(src.contains(&format!("const WET_DARK: f32 = {:?};", jp_render::WET_DARK)));
    assert!(src.contains(&format!("const WET_THETA: f32 = {:?};", jp_render::WET_THETA)));
    assert!(src.contains("1.0 - WET_DARK * (1.0 - exp(-f32(w & 0x00ffffffu) / 8388608.0 / WET_THETA))"));
    let sand = [214, 184, 120];
    assert_eq!(jp_render::wet(sand, 0.0), sand);
    let full = jp_render::wet(sand, 0.43);
    assert!(full.iter().zip(sand).all(|(w, d)| (i32::from(*w) - i32::from(d) / 2).abs() <= 1), "{full:?}");
}

#[test]
fn stain_matches_the_view_shader() {
    let src = include_str!("../../gpu/src/shaders/view.wgsl");
    assert!(src.contains(&format!("const STAIN_STEPS: f32 = {:?};", jp_render::STAIN_STEPS)));
    assert!(
        src.contains("let weight = floor(f32(t >> 24u) / 255.0 * (1.0 - exp(-f32(w & 0x00ffffffu) / 8388608.0 / WET_THETA)) * STAIN_STEPS) / STAIN_STEPS;")
    );
    assert!(src.contains("(f32(c & 255u) * (1.0 - weight) + f32(t & 255u) * weight) * k"));
    let (snow, juice) = ([236, 240, 246], [255, 140, 0]);
    for theta in [0.0, 0.001, 0.02, 0.1, 0.6] {
        assert_eq!(jp_render::stained(snow, theta, juice, 0.0), jp_render::wet(snow, theta), "strength 0 is water's colour");
    }
    let left = jp_render::stained(snow, 0.02, juice, 0.8);
    assert!(left[2] + 40 < jp_render::wet(snow, 0.02)[2], "juice left at theta_r tints the grain orange: {left:?}");
    assert_eq!(jp_render::stained(snow, 0.0005, juice, 0.8), jp_render::wet(snow, 0.0005), "a trace rounds to no tint");
}
