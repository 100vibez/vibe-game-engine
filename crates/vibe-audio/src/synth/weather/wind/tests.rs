use super::super::tests::*;
use super::*;

fn strengths(k: f32) -> Vec<f32> {
    let mut gusts = Wind::new(1, RATE).gusts;
    (0..120 * SECOND).map(|_| gusts.next(5., k)[0]).collect()
}

fn deviation(series: &[f32]) -> f64 {
    let n = series.len() as f64;
    let mean = series.iter().map(|&x| f64::from(x)).sum::<f64>() / n;
    (series
        .iter()
        .map(|&x| (f64::from(x) - mean).powi(2))
        .sum::<f64>()
        / n)
        .sqrt()
}

#[test]
fn req_audio_022_the_gusts_swing_the_strength_with_the_speed_and_the_gustiness() {
    let ratio = deviation(&strengths(0.25)) / deviation(&strengths(0.5));
    assert!((ratio - 0.5).abs() <= 0.025);
    let mut gusts = Wind::new(1, RATE).gusts;
    let mut slow = Vec::new();
    let mut previous = gusts.next(10., 1.)[0];
    for i in 0..600 * SECOND {
        let s = gusts.next(10., 1.)[0];
        assert!((s - previous).abs() <= 0.0001);
        previous = s;
        if i % 480 == 0 {
            slow.push(s);
        }
    }
    let mean = slow.iter().sum::<f32>() / slow.len() as f32;
    for x in &mut slow {
        *x -= mean;
    }
    let bins = welch(&slow, 100, 4096);
    let power = |hz: f64| {
        bins.iter()
            .skip(1)
            .filter(|(f, _)| *f < hz)
            .map(|(_, p)| p)
            .sum::<f64>()
    };
    assert!(power(1.) / power(51.) >= 0.9);
    for _ in 0..10 * SECOND {
        assert!(gusts.next(20., 1.).into_iter().all(|v| v <= 1.));
        assert_eq!(gusts.next(5., 0.), [0.25; 2]);
    }
}

fn peak(samples: &[[f32; 2]], pink: bool) -> f64 {
    // Pool the powers of the two independent channels before finding the peak.
    let channel = |i: usize| {
        welch(
            &samples.iter().map(|x| x[i]).collect::<Vec<_>>(),
            RATE,
            8192,
        )
    };
    let mut bins = channel(0);
    for ((_, p), (_, right)) in bins.iter_mut().zip(channel(1)) {
        *p += right;
    }
    let power = |(hz, p): &(f64, f64)| if pink { hz * p } else { *p };
    bins.into_iter()
        .max_by(|a, b| power(a).total_cmp(&power(b)))
        .expect("spectrum")
        .0
}

#[test]
fn req_audio_022_the_whistle_and_the_body_rise_with_the_strength() {
    for s in [0.25, 0.5, 1.] {
        let mut wind = Wind::new(1, RATE);
        let (body, whistle): (Vec<_>, Vec<_>) = (0..10 * SECOND)
            .map(|_| {
                let [b, w] = wind.sides[0].bands(s);
                let [r, t] = wind.sides[1].bands(s);
                ([b, r], [w, t])
            })
            .unzip();
        let body = peak(&body, true);
        let whistle = peak(&whistle, false);
        assert!(
            (body / (180. + 900. * f64::from(s)) - 1.).abs() <= 0.1,
            "{s} {body}"
        );
        assert!(
            (whistle / (420. + 950. * f64::from(s)) - 1.).abs() <= 0.03,
            "{s} {whistle}"
        );
    }
}

seed_pairs!(req_audio_022_more_speed_is_louder_and_none_is_silence);
fn req_audio_022_more_speed_is_louder_and_none_is_silence(seed: u64) {
    let mut previous = 0.;
    for speed in [2.5, 5., 10., 20.] {
        let mut wind = Wind::new(seed, RATE);
        let (rms, _) = measure(|| wind.frame(speed, 0.));
        assert!(rms > previous);
        previous = rms;
    }
}

#[test]
fn req_audio_022_no_wind_is_silent_at_every_gustiness() {
    for k in [0., 0.5, 1.] {
        let mut wind = Wind::new(1, RATE);
        assert_eq!(measure(|| wind.frame(0., k)), (0., 0.));
    }
}

seed_pairs!(req_audio_022_wind_stays_below_full_scale);
fn req_audio_022_wind_stays_below_full_scale(seed: u64) {
    let mut wind = Wind::new(seed, RATE);
    let (_, max) = measure(|| wind.frame(20., 1.));
    assert!(max <= 10_f32.powf(-0.05), "{seed} {max}");
}

#[test]
fn req_audio_022_leaves_rustle_only_in_strong_gusts_and_the_buffet_is_low() {
    let mut wind = Wind::new(1, RATE);
    let side = &mut wind.sides[0];
    let mut old = 0.;
    for i in 0..10 * SECOND {
        let s = wind.gusts.next(15., 1.)[0];
        let gain = side.rustle(s);
        if s <= 0.45 {
            assert_eq!(gain, 0.);
        }
        assert!(i == 0 || (gain - old).abs() <= 0.0001);
        old = gain;
    }
    assert_eq!(side.rustle(0.45), 0.);
    let leaves: Vec<_> = (0..10 * SECOND)
        .map(|_| side.rustling_leaves(0.9))
        .collect();
    let buffet: Vec<_> = (0..10 * SECOND).map(|_| side.low_buffet()).collect();
    assert!(band(&leaves, 2200., 7000.) >= 0.8);
    assert!(band(&buffet, 20., 110.) >= 0.8);
}

#[test]
fn req_audio_022_the_right_side_hears_each_gust_later() {
    let mut wind = Wind::new(1, RATE);
    assert!(stereo(|| wind.frame(10., 0.)).abs() <= 0.1);
    let mut wind = Wind::new(1, RATE);
    let (left, right): (Vec<_>, Vec<_>) = (0..1200)
        .map(|_| {
            let mut sum = [0.; 2];
            for _ in 0..2400 {
                let frame = wind.frame(10., 1.);
                for i in 0..2 {
                    sum[i] += frame[i] * frame[i];
                }
            }
            ((sum[0] / 2400.).sqrt(), (sum[1] / 2400.).sqrt())
        })
        .unzip();
    let similarity = |lag: usize| correlation(&left[..1180], &right[lag..lag + 1180]);
    let best = (0..=20)
        .max_by(|&a, &b| similarity(a).total_cmp(&similarity(b)))
        .expect("lags");
    assert!((6..=8).contains(&best), "{best}");
}

#[test]
fn req_audio_022_the_same_seed_and_values_give_the_same_samples() {
    let stream = |seed| {
        let mut wind = Wind::new(seed, RATE);
        (0..4096)
            .map(|_| wind.frame(10., 1.).map(f32::to_bits))
            .collect::<Vec<_>>()
    };
    assert_eq!(stream(1), stream(1));
    assert_ne!(stream(1), stream(2));
}
