//! How a name too long for its tile is shown: on two lines, keeping its start and its end.
//!
//! Names of assets often differ only at their end (`wall_diff_1k`, `wall_nor_gl_1k`), so an
//! ellipsis at the end would show them alike. The first line takes as much of the name as
//! fits, broken after a separator when one is near; the second line takes the rest, and when
//! the rest is too long, an ellipsis and as much of the end as fits.

/// The ellipsis that stands for the part of a name left out.
pub(super) const ELLIPSIS: char = '…';

/// How far back from the end of a full first line a break after a separator is taken, as a
/// share of the line: a break further back would leave too much of the line empty.
const BREAK_LOOKBACK: f32 = 0.35;

/// The lines of `name` within `width`, measuring each character with `char_width`: one line
/// when it fits, two otherwise.
pub(super) fn fit_two_lines(
    name: &str,
    width: f32,
    mut char_width: impl FnMut(char) -> f32,
) -> Vec<String> {
    let chars: Vec<char> = name.chars().collect();
    let widths: Vec<f32> = chars.iter().map(|c| char_width(*c)).collect();
    if widths.iter().sum::<f32>() <= width {
        return vec![name.to_string()];
    }
    let split = first_line_end(&chars, &widths, width);
    let first: String = chars[..split].iter().collect();
    let rest_width: f32 = widths[split..].iter().sum();
    let second = if rest_width <= width {
        chars[split..].iter().collect()
    } else {
        let ellipsis = char_width(ELLIPSIS);
        let start = suffix_start(&widths[split..], width - ellipsis) + split;
        std::iter::once(ELLIPSIS)
            .chain(chars[start..].iter().copied())
            .collect()
    };
    vec![first, second]
}

/// Where the first line ends: after the last character that fits, or after a separator not
/// far before it. At least one character.
fn first_line_end(chars: &[char], widths: &[f32], width: f32) -> usize {
    let mut used = 0.0;
    let mut end: usize = 0;
    for w in widths {
        if used + w > width {
            break;
        }
        used += w;
        end += 1;
    }
    let end = end.max(1);
    let lookback = (end as f32 * BREAK_LOOKBACK).floor() as usize;
    (end.saturating_sub(lookback).max(1)..end)
        .rev()
        .find(|&i| is_separator(chars[i - 1]))
        .unwrap_or(end)
}

/// The first index of the longest end of `widths` whose sum fits in `width`.
fn suffix_start(widths: &[f32], width: f32) -> usize {
    let mut used = 0.0;
    let mut start = widths.len();
    while start > 0 && used + widths[start - 1] <= width {
        used += widths[start - 1];
        start -= 1;
    }
    start
}

/// Whether a line may break after `c`.
fn is_separator(c: char) -> bool {
    matches!(c, '_' | '-' | ' ' | '.')
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every character one unit wide.
    fn fit(name: &str, width: f32) -> Vec<String> {
        fit_two_lines(name, width, |_| 1.0)
    }

    #[test]
    fn req_editor_131_a_name_that_fits_is_one_line() {
        assert_eq!(fit("crate", 10.0), ["crate"]);
        assert_eq!(fit("0123456789", 10.0), ["0123456789"]);
    }

    #[test]
    fn req_editor_131_a_longer_name_breaks_after_a_separator() {
        assert_eq!(fit("wooden_crate_01", 10.0), ["wooden_", "crate_01"]);
        // No separator near the end of the line: the line is filled.
        assert_eq!(fit("abcdefghijklmn", 10.0), ["abcdefghij", "klmn"]);
    }

    #[test]
    fn req_editor_131_a_name_too_long_for_two_lines_keeps_its_end() {
        let lines = fit("concrete_floor_worn_001_diff_1k", 12.0);
        assert_eq!(lines, ["concrete_", "…001_diff_1k"]);
        let lines = fit("concrete_floor_worn_001_nor_gl_1k", 12.0);
        assert_eq!(lines, ["concrete_", "…1_nor_gl_1k"]);
    }

    #[test]
    fn req_editor_131_a_tile_narrower_than_a_character_still_shows_one() {
        let lines = fit("abc", 0.5);
        assert_eq!(lines[0], "a");
    }
}
