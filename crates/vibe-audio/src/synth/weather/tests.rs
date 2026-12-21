//! Measurements shared by the weather models.
use super::{Glide, Rain, Wind};

pub(super) const RATE: u32 = 48_000;
pub(super) const SECOND: usize = RATE as usize;

pub(super) fn correlation(a: &[f32], b: &[f32]) -> f64 {
    assert_eq!(a.len(), b.len());
    let mean = |s: &[f32]| s.iter().map(|&x| f64::from(x)).sum::<f64>() / s.len() as f64;
    let (ma, mb) = (mean(a), mean(b));
    let (mut aa, mut ab, mut bb) = (0., 0., 0.);
    for (&x, &y) in a.iter().zip(b) {
        let (x, y) = (f64::from(x) - ma, f64::from(y) - mb);
        aa += x * x;
        ab += x * y;
        bb += y * y;
    }
    ab / (aa * bb).sqrt()
}

pub(super) fn measure(mut next: impl FnMut() -> [f32; 2]) -> (f64, f32) {
    let (mut sum, mut peak) = (0., 0.0_f32);
    for _ in 0..10 * SECOND {
        for x in next() {
            assert!(x.is_finite());
            peak = peak.max(x.abs());
            sum += f64::from(x).powi(2);
        }
    }
    ((sum / (20 * SECOND) as f64).sqrt(), peak)
}

pub(super) fn stereo(mut next: impl FnMut() -> [f32; 2]) -> f64 {
    let (l, r): (Vec<_>, Vec<_>) = (0..2 * SECOND)
        .map(|_| Into::<(f32, f32)>::into(next()))
        .unzip();
    correlation(&l, &r)
}

pub(super) use super::spectrum::welch;

pub(super) fn band(samples: &[f32], low: f64, high: f64) -> f64 {
    let bins = welch(samples, RATE, 8192);
    let sum = |a: f64, b: f64| {
        bins.iter()
            .filter(|(f, _)| *f >= a && *f <= b)
            .map(|(_, p)| p)
            .sum::<f64>()
    };
    sum(low, high) / sum(20., 20000.)
}

#[test]
fn req_audio_023_a_jump_of_a_value_glides_no_faster_than_the_gains() {
    for top in [10000., 20., 1.] {
        let mut glide = Glide::new(RATE);
        for target in [top, 0.] {
            glide.set(target, top);
            for _ in 0..SECOND / 20 {
                let old = glide.current();
                assert!((glide.advance() - old).abs() <= top / 240.);
            }
            assert_eq!(glide.current(), target);
        }
    }
}

#[test]
fn req_audio_023_a_glide_arrives_and_starts_again_from_where_it_is() {
    let mut glide = Glide::new(RATE);
    glide.set(20., 20.);
    for _ in 0..96 {
        glide.advance();
    }
    let start = glide.current();
    assert!(start > 0. && start < 20.);
    glide.set(0., 20.);
    assert_eq!(glide.current(), start);
    for _ in 0..SECOND / 20 {
        let old = glide.current();
        assert!((0.0..=start / 240.).contains(&(old - glide.advance())));
    }
    assert_eq!(glide.current(), 0.);
}

#[test]
fn req_audio_021_values_out_of_range_are_kept_in_range() {
    let mut rain = Rain::new(1, RATE);
    check_values(10000., |v| rain.frame(v));
}

#[test]
fn req_audio_022_values_out_of_range_are_kept_in_range() {
    let mut wind = Wind::new(1, RATE);
    check_values(20., |v| wind.frame(v, 0.5));
    check_values(1., |v| wind.frame(10., v));
}

fn check_values(top: f32, mut next: impl FnMut(f32) -> [f32; 2]) {
    let mut glide = Glide::new(RATE);
    for (value, expected) in [
        (f32::NAN, 0.),
        (top * 2., top),
        (f32::INFINITY, top),
        (-1., 0.),
        (f32::NEG_INFINITY, 0.),
    ] {
        glide.set(value, top);
        for _ in 0..SECOND / 20 {
            assert!(next(glide.advance()).into_iter().all(f32::is_finite));
        }
        assert_eq!(glide.current(), expected);
    }
}
