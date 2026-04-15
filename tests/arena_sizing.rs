//! Measures Speex arena usage at each (quality, channels) combination for
//! the 44.1 kHz ↔ 48 kHz conversion pair. Prints a table and asserts that
//! `ARENA_SIZE` covers the worst case with headroom.
//!
//! Run with `cargo test --test arena_sizing -- --nocapture` to see the table.

use speex_resampler_rs::{arena_capacity, arena_used_bytes, Quality, Resampler};

mod common;

const QUALITIES: &[(Quality, &str)] = &[
    (Quality::Fastest, "Fastest (Q0)"),
    (Quality::VoIP, "VoIP (Q3)"),
    (Quality::Desktop, "Desktop (Q5)"),
    (Quality::High, "High (Q7)"),
    (Quality::Best, "Best (Q10)"),
];

fn measure(quality: Quality, channels: u32, in_rate: u32, out_rate: u32) -> usize {
    let r = Resampler::new(channels, in_rate, out_rate, quality)
        .expect("resampler init failed — arena exhausted?");
    let used = arena_used_bytes();
    drop(r);
    used
}

#[test]
fn arena_covers_all_qualities_both_directions() {
    let _g = common::serial();
    let mut peak = 0usize;
    println!();
    println!(
        "{:<16}  {:>10}  {:>10}  {:>10}  {:>10}",
        "quality", "mono ↑", "mono ↓", "stereo ↑", "stereo ↓"
    );
    for (q, name) in QUALITIES {
        let mono_up = measure(*q, 1, 44100, 48000);
        let mono_dn = measure(*q, 1, 48000, 44100);
        let st_up = measure(*q, 2, 44100, 48000);
        let st_dn = measure(*q, 2, 48000, 44100);
        peak = peak.max(mono_up).max(mono_dn).max(st_up).max(st_dn);
        println!(
            "{:<16}  {:>10}  {:>10}  {:>10}  {:>10}",
            name, mono_up, mono_dn, st_up, st_dn
        );
    }
    let cap = arena_capacity();
    println!();
    println!("peak usage: {peak} bytes   arena capacity: {cap} bytes");
    println!(
        "headroom: {} bytes ({:.0}%)",
        cap - peak,
        100.0 * (cap - peak) as f64 / cap as f64
    );

    // Require at least 25% headroom so small filter-length changes upstream
    // don't silently push us over the cliff.
    let required = peak + peak / 4;
    assert!(
        cap >= required,
        "ARENA_SIZE ({cap}) insufficient — worst case is {peak}, need ≥ {required} for 25% headroom"
    );
}
