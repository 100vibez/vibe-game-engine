use super::*;

mod construction;

/// The numbers of the tile, from 0 to 1.
fn numbers() -> Vec<f32> {
    let bytes = texels().iter();
    bytes
        .map(|&texel| (f32::from(texel) + 0.5) / 256.0)
        .collect()
}

/// The spread of the means of `numbers` over every square of `side` texels of the tile.
fn spread_of_means(numbers: &[f32], side: usize) -> f32 {
    let mean_at = |place: usize| {
        let (x, y) = (place % SIDE, place / SIDE);
        let square =
            (0..side * side).map(|at| ((y + at / side) % SIDE) * SIDE + (x + at % side) % SIDE);
        square.map(|at| numbers[at]).sum::<f32>() / (side * side) as f32
    };
    let means: Vec<f32> = (0..PLACES).map(mean_at).collect();
    let mean = means.iter().sum::<f32>() / PLACES as f32;
    let squares: f32 = means.iter().map(|value| (value - mean).powi(2)).sum();
    (squares / PLACES as f32).sqrt()
}

#[test]
fn req_rnd_108_the_tile_has_every_value_as_often_as_every_other() {
    assert_eq!(texels().len(), PLACES);
    let mut counts = [0; 256];
    for &texel in texels() {
        counts[usize::from(texel)] += 1;
    }
    assert_eq!(counts, [PLACES / 256; 256]);
}

#[test]
fn req_rnd_108_the_numbers_are_spread_evenly_at_every_level() {
    // Plain random numbers from 0 to 1 have a spread of 0.289; their means over 13 x 13
    // texels have a thirteenth of it, 0.022.
    let numbers = numbers();
    let whole = spread_of_means(&numbers, 13);
    assert!(whole < 0.008, "{whole}");
    // The lowest eighth and the highest eighth, which triangular noise of one step to each
    // side turns into a step down and a step up. By chance: 0.331 / 13 = 0.025.
    let parts: [fn(f32) -> bool; 2] = [|value| value < 0.125, |value| value >= 0.875];
    for (name, part) in ["lowest", "highest"].into_iter().zip(parts) {
        let part = |value: &f32| f32::from(u8::from(part(*value)));
        let part: Vec<f32> = numbers.iter().map(part).collect();
        let spread = spread_of_means(&part, 13);
        assert!(spread < 0.012, "{name} eighth: {spread}");
    }
}
