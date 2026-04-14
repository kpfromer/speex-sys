//! Host demo: decode an MP3, resample 44.1→48 kHz through the Speex wrapper,
//! play via rodio. Exercises the full block-streaming pipeline.
//!
//! Usage: cargo run --release --example play_resampled -- path/to/song.mp3

use std::env;
use std::fs::File;
use std::io::BufReader;
use std::time::Instant;

use minimp3::{Decoder as Mp3Decoder, Frame};
use rodio::buffer::SamplesBuffer;
use rodio::{OutputStream, Sink};
use speex_resampler_rs::{Quality, Resampler};

fn main() {
    let path = env::args().nth(1).expect("usage: play_resampled <file.mp3>");
    let file = File::open(&path).expect("failed to open file");

    let mut decoder = Mp3Decoder::new(BufReader::new(file));
    let mut pcm: Vec<i16> = Vec::new();
    let mut channels = 0u32;
    let mut source_rate = 0u32;

    while let Ok(Frame {
        data,
        sample_rate,
        channels: ch,
        ..
    }) = decoder.next_frame()
    {
        if pcm.is_empty() {
            source_rate = sample_rate as u32;
            channels = ch as u32;
            println!(
                "source: {source_rate} Hz, {channels} channel{}",
                if channels > 1 { "s" } else { "" }
            );
        }
        pcm.extend_from_slice(&data);
    }

    if pcm.is_empty() {
        eprintln!("no audio frames decoded");
        return;
    }

    let total_input_frames = pcm.len() / channels as usize;
    println!(
        "decoded {} frames ({:.1}s)",
        total_input_frames,
        total_input_frames as f64 / source_rate as f64
    );

    let output_rate = 48_000u32;

    let output_pcm = if source_rate == output_rate {
        println!("source already {output_rate} Hz — skipping resample");
        pcm
    } else {
        let mut resampler = Resampler::new(channels, source_rate, output_rate, Quality::Desktop)
            .expect("failed to create resampler");

        let block_frames = 512usize;
        let block_samples = block_frames * channels as usize;
        let mut resampled: Vec<i16> = Vec::with_capacity(pcm.len() * 11 / 10);

        let start = Instant::now();
        for chunk in pcm.chunks(block_samples) {
            let mut out_buf = vec![0i16; resampler.output_buf_size(chunk.len())];
            let (_, produced) = resampler
                .process_interleaved(chunk, &mut out_buf)
                .expect("resample failed");
            let produced_samples = produced as usize * channels as usize;
            resampled.extend_from_slice(&out_buf[..produced_samples]);
        }
        let elapsed = start.elapsed();

        let audio_ms = (total_input_frames as f64 / source_rate as f64) * 1000.0;
        let proc_ms = elapsed.as_secs_f64() * 1000.0;
        println!(
            "resampled {} → {} Hz: {} → {} frames in {:.1} ms ({:.0}× realtime)",
            source_rate,
            output_rate,
            total_input_frames,
            resampled.len() / channels as usize,
            proc_ms,
            audio_ms / proc_ms,
        );
        resampled
    };

    let (_stream, handle) = OutputStream::try_default().expect("no audio output");
    let sink = Sink::try_new(&handle).expect("sink");
    sink.append(SamplesBuffer::new(channels as u16, output_rate, output_pcm));
    println!("playing… ctrl-C to stop");
    sink.sleep_until_end();
}
