use speex_resampler_rs::{Quality, Resampler};

mod common;

#[test]
fn roundtrip_441_48_441() {
    let _g = common::serial();
    let channels = 2u32;
    let input: Vec<i16> = (0..44100 * 2)
        .map(|i| {
            let t = (i / 2) as f64 / 44100.0;
            (16000.0 * (2.0 * std::f64::consts::PI * 1000.0 * t).sin()) as i16
        })
        .collect();

    let (up_samples, up_buf) = {
        let mut up = Resampler::new(channels, 44100, 48000, Quality::Desktop).unwrap();
        let mut buf = vec![0i16; up.output_buf_size(input.len())];
        let (in_used, produced) = up.process_interleaved(&input, &mut buf).unwrap();
        assert_eq!(in_used as usize, input.len() / channels as usize);
        (produced as usize * channels as usize, buf)
    };

    let mut down = Resampler::new(channels, 48000, 44100, Quality::Desktop).unwrap();
    let mut down_buf = vec![0i16; down.output_buf_size(up_samples)];
    let (_, produced) = down
        .process_interleaved(&up_buf[..up_samples], &mut down_buf)
        .unwrap();
    let out_samples = produced as usize * channels as usize;

    let skip = 512 * channels as usize;
    let len = input.len().min(out_samples).saturating_sub(skip);
    let mut err_sum: f64 = 0.0;
    for i in 0..len {
        let diff = input[skip + i] as f64 - down_buf[skip + i] as f64;
        err_sum += diff * diff;
    }
    let rms = (err_sum / len as f64).sqrt();
    assert!(rms < 100.0, "RMS error too high: {rms:.1}");
}
