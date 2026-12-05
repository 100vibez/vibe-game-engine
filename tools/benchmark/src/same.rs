//! Compares two folders of pictures, and fails when they are not the same (REQ-RND-031).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use image::RgbaImage;

/// How much two sets of pictures may differ.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Limit {
    /// Every byte is equal. For a change that touches no shader.
    Equal,
    /// No channel differs by more than 1 of 255, and the mean difference is at most 0.01%.
    /// For a change that makes a shader add the same numbers in another order.
    Shader,
}

/// Largest mean difference with [`Limit::Shader`], in percent.
const MEAN_LIMIT: f64 = 0.01;

/// How far two pictures of the same size are apart.
#[derive(Debug, PartialEq)]
struct Difference {
    /// Largest difference of one channel, of 255.
    largest: u8,
    /// Mean difference of all channels, in percent of the full range.
    mean: f64,
}

impl Difference {
    fn of(before: &RgbaImage, after: &RgbaImage) -> Self {
        let mut largest = 0;
        let mut sum = 0_u64;
        for (a, b) in before.as_raw().iter().zip(after.as_raw()) {
            let difference = a.abs_diff(*b);
            largest = largest.max(difference);
            sum += u64::from(difference);
        }
        let count = before.as_raw().len().max(1) as f64;
        Self {
            largest,
            mean: sum as f64 / count / 255.0 * 100.0,
        }
    }

    fn passes(&self, limit: Limit) -> bool {
        match limit {
            Limit::Equal => self.largest == 0,
            Limit::Shader => self.largest <= 1 && self.mean <= MEAN_LIMIT,
        }
    }
}

/// The difference of each channel, made forty times brighter so that it can be seen.
fn difference_picture(before: &RgbaImage, after: &RgbaImage) -> RgbaImage {
    let mut picture = before.clone();
    for (pixel, other) in picture.pixels_mut().zip(after.pixels()) {
        for channel in 0..3 {
            pixel[channel] = pixel[channel].abs_diff(other[channel]).saturating_mul(40);
        }
        pixel[3] = 255;
    }
    picture
}

fn names(folder: &Path) -> Result<BTreeSet<String>, String> {
    let entries =
        std::fs::read_dir(folder).map_err(|err| format!("{}: {err}", folder.display()))?;
    let mut names = BTreeSet::new();
    for entry in entries {
        let path = entry.map_err(|err| err.to_string())?.path();
        if path.extension().is_some_and(|ending| ending == "png") {
            if let Some(name) = path.file_stem().and_then(|name| name.to_str()) {
                names.insert(name.to_string());
            }
        }
    }
    Ok(names)
}

fn open(folder: &Path, name: &str) -> Result<RgbaImage, String> {
    let path = folder.join(format!("{name}.png"));
    let picture = image::open(&path).map_err(|err| format!("{}: {err}", path.display()))?;
    Ok(picture.to_rgba8())
}

/// Compares one picture, and returns what is wrong with it, if anything.
fn check(name: &str, before: &Path, after: &Path, limit: Limit) -> Result<Option<String>, String> {
    let (old, new) = (open(before, name)?, open(after, name)?);
    if old.dimensions() != new.dimensions() {
        return Ok(Some("another size".to_string()));
    }
    let difference = Difference::of(&old, &new);
    println!(
        "{name:<24} largest {:>3} of 255, mean {:.4}%",
        difference.largest, difference.mean
    );
    if difference.passes(limit) {
        return Ok(None);
    }
    let folder: PathBuf = after.join("difference");
    std::fs::create_dir_all(&folder).map_err(|err| format!("{}: {err}", folder.display()))?;
    let path = folder.join(format!("{name}.png"));
    difference_picture(&old, &new)
        .save(&path)
        .map_err(|err| format!("{}: {err}", path.display()))?;
    Ok(Some(format!("differs, see {}", path.display())))
}

/// Compares the pictures of two folders that [`crate::pictures::write`] filled.
pub fn compare(before: &str, after: &str, limit: Limit) -> Result<(), String> {
    let (before, after) = (Path::new(before), Path::new(after));
    let (old, new) = (names(before)?, names(after)?);
    if old.is_empty() {
        return Err(format!("no pictures in {}", before.display()));
    }
    let mut problems = Vec::new();
    for name in old.symmetric_difference(&new) {
        problems.push(format!("{name}: only in one of the two folders"));
    }
    for name in old.intersection(&new) {
        if let Some(problem) = check(name, before, after, limit)? {
            problems.push(format!("{name}: {problem}"));
        }
    }
    if problems.is_empty() {
        println!("{} pictures are the same.", old.len());
        return Ok(());
    }
    Err(format!(
        "{} of {} pictures are not the same:\n  {}",
        problems.len(),
        old.union(&new).count(),
        problems.join("\n  ")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn grey(tone: u8) -> RgbaImage {
        RgbaImage::from_pixel(4, 4, Rgba([tone, tone, tone, 255]))
    }

    // REQ-RND-031
    #[test]
    fn equal_pictures_pass_both_limits() {
        let difference = Difference::of(&grey(90), &grey(90));
        assert_eq!(difference.largest, 0);
        assert!(difference.passes(Limit::Equal));
        assert!(difference.passes(Limit::Shader));
    }

    // REQ-RND-031
    #[test]
    fn one_changed_byte_fails_the_limit_for_equal_pictures() {
        let mut changed = grey(90);
        changed.put_pixel(2, 1, Rgba([91, 90, 90, 255]));
        let difference = Difference::of(&grey(90), &changed);
        assert!(!difference.passes(Limit::Equal));
        assert_eq!(difference.largest, 1);
    }

    // REQ-RND-031
    #[test]
    fn a_step_of_one_in_few_pixels_passes_the_limit_for_shaders() {
        let size = 200;
        let before = RgbaImage::from_pixel(size, size, Rgba([90, 90, 90, 255]));
        let mut after = before.clone();
        after.put_pixel(7, 7, Rgba([91, 90, 89, 255]));
        assert!(Difference::of(&before, &after).passes(Limit::Shader));
    }

    // REQ-RND-031
    #[test]
    fn a_step_of_two_or_a_step_of_one_everywhere_fails_the_limit_for_shaders() {
        let mut two = grey(90);
        two.put_pixel(0, 0, Rgba([92, 90, 90, 255]));
        assert!(!Difference::of(&grey(90), &two).passes(Limit::Shader));
        assert!(!Difference::of(&grey(90), &grey(91)).passes(Limit::Shader));
    }

    // REQ-RND-031
    #[test]
    fn a_changed_picture_makes_the_comparison_fail_and_writes_the_difference() {
        let folder = std::env::temp_dir().join(format!("vibe-same-{}", std::process::id()));
        let (before, after) = (folder.join("before"), folder.join("after"));
        for (path, tone) in [(&before, 90), (&after, 120)] {
            std::fs::create_dir_all(path).expect("the folder can be made");
            grey(tone)
                .save(path.join("a.png"))
                .expect("the picture can be saved");
            grey(50)
                .save(path.join("b.png"))
                .expect("the picture can be saved");
        }
        let run = |limit| {
            compare(
                before.to_str().expect("the path is text"),
                after.to_str().expect("the path is text"),
                limit,
            )
        };
        let error = run(Limit::Equal).expect_err("a changed picture has to fail");
        assert!(error.contains("a: differs"), "{error}");
        assert!(!error.contains("b:"), "{error}");
        assert!(after.join("difference/a.png").exists());
        std::fs::remove_file(after.join("b.png")).expect("the picture can be removed");
        let error = run(Limit::Shader).expect_err("a missing picture has to fail");
        assert!(error.contains("b: only in one"), "{error}");
        std::fs::remove_dir_all(&folder).expect("the folder can be removed");
    }
}
