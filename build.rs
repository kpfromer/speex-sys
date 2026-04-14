fn main() {
    println!("cargo:rerun-if-changed=speex");
    println!("cargo:rerun-if-changed=build.rs");

    let mut build = cc::Build::new();
    build
        .file("speex/resample.c")
        .include("speex")
        .include("speex/speex")
        // OUTSIDE_SPEEX pulls the `static void *speex_alloc(int) { return calloc(size,1); }`
        // branch at the top of resample.c, rather than pulling in os_support.h. The
        // calloc/free references then get redirected by the -D flags below to our
        // Rust-provided bump arena symbols.
        .define("OUTSIDE_SPEEX", None)
        // OUTSIDE_SPEEX requires a RANDOM_PREFIX macro to rename the public
        // symbols away from plain `speex_resampler_*` to avoid clashing with
        // a real libspeex. Using `speex` keeps the symbol names identical to
        // the upstream ones (CAT(speex,_resampler_init) == speex_resampler_init),
        // which is what our FFI declarations expect.
        .define("RANDOM_PREFIX", Some("speex"))
        .define("FIXED_POINT", None)
        .define("EXPORT", Some(""))
        // Speex allocates an on-stack ystack array sized to FIXED_STACK_ALLOC when
        // the macro is set. Without it, it uses a VLA, which is undesirable on
        // tiny embedded stacks. 1024 samples × 2 bytes = 2 KB scratch — safe on
        // the ESP32-S3 default task stack (8 KB).
        .define("FIXED_STACK_ALLOC", Some("1024"))
        // Redirect the libc calls in the OUTSIDE_SPEEX alloc branch to our own
        // bump-arena symbols. See src/arena.rs.
        .define("calloc", Some("speex_rs_calloc"))
        .define("free", Some("speex_rs_free"))
        .define("realloc", Some("speex_rs_realloc"))
        .warnings(false);

    // These unused-result warnings fire inside Speex's own code and are not ours to fix.
    build.flag_if_supported("-Wno-unused-function");
    build.flag_if_supported("-Wno-unused-parameter");
    build.flag_if_supported("-Wno-sign-compare");

    build.compile("speex_resampler");
}
