//! The pieces of a wall made one: a pack gives its walls, rocks and rails in pieces, and
//! each begins a few centimetres inside the one before it.
//!
//! A piece is closed, so the face at its beginning stands across the way of a car that
//! slides along the wall, a hair under the surface. A car that is held into the wall sinks
//! in by about that, and was stopped by that face as by a post. In one piece there is no
//! such face.

use vibe_engine::prelude::*;

use crate::collision::Range;

/// A piece is a row of rings of so many corners, a ring at each place along the road.
const RING: usize = 4;
/// Two pieces follow each other when each corner of the end of the one is no farther than
/// this from the same corner of the beginning of the other, in metres. The pieces of Fern
/// Weir are up to 0.11 m apart there, and their rings a metre.
const APART: f32 = 0.2;

/// The ring in which a corner is.
fn ring(corner: u32) -> usize {
    corner as usize / RING
}

/// Whether a range is a row of rings, each joined to the next, that is closed at both ends.
fn is_a_row(range: &Range) -> bool {
    let (rings, rest) = (range.positions.len() / RING, range.positions.len() % RING);
    if range.is_convex || rest != 0 || rings < 2 {
        return false;
    }
    let mut closed = [0, 0];
    for triangle in &range.triangles {
        let at = triangle.map(ring);
        let (first, last) = (at[0].min(at[1]).min(at[2]), at[0].max(at[1]).max(at[2]));
        if first == last {
            // A face across the row: only its two ends have one.
            match first {
                0 => closed[0] += 1,
                _ if first == rings - 1 => closed[1] += 1,
                _ => return false,
            }
        } else if last - first != 1 {
            return false;
        }
    }
    closed == [RING - 2, RING - 2]
}

/// Whether a range goes on where another ends, and is of the same stuff.
fn follows(one: &Range, next: &Range) -> bool {
    let end = &one.positions[one.positions.len() - RING..];
    let near = |(a, b): (&Vec3, &Vec3)| a.distance(*b) < APART;
    one.kind == next.kind
        && one.surface == next.surface
        && end.iter().zip(&next.positions).all(near)
}

/// Puts a range to the end of another: without the two faces between them, and without the
/// first ring of the second, whose place the last ring of the first takes.
fn join(one: &mut Range, next: &Range) {
    let last = (one.positions.len() - RING) as u32;
    let first = RING as u32;
    one.triangles
        .retain(|corners| corners.iter().any(|corner| *corner < last));
    let rest = next.triangles.iter();
    let rest = rest.filter(|corners| corners.iter().any(|corner| *corner >= first));
    one.triangles
        .extend(rest.map(|corners| corners.map(|corner| corner + last)));
    one.positions.extend_from_slice(&next.positions[RING..]);
}

/// The ranges with every row that goes on in another made one with it. The others stay as
/// they are, and all keep their order.
#[must_use]
pub fn joined(ranges: &[Range]) -> Vec<Range> {
    let rows: Vec<bool> = ranges.iter().map(is_a_row).collect();
    let next_of = |at: usize| {
        let is_next =
            |next: &usize| *next != at && rows[*next] && follows(&ranges[at], &ranges[*next]);
        rows[at].then(|| (0..ranges.len()).find(is_next)).flatten()
    };
    let next: Vec<Option<usize>> = (0..ranges.len()).map(next_of).collect();
    let mut is_taken = vec![false; ranges.len()];
    let mut whole = Vec::new();
    // First from each beginning, then what is left: a row that ends where it began.
    let begins = (0..ranges.len()).filter(|at| !next.contains(&Some(*at)));
    for at in begins.chain(0..ranges.len()) {
        if std::mem::replace(&mut is_taken[at], true) {
            continue;
        }
        let mut one = ranges[at].clone();
        let mut last = at;
        while let Some(following) = next[last].filter(|following| !is_taken[*following]) {
            is_taken[following] = true;
            join(&mut one, &ranges[following]);
            last = following;
        }
        whole.push((at, one));
    }
    whole.sort_by_key(|(at, _)| *at);
    whole.into_iter().map(|(_, range)| range).collect()
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    /// A row along x from a place to another, a ring each metre.
    fn row(id: &str, from: f32, to: f32) -> Range {
        let last = (to - from).round() as u32;
        let at = |n: u32| from + (to - from) * n as f32 / last as f32;
        let ring =
            |x: f32| [(0., 0.), (0., 1.), (1., 1.), (1., 0.)].map(|(y, z)| Vec3::new(x, y, z));
        let mut triangles = vec![[0, 2, 1], [0, 3, 2]];
        for a in 0..last * 4 {
            let b = a / 4 * 4 + (a + 1) % 4;
            triangles.extend([[a, b, a + 4], [b, b + 4, a + 4]]);
        }
        let end = last * 4;
        triangles.extend([[end, end + 1, end + 2], [end, end + 2, end + 3]]);
        Range {
            id: id.to_owned(),
            kind: "wall".to_owned(),
            surface: 1,
            is_convex: false,
            positions: (0..=last).flat_map(|n| ring(at(n))).collect(),
            triangles,
        }
    }

    /// Whether each edge of a range has a triangle on both sides, wound against each other.
    fn is_closed(range: &Range) -> bool {
        let mut edges: HashMap<(u32, u32), i32> = HashMap::new();
        for corners in &range.triangles {
            for side in 0..3 {
                *edges
                    .entry((corners[side], corners[(side + 1) % 3]))
                    .or_default() += 1;
            }
        }
        let is_met = |(edge, count): (&(u32, u32), &i32)| {
            *count == 1 && edges.get(&(edge.1, edge.0)) == Some(&1)
        };
        edges.iter().all(is_met)
    }

    #[test]
    fn three_pieces_in_any_order_are_one_closed_wall() {
        let pieces = [
            row("third", 7.95, 12.0),
            row("first", 0.0, 4.0),
            row("second", 3.95, 8.0),
        ];
        assert!(pieces.iter().all(is_closed));
        let whole = joined(&pieces);
        assert_eq!(whole.len(), 1, "{whole:?}");
        assert_eq!(whole[0].id, "first");
        assert!(is_closed(&whole[0]));
        // 13 rings of four corners, eight triangles between two of them, two at each end.
        assert_eq!(whole[0].positions.len(), 13 * 4);
        assert_eq!(whole[0].triangles.len(), 12 * 8 + 4);
    }

    #[test]
    fn what_does_not_go_on_stays_as_it_is() {
        let far = row("far", 5.0, 9.0);
        let mut other = row("other", 4.0, 8.0);
        other.kind = "rail".to_owned();
        let mut hull = row("hull", 4.0, 8.0);
        hull.is_convex = true;
        let mut open = row("open", 4.0, 8.0);
        open.triangles.truncate(open.triangles.len() - 2);
        let ranges = vec![row("wall", 0.0, 4.0), far, other, hull, open];
        assert_eq!(joined(&ranges), ranges);
    }

    #[test]
    fn a_row_that_ends_where_it_began_is_kept_whole() {
        let mut back = row("back", 0.0, 4.0);
        // The beginning of each is the end of the other.
        back.positions.reverse();
        for ring in back.positions.chunks_mut(RING) {
            ring.reverse();
        }
        let whole = joined(&[row("there", 0.0, 4.0), back]);
        assert_eq!(whole.len(), 1);
        assert_eq!(whole[0].id, "there");
    }
}
