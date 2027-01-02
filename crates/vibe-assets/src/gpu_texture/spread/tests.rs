use super::*;

/// A roughness texture of one value, with all its sizes.
fn roughness(side: u32, value: u8) -> MipChain {
    let rgba: Vec<u8> = (0..side * side).flat_map(|_| [0, value, 0, 255]).collect();
    MipChain::new((side, side), &rgba, TextureContent::MetallicRoughness)
}

/// A normal map whose texels lean to the left and to the right by turns.
fn stripes(side: u32, lean: f32) -> Level {
    let stored = |x: f32| ((x + 1.0) * 127.5).round() as u8;
    let pixels = (0..side * side)
        .flat_map(|i| {
            let x = if i % 2 == 0 { lean } else { -lean };
            [stored(x), 128]
        })
        .collect();
    Level {
        width: side,
        height: side,
        pixels,
    }
}

fn roughness_of(chain: &MipChain, level: usize) -> u8 {
    chain.levels[level].pixels[0]
}

#[test]
fn equal_directions_change_nothing() {
    let mut chain = roughness(8, 100);
    let before = chain.levels.clone();
    widen(&mut chain, &stripes(8, 0.0)).expect("sizes fit");
    assert_eq!(chain.levels, before);
}

#[test]
fn the_full_size_keeps_its_roughness_and_smaller_ones_get_the_spread() {
    let mut chain = roughness(8, 100);
    widen(&mut chain, &stripes(8, 0.4)).expect("sizes fit");
    assert_eq!(roughness_of(&chain, 0), 100);
    // Two directions at 0.4 to either side: the mean has a length of their Z.
    let length = (1.0f32 - 0.4f32.powi(2)).sqrt();
    let spread = 2.0 * (1.0 - length) / length;
    let expected = ((100.0f32 / 255.0).powi(4) + spread).powf(0.25) * 255.0;
    for level in 1..chain.levels.len() {
        let found = f32::from(roughness_of(&chain, level));
        assert!(
            (found - expected).abs() <= 1.5,
            "level {level}: {found}, {expected}"
        );
    }
}

#[test]
fn metalness_is_not_changed() {
    let rgba: Vec<u8> = (0..16).flat_map(|_| [0, 100, 200, 255]).collect();
    let mut chain = MipChain::new((4, 4), &rgba, TextureContent::MetallicRoughness);
    widen(&mut chain, &stripes(4, 0.4)).expect("sizes fit");
    assert!(chain.levels.iter().all(|level| level.pixels[1] == 200));
}

#[test]
fn a_larger_normal_map_widens_the_full_size_too() {
    let mut chain = roughness(4, 100);
    widen(&mut chain, &stripes(8, 0.4)).expect("sizes fit");
    assert!(roughness_of(&chain, 0) > 100);
}

#[test]
fn a_smaller_normal_map_changes_nothing() {
    let mut chain = roughness(8, 100);
    let before = chain.levels.clone();
    let result = widen(&mut chain, &stripes(4, 0.4));
    assert!(matches!(result, Err(Mismatch::Size { .. })));
    assert_eq!(chain.levels, before);
}

#[test]
fn roughness_stays_at_most_one() {
    let mut chain = roughness(4, 250);
    widen(&mut chain, &stripes(4, 0.99)).expect("sizes fit");
    assert_eq!(roughness_of(&chain, 1), 255);
}

#[test]
fn other_textures_are_refused() {
    let rgba = vec![255; 4 * 4 * 4];
    let mut colors = MipChain::new((4, 4), &rgba, TextureContent::Color);
    assert_eq!(widen(&mut colors, &stripes(4, 0.4)), Err(Mismatch::Content));
}

// REQ-RND-167, criterion 4
#[test]
fn req_rnd_167_smaller_sizes_of_a_layer_of_ground_get_the_spread_of_its_directions() {
    let stripes = stripes(8, 0.4);
    let directions = stripes.pixels.as_chunks::<2>().0.iter();
    let rgba: Vec<u8> = directions.flat_map(|&[x, y]| [x, y, 100, 200]).collect();
    let ground = MipChain::new((8, 8), &rgba, TextureContent::GroundDetail);
    let mut apart = roughness(8, 100);
    widen(&mut apart, &stripes).expect("sizes fit");
    assert_eq!(ground.levels[0].pixels, rgba);
    for (level, apart) in ground.levels.iter().zip(&apart.levels).skip(1) {
        let texels = level.pixels.as_chunks::<4>().0.iter();
        for (texel, roughness) in texels.zip(apart.pixels.as_chunks::<2>().0) {
            assert_eq!([texel[2], texel[3]], [roughness[0], 200]);
            assert!(texel[2] > 100, "{texel:?}");
        }
    }
}
