//! Inspect controls directly on the source whose samples also go through the mixer.
use super::*;
use crate::weather::pack;

fn voice(kind: Kind) -> Samples {
    Samples::new(
        kind,
        SampleRate::new(48000).expect("a rate"),
        1,
        Arc::new(AtomicU64::default()),
        &Weather::default(),
    )
}

fn publish(s: &Samples, values: [f32; 2]) {
    s.target.store(pack(values), Ordering::Relaxed);
}

fn next_buffer(s: &Samples) {
    s.buffer.fetch_add(1, Ordering::Relaxed);
}

#[test]
fn req_audio_023_even_silent_values_arrive_whole_and_only_between_buffers() {
    let mut s = voice(Kind::Wind);
    publish(&s, [0., 1.]);
    assert_eq!(s.frame(), Some([0.; 2]));
    assert!(s.applied[1] > 0.);
    publish(&s, [5., 0.9]);
    for _ in 1..512 {
        assert_eq!(s.frame(), Some([0.; 2]));
        assert_eq!(s.applied[0], 0.);
    }
    publish(&s, [10., 0.8]);
    publish(&s, [15., 0.]);
    next_buffer(&s);
    let old = s.applied[1];
    s.frame().expect("next buffer");
    assert!(s.applied[0] > 0. && s.applied[1] < old);
    for _ in 1..2400 {
        s.frame().expect("wind");
    }
    assert_eq!(&s.applied[..2], &[15., 0.]);
}

#[test]
fn req_audio_023_gain_starts_at_zero_and_falls_in_five_ms() {
    let mut s = voice(Kind::Rain);
    publish(&s, [2200., 0.]);
    let mut old = 0.;
    for i in 0..5120 {
        s.frame().expect("rain");
        let gain = s.applied[2];
        if i == 0 {
            assert_eq!(gain, 0.);
        }
        assert!((0.0..=1. / 240.).contains(&(gain - old)));
        old = gain;
    }
    assert!(old > 0.99);
    publish(&s, [f32::NAN, 0.]);
    next_buffer(&s);
    for _ in 0..239 {
        s.frame().expect("tail");
        let gain = s.applied[2];
        assert!((0.0..=0.02).contains(&(old - gain)));
        old = gain;
    }
    assert!(old < 0.02 && s.frame().is_none());
}

#[test]
fn req_audio_023_interrupt_each_buffer_for_ten_seconds() {
    let mut s = voice(Kind::Wind);
    for i in 0..938 {
        let v = if i % 2 == 0 { 1. } else { 0. };
        publish(&s, [20. * v, v]);
        next_buffer(&s);
        let bound = (v - s.applied[1]).abs() / 240.;
        for _ in 0..512 {
            let old = s.applied;
            s.frame().expect("wind");
            assert!((s.applied[1] - old[1]).abs() <= bound + 1e-6);
            assert!((s.applied[0] - old[0]).abs() <= 20. * bound + 1e-5);
        }
    }
}

#[test]
fn req_audio_021_the_rumble_stays_smooth_across_500() {
    let mut s = voice(Kind::Rain);
    let mut old = 0.;
    for rate in [400., 600., 400.] {
        publish(&s, [rate, 0.]);
        next_buffer(&s);
        for _ in 0..48000 {
            s.frame().expect("rain");
            let Model::Rain(rain) = &s.model else {
                unreachable!()
            };
            let (bed, rumble) = rain.layers();
            assert!((rumble - old).abs() <= 0.8 * bed / 240. + 1e-8);
            old = rumble;
        }
        assert_eq!(old > 0., rate > 500.);
    }
}

#[test]
fn req_audio_022_the_leaves_stay_smooth_across_nine_metres_per_second() {
    let mut s = voice(Kind::Wind);
    let mut old = [0.; 2];
    for speed in [8., 10., 8.] {
        publish(&s, [speed, 0.]);
        next_buffer(&s);
        for _ in 0..48000 {
            s.frame().expect("wind");
            let Model::Wind(wind) = &s.model else {
                unreachable!()
            };
            let gains = wind.leaf_gains();
            for i in 0..2 {
                assert!((old[i] - gains[i]).abs() <= 0.0001);
            }
            old = gains;
        }
        assert_eq!(old[0] > 0., speed > 9.);
    }
}

#[test]
fn req_audio_028_and_029_controls_share_buffer_and_glide_rules() {
    for kind in [Kind::Drip, Kind::Stream, Kind::Pour, Kind::Fire] {
        let mut a = voice(kind);
        let mut b = voice(kind);
        let bound = kind.maximum() / 240.0;
        for target in [
            [kind.maximum(), 1.0],
            [0.0, 0.0],
            [0.5 * kind.maximum(), 0.5],
        ] {
            publish(&a, [0.0, 0.0]);
            publish(&a, target);
            publish(&b, target);
            next_buffer(&a);
            next_buffer(&b);
            for _ in 0..512 {
                let old = a.applied;
                assert_eq!(a.frame(), b.frame());
                assert!((a.applied[0] - old[0]).abs() <= bound + 1e-5);
                assert!((a.applied[1] - old[1]).abs() <= 1.0 / 240.0 + 1e-6);
                publish(&a, target);
            }
        }
        publish(&a, [0.0, 1.0]);
        next_buffer(&a);
        for _ in 0..24000 {
            a.frame().expect("voice stays");
        }
        for _ in 0..48000 {
            assert_eq!(a.frame(), Some([0.0; 2]), "{kind:?}");
        }
    }
}
