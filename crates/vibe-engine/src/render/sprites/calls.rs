//! The draw calls of the sprites: neighbours in the order that show no more than
//! [`PICTURES_PER_DRAW`] pictures together are one (ADR-0102).

use std::ops::Range;

use vibe_renderer::PICTURES_PER_DRAW;

/// A draw call: its pictures in the order in which they are bound, and its rows.
#[derive(Debug, PartialEq)]
pub(super) struct DrawCall<'a, T> {
    pub pictures: Vec<&'a T>,
    pub rows: Range<u32>,
}

/// Splits the rows of the sprites, in their order, into draw calls, and writes into each row
/// the place of its picture in its call. `picture_of` gives the picture of a row; a picture is
/// the same as another when it is the same object. `place` is where a row keeps the place.
///
/// The pictures of a call are sorted, so that the same pictures are bound in the same order
/// in every frame, whatever order the sprites have.
pub(super) fn draw_calls<'a, T: Ord, R>(
    rows: &mut [R],
    place: impl Fn(&mut R) -> &mut u16,
    picture_of: impl Fn(usize) -> &'a T,
) -> Vec<DrawCall<'a, T>> {
    let mut calls = Vec::new();
    let mut pictures: Vec<&T> = Vec::with_capacity(PICTURES_PER_DRAW);
    let mut start = 0;
    // Most sprites show the picture of the one before.
    let mut last = 0;
    for index in 0..rows.len() {
        let picture = picture_of(index);
        let is_last = pictures
            .get(last)
            .is_some_and(|known| std::ptr::eq(*known, picture));
        if !is_last {
            let found = pictures
                .iter()
                .position(|known| std::ptr::eq(*known, picture));
            last = found.unwrap_or(pictures.len());
        }
        if last == PICTURES_PER_DRAW {
            let call = close(&mut pictures, &mut rows[start..index], &place);
            calls.push(call.from(start));
            start = index;
            last = 0;
        }
        if last == pictures.len() {
            pictures.push(picture);
        }
        *place(&mut rows[index]) = last as u16;
    }
    if start < rows.len() {
        let call = close(&mut pictures, &mut rows[start..], &place);
        calls.push(call.from(start));
    }
    calls
}

/// The call of `rows`, whose pictures are `pictures` in the order in which they came. The
/// place of each row becomes that of its picture after the sorting.
fn close<'a, T: Ord, R>(
    pictures: &mut Vec<&'a T>,
    rows: &mut [R],
    place: impl Fn(&mut R) -> &mut u16,
) -> DrawCall<'a, T> {
    let mut sorted: Vec<usize> = (0..pictures.len()).collect();
    sorted.sort_by_key(|at| pictures[*at]);
    let mut after = [0u16; PICTURES_PER_DRAW];
    for (now, before) in sorted.iter().enumerate() {
        after[*before] = now as u16;
    }
    let is_moved = sorted
        .iter()
        .enumerate()
        .any(|(now, before)| now != *before);
    if is_moved {
        let to_after = |row: &mut R| *place(row) = after[*place(row) as usize];
        rows.iter_mut().for_each(to_after);
    }
    let call = DrawCall {
        pictures: sorted.iter().map(|at| pictures[*at]).collect(),
        rows: 0..rows.len() as u32,
    };
    pictures.clear();
    call
}

impl<T> DrawCall<'_, T> {
    /// The same call, for rows that begin at `start`.
    fn from(mut self, start: usize) -> Self {
        let start = start as u32;
        self.rows = self.rows.start + start..self.rows.end + start;
        self
    }
}
