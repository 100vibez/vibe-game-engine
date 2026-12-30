//! What of the table of the looks a frame reads (REQ-RND-160, ADR-0218): the air of a look
//! counts only in fog that reads it, and a row that says nothing is left out of the G-buffer.

use super::{LookRows, LookUniform, MAX_LOOKS};
use crate::fog::FogUniform;

/// The table as the shaders read it in the fog of a frame: the bands as they are, and no air
/// where none is read. `fog` is the fog as it is drawn, after [`FogUniform::lit_by`]. Without
/// fog that is drawn no air counts, and the air away from the sun counts only in fog that has
/// a second colour, under a sun. Tables that differ only in air that is not read give the same
/// picture, and the same rows here.
#[must_use]
pub fn rows_in_effect(rows: &LookRows, fog: &FogUniform) -> LookRows {
    let in_fog = fog.mode_enabled[1] > 0.0;
    let away = in_fog && fog.turn[2] > 0.0;
    rows.map(|row| LookUniform {
        air: if in_fog { row.air } else { [0.0; 4] },
        air_away: if away { row.air_away } else { [0.0; 4] },
        ..row
    })
}

/// Whether a row of `rows`, which are those of [`rows_in_effect`], says anything: it has bands
/// or air. A frame in which none does is drawn as one of a scene without looks, with the same
/// shaders. Two shaders that do the same sums can differ in the last bit, because a compiler
/// may join a product and a sum in one of them and not in the other; one shader cannot
/// (REQ-RND-160, criterion 5).
#[must_use]
pub fn any_row_says_something(rows: &LookRows) -> bool {
    let is_silent =
        |row: &LookUniform| row.low[3] == 0.0 && row.air == [0.0; 4] && row.air_away == [0.0; 4];
    !rows.iter().all(is_silent)
}

/// The rows that the G-buffer leaves out, as bits (ADR-0218): their pixels are written as
/// those of row 0, with the occlusion of the material as it is, to the last bit. `rows` are
/// those of [`rows_in_effect`]. A row is left out when its look has no bands (`without_bands`,
/// from [`LookNames::without_bands`](super::LookNames::without_bands)) and no air that counts;
/// and only where row 0 is of that kind too, because the pass that lights all pixels at once
/// reads such a pixel as row 0. A look of bands is never left out (REQ-RND-160).
#[must_use]
pub fn rows_left_out(rows: &LookRows, without_bands: u32) -> u32 {
    let says_nothing = |row: usize| {
        let no_air = rows[row].air == [0.0; 4] && rows[row].air_away == [0.0; 4];
        (without_bands >> row) & 1 == 1 && no_air
    };
    if !says_nothing(0) {
        return 0;
    }
    let named = (1..=MAX_LOOKS).filter(|row| says_nothing(*row));
    named.fold(0, |bits, row| bits | (1u32 << row))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::{LookAir, LookNames, SurfaceLook, SurfaceLooks};

    /// Fog that is drawn: of two colours under a sun, or of one.
    fn fog(two_colours: bool) -> FogUniform {
        let mut fog = FogUniform::new();
        fog.mode_enabled[1] = 1.0;
        fog.turn[2] = f32::from(u8::from(two_colours));
        fog
    }

    /// A look without bands with the air `depth` and, away from the sun, `away`.
    fn plain(name: &str, depth: f32, away: f32) -> SurfaceLook {
        SurfaceLook {
            bands: false,
            air: Some(LookAir {
                depth: [depth, 0.0, 0.0],
                away: Some([away, 0.0, 0.0]),
            }),
            ..SurfaceLook::named(name)
        }
    }

    /// The rows of `looks` that the G-buffer leaves out: without fog, and in fog of two
    /// colours under a sun.
    fn left_out(names: &mut LookNames, looks: &SurfaceLooks) -> [u32; 2] {
        let (rows, plain) = (names.rows(looks), names.without_bands(looks));
        let fogs = [FogUniform::new(), fog(true)];
        fogs.map(|fog| rows_left_out(&rows_in_effect(&rows, &fog), plain))
    }

    // REQ-RND-160, criterion 5: what keeps the occlusion of a material as it is.
    #[test]
    fn req_rnd_160_a_look_without_bands_is_left_out_while_its_air_does_not_count() {
        let banded = SurfaceLook::named("wood");
        let mut looks = SurfaceLooks {
            looks: vec![banded, plain("hill", 0.4, 0.4), plain("board", 0.0, 0.0)],
            default_look: None,
        };
        let names = &mut LookNames::default();
        // Row 1 has bands. The air of row 2 counts in fog, row 3 has none.
        assert_eq!(left_out(names, &looks), [0b1100, 0b1000]);
        looks.looks[1] = plain("hill", 0.4, 0.0);
        assert_eq!(left_out(names, &looks)[1], 0b1000, "air towards the sun");
        // A pixel without a row is read as the look of materials that name none.
        looks.default_look = Some("wood".into());
        assert_eq!(left_out(names, &looks), [0, 0], "which has bands here");
        looks.default_look = Some("hill".into());
        assert_eq!(left_out(names, &looks), [0b1100, 0], "and air here");
        looks.default_look = Some("board".into());
        assert_eq!(left_out(names, &looks), [0b1100, 0b1000]);
        // A row whose look the scene does not hold is written as before looks had air.
        looks.looks.pop();
        looks.default_look = None;
        assert_eq!(names.row_of(Some("gone")), 4);
        assert_eq!(left_out(names, &looks), [0b0100, 0]);
    }

    // REQ-RND-160, criteria 3 and 5: air that the fog of a frame does not read is no air, in
    // the row of a name and in row 0.
    #[test]
    fn req_rnd_160_air_that_the_fog_does_not_read_is_not_in_effect() {
        let looks = SurfaceLooks {
            looks: vec![
                plain("away", 0.0, 0.3),
                plain("both", 0.2, 0.3),
                SurfaceLook::named("wood"),
            ],
            default_look: Some("away".into()),
        };
        let names = &mut LookNames::default();
        let (rows, plain) = (names.rows(&looks), names.without_bands(&looks));
        let left_out = |fog: &FogUniform| rows_left_out(&rows_in_effect(&rows, fog), plain);
        let speaks = |fog: &FogUniform| any_row_says_something(&rows_in_effect(&rows, fog));
        assert!(speaks(&FogUniform::new()), "the look with bands");
        // The second air alone says nothing in fog of one colour; the first is read there.
        assert_eq!(left_out(&fog(false)), 0b0010);
        assert_eq!(left_out(&fog(true)), 0, "fog of two colours under a sun");
        assert_eq!(left_out(&FogUniform::new()), 0b0110, "no fog");
        assert_eq!(rows_in_effect(&rows, &fog(true)), rows, "all of it is read");
        let one = rows_in_effect(&rows, &fog(false));
        assert_eq!((one[2].air[0], one[2].air_away[0]), (0.2, 0.0));
        let none = rows_in_effect(&rows, &FogUniform::new());
        assert_eq!((none[2].air, none[2].air_away), ([0.0; 4], [0.0; 4]));
        assert_eq!((none[3], one[3]), (rows[3], rows[3]), "the bands stay");
    }
}
