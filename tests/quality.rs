use speex_resampler_rs::{Quality, Resampler};

mod common;

fn measure_snr(quality: Quality, freq_hz: f64) -> f64 {
    let in_rate = 44100u32;
    let out_rate = 48000u32;
    let channels = 1u32;
    let duration_secs = 2.0;
    let num_samples = (in_rate as f64 * duration_secs) as usize;

    let input: Vec<i16> = (0..num_samples)
        .map(|i| {
            let t = i as f64 / in_rate as f64;
            (16000.0 * (2.0 * std::f64::consts::PI * freq_hz * t).sin()) as i16
        })
        .collect();

    let mut r = Resampler::new(channels, in_rate, out_rate, quality).unwrap();
    let mut output = vec![0i16; r.output_buf_size(input.len())];
    let (_, produced) = r.process_interleaved(&input, &mut output).unwrap();
    let out_len = produced as usize;

    let reference: Vec<f64> = (0..out_len)
        .map(|i| {
            let t = i as f64 / out_rate as f64;
            16000.0 * (2.0 * std::f64::consts::PI * freq_hz * t).sin()
        })
        .collect();

    let skip = 512;
    let len = (out_len - skip).min(reference.len() - skip);
    let mut signal_power: f64 = 0.0;
    let mut noise_power: f64 = 0.0;
    for i in 0..len {
        let s = reference[skip + i];
        let n = output[skip + i] as f64 - s;
        signal_power += s * s;
        noise_power += n * n;
    }
    10.0 * (signal_power / noise_power).log10()
}

#[test]
fn snr_desktop_1khz() {
    let _g = common::serial();
    let snr = measure_snr(Quality::Desktop, 1000.0);
    assert!(snr > 70.0, "SNR too low at Q5/1kHz: {snr:.1} dB");
}

#[test]
fn snr_high_1khz() {
    let _g = common::serial();
    let snr = measure_snr(Quality::High, 1000.0);
    assert!(snr > 75.0, "SNR too low at Q7/1kHz: {snr:.1} dB");
}

#[test]
fn quality_monotonic() {
    let _g = common::serial();
    let snr_fast = measure_snr(Quality::Fastest, 1000.0);
    let snr_desktop = measure_snr(Quality::Desktop, 1000.0);
    assert!(
        snr_desktop > snr_fast,
        "Q5 ({snr_desktop:.1} dB) should beat Q0 ({snr_fast:.1} dB)"
    );
}
