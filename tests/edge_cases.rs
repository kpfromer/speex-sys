use speex_resampler_rs::{Quality, Resampler};

mod common;

#[test]
fn empty_input_produces_no_output() {
    let _g = common::serial();
    let mut r = Resampler::new(2, 44100, 48000, Quality::Desktop).unwrap();
    let mut output = vec![0i16; 1024];
    let (consumed, produced) = r.process_interleaved(&[], &mut output).unwrap();
    assert_eq!(consumed, 0);
    assert_eq!(produced, 0);
}

#[test]
fn mono_works() {
    let _g = common::serial();
    let mut r = Resampler::new(1, 44100, 48000, Quality::Desktop).unwrap();
    let input: Vec<i16> = (0..4410).map(|i| (i * 7 % 32000) as i16).collect();
    let mut output = vec![0i16; r.output_buf_size(input.len())];
    let (consumed, produced) = r.process_interleaved(&input, &mut output).unwrap();
    assert_eq!(consumed as usize, 4410);
    // 4410 frames at 44100→48000 should produce roughly 4800 frames, give or
    // take filter latency. Loose bound covers both the first call (which eats
    // filter startup) and steady state.
    assert!(
        (produced as i32 - 4800).unsigned_abs() < 200,
        "unexpected produced frame count: {produced}"
    );
}

#[test]
fn output_buffer_too_small_still_works() {
    let _g = common::serial();
    let mut r = Resampler::new(2, 44100, 48000, Quality::Desktop).unwrap();
    let input: Vec<i16> = vec![0; 8820];
    let mut output = vec![0i16; 100];
    let (consumed, produced) = r.process_interleaved(&input, &mut output).unwrap();
    assert!(consumed < 4410);
    assert!(produced <= 50);
}

#[test]
fn set_rates_then_process() {
    let _g = common::serial();
    let mut r = Resampler::new(2, 44100, 48000, Quality::Desktop).unwrap();
    r.set_rates(48000, 48000).unwrap();
    let input: Vec<i16> = vec![42; 960];
    let mut output = vec![0i16; 1024];
    let (_, produced) = r.process_interleaved(&input, &mut output).unwrap();
    assert!(produced > 0);
}

#[test]
fn reset_clears_state() {
    let _g = common::serial();
    let mut r = Resampler::new(1, 44100, 48000, Quality::Desktop).unwrap();
    let input: Vec<i16> = vec![10000; 4410];
    let mut output = vec![0i16; 5000];
    r.process_interleaved(&input, &mut output).unwrap();

    r.reset();
    let silence = vec![0i16; 4410];
    let mut out2 = vec![0i16; 5000];
    let (_, produced) = r.process_interleaved(&silence, &mut out2).unwrap();

    let skip = r.output_latency() as usize + 10;
    for i in skip..produced as usize {
        assert!(
            out2[i].unsigned_abs() < 100,
            "sample {i} not near zero after reset: {}",
            out2[i]
        );
    }
}
