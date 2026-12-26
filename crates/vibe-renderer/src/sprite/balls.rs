//! A ball around each sprite, for the glow of those beside the picture (REQ-RND-111).

use glam::Vec3;

use super::{SpriteRow, SpriteRun};

/// Where a sprite is at most, also when it turns to the camera, and how bright it can be.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SpriteBall {
    pub middle: Vec3,
    pub radius: f32,
    /// The brightest channel of its colour, over a white picture.
    pub light: f32,
}

impl SpriteBall {
    /// `size` is that of the picture, for a sprite that shows all of it.
    pub fn of(row: &SpriteRow, size: [u32; 2]) -> Self {
        let [_, _, width, height] = row.rect.map(u32::from);
        let shown = if width == 0 { size } else { [width, height] };
        // From the anchor to the farther side.
        let sides = [row.place.right, row.place.down].map(|side| Vec3::from(side).length());
        let reach = |i: usize| {
            let anchor = row.anchor[i];
            sides[i] * shown[i] as f32 * anchor.abs().max((1.0 - anchor).abs())
        };
        Self {
            middle: Vec3::from(row.place.anchor),
            radius: reach(0) + reach(1),
            light: light_of(row),
        }
    }

    /// The ball around a block of rows, which all have a part of a picture. `None` without rows.
    pub fn around(rows: &[SpriteRow]) -> Option<Self> {
        let endless = |row: &SpriteRow| {
            if row.rect[2] == 0 {
                [u32::MAX; 2]
            } else {
                [0; 2]
            }
        };
        let mut balls = rows.iter().map(|row| Self::of(row, endless(row)));
        let first = balls.next()?;
        let ends = |ball: Self| {
            (
                ball.middle - ball.radius,
                ball.middle + ball.radius,
                ball.light,
            )
        };
        let (low, high, light) = balls.map(ends).fold(ends(first), |all, one| {
            (all.0.min(one.0), all.1.max(one.1), all.2.max(one.2))
        });
        Some(Self {
            middle: (low + high) * 0.5,
            radius: (high - low).length() * 0.5,
            light,
        })
    }
}

/// [`SpriteBall::light`] of a row.
fn light_of(row: &SpriteRow) -> f32 {
    let [red, green, blue, cover] = row.color;
    red.max(green).max(blue) * cover.min(1.0).ceil()
}

/// The balls of the runs of a frame, one for each sprite and one for each block, whose light
/// `is_bright`. `rows` are the bytes of its [`SpriteRow`]s.
pub(super) fn balls_of(
    runs: &[SpriteRun],
    rows: &[u8],
    is_bright: impl Fn(f32) -> bool,
) -> Vec<SpriteBall> {
    let (rows, _) = rows.as_chunks::<{ std::mem::size_of::<SpriteRow>() }>();
    let mut balls = Vec::new();
    for run in runs {
        let shift = Vec3::from(run.shift.now);
        let moved = |ball: SpriteBall| SpriteBall {
            middle: ball.middle + shift,
            ..ball
        };
        if let Some(block) = &run.block {
            balls.extend(is_bright(block.ball.light).then(|| moved(block.ball)));
            continue;
        }
        let rows = &rows[run.rows.start as usize..run.rows.end as usize];
        let size = |row: &SpriteRow| run.pictures.sizes[usize::from(row.picture)];
        let rows = rows
            .iter()
            .map(|row| bytemuck::pod_read_unaligned::<SpriteRow>(row));
        let bright = rows.filter(|row| is_bright(light_of(row)));
        balls.extend(bright.map(|row| moved(SpriteBall::of(&row, size(&row)))));
    }
    balls
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sprite::{PictureRect, Sprite};
    use glam::Mat4;

    fn row(sprite: &Sprite, place: Vec3) -> SpriteRow {
        SpriteRow::new(sprite, &Mat4::from_translation(place)).expect("a row")
    }

    // REQ-RND-111
    #[test]
    fn req_rnd_111_the_ball_of_a_sprite_holds_its_corners() {
        for (anchor, rect) in [
            ([0.5, 0.5], None),
            ([0.0, 1.0], Some([4, 0, 30, 10])),
            ([2.0, -1.0], None),
        ] {
            let sprite = Sprite {
                anchor,
                rect: rect.map(|[x, y, width, height]| PictureRect {
                    x,
                    y,
                    width,
                    height,
                }),
                pixels_per_unit: 10.0,
                color: [0.5, 3.0, 1.0, 0.2],
                ..Sprite::default()
            };
            let place = Vec3::new(5.0, -2.0, 1.0);
            let ball = SpriteBall::of(&row(&sprite, place), [40, 20]);
            let [width, height] = rect.map_or([4.0, 2.0], |[_, _, w, h]| {
                [w as f32 / 10.0, h as f32 / 10.0]
            });
            for (x, y) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
                let corner = Vec3::new((x - anchor[0]) * width, (anchor[1] - y) * height, 0.0);
                assert!((place + corner).distance(ball.middle) <= ball.radius + 1e-4);
            }
            assert_eq!(ball.light, 3.0);
        }
        let unseen = Sprite {
            color: [9.0, 9.0, 9.0, 0.0],
            ..Sprite::default()
        };
        assert_eq!(SpriteBall::of(&row(&unseen, Vec3::ZERO), [1, 1]).light, 0.0);
    }

    // REQ-RND-111
    #[test]
    fn req_rnd_111_the_ball_of_a_block_holds_those_of_its_rows() {
        let part = PictureRect {
            x: 0,
            y: 0,
            width: 8,
            height: 8,
        };
        let tile = |light: f32| Sprite {
            rect: Some(part),
            color: [light, 0.0, 0.0, 1.0],
            ..Sprite::default()
        };
        let rows = [
            row(&tile(1.0), Vec3::ZERO),
            row(&tile(7.0), Vec3::new(10.0, 0.0, 0.0)),
            row(&tile(2.0), Vec3::new(0.0, 6.0, 0.0)),
        ];
        let all = SpriteBall::around(&rows).expect("rows");
        for one in rows.iter().map(|row| SpriteBall::of(row, [0; 2])) {
            assert!(one.middle.distance(all.middle) + one.radius <= all.radius + 1e-3);
        }
        assert_eq!(all.light, 7.0);
        assert_eq!(SpriteBall::around(&[]), None);
    }
}
