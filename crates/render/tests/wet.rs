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
