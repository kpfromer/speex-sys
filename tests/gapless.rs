use speex_resampler_rs::{Quality, Resampler};

mod common;

/// Processing input in small blocks must be bit-identical to one big pass.
/// This is the critical streaming-continuity test — gapless playback relies
/// on internal filter state being preserved across calls.
#[test]
fn block_streaming_matches_single_pass() {
    let _g = common::serial();
    let channels = 2u32;
    let in_rate = 44100u32;
    let out_rate = 48000u32;
    let total_frames = 44100usize;
    let block_frames = 512usize;

    let input: Vec<i16> = (0..total_frames * channels as usize)
        .map(|i| {
            let frame = i / channels as usize;
            let t = frame as f64 / in_rate as f64;
            let freq = 200.0 + 15000.0 * t;
            (12000.0 * (2.0 * std::f64::consts::PI * freq * t).sin()) as i16
        })
        .collect();

    let (single_out, single_len) = {
        let mut single = Resampler::new(channels, in_rate, out_rate, Quality::Desktop).unwrap();
        let mut buf = vec![0i16; single.output_buf_size(input.len())];
        let (_, produced) = single.process_interleaved(&input, &mut buf).unwrap();
        (buf, produced as usize * channels as usize)
    };

    let mut block_r = Resampler::new(channels, in_rate, out_rate, Quality::Desktop).unwrap();
    let mut block_out: Vec<i16> = Vec::new();
    let block_samples = block_frames * channels as usize;
    for chunk in input.chunks(block_samples) {
        let mut tmp = vec![0i16; block_r.output_buf_size(chunk.len())];
        let (_, produced) = block_r.process_interleaved(chunk, &mut tmp).unwrap();
        block_out.extend_from_slice(&tmp[..produced as usize * channels as usize]);
    }

    let cmp_len = single_len.min(block_out.len());
    assert!(cmp_len > 0);
    for i in 0..cmp_len {
        assert_eq!(
            single_out[i], block_out[i],
            "block vs single mismatch at sample {i}"
        );
    }
}

#[test]
fn no_clicks_at_block_boundaries() {
    let _g = common::serial();
    let channels = 1u32;
    let in_rate = 44100u32;
    let out_rate = 48000u32;
    let block_frames = 256usize;
    let num_blocks = 100usize;

    let mut r = Resampler::new(channels, in_rate, out_rate, Quality::Desktop).unwrap();
    let mut all_output: Vec<i16> = Vec::new();

    for block_idx in 0..num_blocks {
        let input: Vec<i16> = (0..block_frames)
            .map(|i| {
                let frame = block_idx * block_frames + i;
                let t = frame as f64 / in_rate as f64;
                (14000.0 * (2.0 * std::f64::consts::PI * 440.0 * t).sin()) as i16
            })
            .collect();
        let mut tmp = vec![0i16; r.output_buf_size(input.len())];
        let (_, produced) = r.process_interleaved(&input, &mut tmp).unwrap();
        all_output.extend_from_slice(&tmp[..produced as usize]);
    }

    let max_allowed_delta: i32 = 3000;
    let skip = 512;
    let mut max_delta: i32 = 0;
    for i in (skip + 1)..all_output.len() {
        let delta = (all_output[i] as i32 - all_output[i - 1] as i32).abs();
        max_delta = max_delta.max(delta);
    }
    assert!(
        max_delta < max_allowed_delta,
        "possible click: max delta = {max_delta} (limit {max_allowed_delta})"
    );
}
