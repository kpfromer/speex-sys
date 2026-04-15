# speex-resampler-rs

A `no_std` Rust wrapper around the Speex fixed-point audio resampler, built
for real-time sample-rate conversion on embedded targets like the ESP32-S3.
Primary target use case: streaming 44.1 kHz ↔ 48 kHz stereo `i16` PCM for an
audio playback pipeline.

- Fixed-point only (`FIXED_POINT` define — no FPU required, no floats on the hot path).
- `no_std`, no `alloc` crate, no global allocator. Speex's init-time
  `calloc`/`free` calls are redirected into a fixed static bump arena.
- Single FFI surface, hand-written — no `bindgen` build dependency.
- C source vendored from `xiph/speexdsp` tag `SpeexDSP-1.2.1`.

## Quick use

```rust
use speex_resampler_rs::{Quality, Resampler};

let mut r = Resampler::new(2, 44_100, 48_000, Quality::Desktop)?;
let mut out = vec![0i16; r.output_buf_size(input.len())];
let (frames_in, frames_out) = r.process_interleaved(&input, &mut out)?;
```

## Running the host example

```
cargo run --release --example play_resampled -- path/to/track.mp3
```

Decodes the MP3 with `minimp3`, resamples 44.1 → 48 kHz through Speex in 512-frame
blocks, then plays through the default output via `rodio`. Prints a real-time
multiplier you can use as a rough performance baseline.

## Tests

```
cargo test
```

Covers roundtrip error, SNR at multiple quality presets, edge cases
(empty/undersized buffers, rate changes, reset, mono vs stereo), and
gapless streaming continuity across block boundaries.

## Layout

```
build.rs             # cc-based C compilation
speex/               # Vendored Speex sources (see speex/VERSION)
src/
  lib.rs             # no_std entrypoint
  ffi.rs             # Raw extern "C" bindings
  resampler.rs       # Safe Rust wrapper
  error.rs           # Error enum
  arena.rs           # Static bump arena + C ABI calloc/free shims
tests/               # Integration tests (share a Mutex — see below)
examples/
  play_resampled.rs  # Host demo: decode → resample → rodio playback
```

---

## How we dodge `alloc`

Speex's resampler calls `calloc`/`free` during `speex_resampler_init` and
`speex_resampler_destroy`. It never allocates on the hot path. The standard
`no_std` escape is `extern crate alloc` and a `#[global_allocator]`, but for
this crate we skip both and use a **static bump arena** instead.

Mechanism:

1. `build.rs` passes `-Dcalloc=speex_rs_calloc`, `-Dfree=speex_rs_free`,
   `-Drealloc=speex_rs_realloc` to the C compiler. Every libc allocator
   reference inside the Speex sources resolves to our Rust symbols.
2. `src/arena.rs` defines those symbols as `#[no_mangle] extern "C"` and
   backs them with a `static AlignedArena` of 64 KiB (tune via `ARENA_SIZE`).
3. `speex_rs_calloc` bumps a pointer and zeroes the region (matching `calloc`
   semantics Speex expects). `speex_rs_free` is a no-op.
4. `Resampler::drop` calls `speex_resampler_destroy` and then `arena_reset()`,
   which returns the bump pointer to zero and zeroes the buffer for the next
   init.

Consequences and tradeoffs are noted in the open questions below.

---

## Open questions and rough edges

1. **Single-instance constraint.** Because the arena is a single static, only
   one `Resampler` can be alive at a time. `Resampler::new` returns
   `Err(AllocFailed)` if another instance still holds the arena. This is fine
   for the current use case (one stereo resampler in the audio pipeline), but
   would need splitting the arena into partitions or moving to a per-instance
   arena (passed through a generic) if two independent resamplers are ever
   needed. Integration tests serialize on a `Mutex` in `tests/common/mod.rs`
   for exactly this reason.

2. **Arena sizing is measured, not guessed.** `ARENA_SIZE = 32 KiB` covers
   `Quality::Best` (Q10) stereo at 44.1↔48 kHz with ~38% headroom. Measured
   peak usage (FIXED_POINT, host): Q0 ≈ 0.9 KB, Q5 ≈ 3.9 KB, Q7 ≈ 5.9 KB,
   Q10 ≈ 19.8 KB. `tests/arena_sizing.rs` runs the full matrix every CI build
   and fails if the arena would ever be undersized, so bumping to
   `Quality::Best` on-device will not silently fall off a cliff — you'll see
   the regression in CI first. Run with `--nocapture` to see the table.
   If you change channel counts or sample-rate pairs, re-run that test.
   Allocation failure at runtime surfaces as `Err(ResamplerError::AllocFailed)`
   from `Resampler::new`, never as a panic or UB.

3. **`speex_rs_realloc` is a leak.** Speex's resampler init doesn't actually
   call `realloc`, but `-Drealloc=…` is passed for safety. If Speex ever does
   call it, the old allocation is stranded in the arena until the whole arena
   resets on drop. Fine in practice; worth fixing if this crate is reused for
   a codec that does call `realloc`.

4. **`calloc`/`free` macro redefinitions leak into included headers.** The
   `-Dcalloc=speex_rs_calloc` trick mangles the prototypes in `<stdlib.h>` for
   the duration of the C compile. Our Rust-side `speex_rs_calloc` signature
   matches `void *(size_t, size_t)`, so it works, but if a future Speex update
   starts pulling in a header that uses `calloc` with a different signature
   this would break. If that ever happens, switch to patching the
   `OUTSIDE_SPEEX` alloc block in `resample.c` directly during vendoring.

5. **`RANDOM_PREFIX` is set to `speex`.** The `OUTSIDE_SPEEX` build path
   requires a prefix to avoid symbol clashes with a real libspeex. We pick
   `speex` so the mangled names come out identical to the upstream ones
   (`CAT(speex, _resampler_init)` == `speex_resampler_init`), which keeps the
   Rust FFI declarations simple. If you ever statically link this crate
   alongside actual Speex, change the prefix (e.g. to `speex_rs`) and update
   `src/ffi.rs` to match.

6. **`OUTSIDE_SPEEX` defined; `os_support.h` unused.** We take the
   `OUTSIDE_SPEEX` branch in `resample.c`, which bypasses `os_support.h`
   entirely. The file is still vendored because the alternative code path
   references it; leaving it in the tree documents what would change if we
   ever flipped the define. Don't delete it casually.

7. **`FIXED_STACK_ALLOC` is set to 1024 samples.** This forces a
   `spx_word16_t ystack[1024]` (~2 KiB) stack array inside the inner loop
   instead of a VLA. The default ESP-IDF task stack is 8 KiB, so this is
   comfortable — but if you push quality way up or hit stack overflow, the
   knob is in `build.rs`.

8. **No SIMD.** `resample_sse.h` and `resample_neon.h` are not enabled. Host
   benchmarks should still run well above real time. On the ESP32-S3, hand-
   writing a PIE-intrinsic version of `inner_product_single` is the most
   obvious speedup if the scalar path isn't fast enough (see design doc).

9. **Tests can't run fully in parallel.** Each integration-test file is its
   own binary, so files run in parallel, but the tests *within* each file
   share the static arena. `tests/common/mod.rs` gives them a `Mutex` to
   serialize on. If you add a new test file, include `mod common;` and call
   `let _g = common::serial();` at the top of every `#[test]`.

10. **`AtomicUsize` portability.** The arena uses `core::sync::atomic::AtomicUsize`,
    which is native on ESP32-S3 (32-bit Xtensa atomics) and every hosted target.
    If this crate is ever used on a target without native 32-bit atomics (some
    RISC-V chips, older Cortex-M0), swap `core::sync::atomic` for the
    `portable-atomic` crate — it's a drop-in replacement that falls back to a
    critical section when needed.

11. **Embedded target not yet built.** The crate is verified with `cargo
    build` / `cargo test` on macOS (aarch64-apple-darwin). The
    `xtensa-esp32s3-none-elf` build is claimed-but-unverified: if `<stdint.h>`
    on the Espressif toolchain ever omits any of `int16_t`…`uint64_t`, the
    stub `speex/speex/speexdsp_config_types.h` will need hardcoded typedefs
    instead of `#include <stdint.h>`. Also expect to reach for ESP-IDF's
    newlib for `<math.h>` (used by Speex's `sinc` computation at init).

12. **PSRAM placement is not wired up.** The arena lives in `.bss` (internal
    SRAM on the S3). For tight-SRAM setups, decorate the `ARENA` static with
    `#[link_section = ".ext_ram.bss"]` — the arena is only touched at init
    and by coefficient reads, so PSRAM latency is fine.

13. **Async integration is not provided.** The `process_interleaved` call is
    blocking (fast, but blocking). If you want to yield between blocks under
    Embassy, a thin `async fn` wrapper that chunks and `.await`s between
    chunks is straightforward to add later.
