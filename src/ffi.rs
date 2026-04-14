#![allow(non_camel_case_types)]

use core::ffi::{c_int, c_void};

pub type spx_int16_t = i16;
pub type spx_uint32_t = u32;

#[repr(C)]
pub struct SpeexResamplerState {
    _private: [u8; 0],
}

extern "C" {
    pub fn speex_resampler_init(
        nb_channels: spx_uint32_t,
        in_rate: spx_uint32_t,
        out_rate: spx_uint32_t,
        quality: c_int,
        err: *mut c_int,
    ) -> *mut SpeexResamplerState;

    pub fn speex_resampler_destroy(st: *mut SpeexResamplerState);

    pub fn speex_resampler_process_interleaved_int(
        st: *mut SpeexResamplerState,
        input: *const spx_int16_t,
        in_len: *mut spx_uint32_t,
        output: *mut spx_int16_t,
        out_len: *mut spx_uint32_t,
    ) -> c_int;

    pub fn speex_resampler_set_rate_frac(
        st: *mut SpeexResamplerState,
        ratio_num: spx_uint32_t,
        ratio_den: spx_uint32_t,
        in_rate: spx_uint32_t,
        out_rate: spx_uint32_t,
    ) -> c_int;

    pub fn speex_resampler_skip_zeros(st: *mut SpeexResamplerState) -> c_int;

    pub fn speex_resampler_reset_mem(st: *mut SpeexResamplerState) -> c_int;

    pub fn speex_resampler_get_input_latency(st: *const SpeexResamplerState) -> c_int;

    pub fn speex_resampler_get_output_latency(st: *const SpeexResamplerState) -> c_int;
}

// Sanity check: the C side must see these symbols. Keep `c_void` visible so
// no warnings fire when bindings are compiled in isolation.
#[allow(dead_code)]
fn _unused(_p: *mut c_void) {}
