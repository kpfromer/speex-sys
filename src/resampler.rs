use core::ffi::c_int;

use crate::arena;
use crate::error::ResamplerError;
use crate::ffi;

#[derive(Debug, Clone, Copy)]
#[repr(i32)]
pub enum Quality {
    Fastest = 0,
    VoIP = 3,
    Desktop = 5,
    High = 7,
    Best = 10,
}

pub struct Resampler {
    state: *mut ffi::SpeexResamplerState,
    channels: u32,
    in_rate: u32,
    out_rate: u32,
}

unsafe impl Send for Resampler {}

impl Resampler {
    pub fn new(
        channels: u32,
        in_rate: u32,
        out_rate: u32,
        quality: Quality,
    ) -> Result<Self, ResamplerError> {
        if arena::arena_in_use() {
            return Err(ResamplerError::AllocFailed);
        }

        let mut err: c_int = 0;
        let state = unsafe {
            ffi::speex_resampler_init(channels, in_rate, out_rate, quality as c_int, &mut err)
        };
        if let Some(e) = ResamplerError::from_speex(err) {
            return Err(e);
        }
        if state.is_null() {
            return Err(ResamplerError::AllocFailed);
        }
        unsafe { ffi::speex_resampler_skip_zeros(state) };

        Ok(Self {
            state,
            channels,
            in_rate,
            out_rate,
        })
    }

    /// Process interleaved i16 samples.
    ///
    /// Returns `(input_frames_consumed, output_frames_produced)`.
    /// A frame is one sample per channel.
    pub fn process_interleaved(
        &mut self,
        input: &[i16],
        output: &mut [i16],
    ) -> Result<(u32, u32), ResamplerError> {
        let mut in_len = (input.len() / self.channels as usize) as u32;
        let mut out_len = (output.len() / self.channels as usize) as u32;

        let ret = unsafe {
            ffi::speex_resampler_process_interleaved_int(
                self.state,
                input.as_ptr(),
                &mut in_len,
                output.as_mut_ptr(),
                &mut out_len,
            )
        };

        if let Some(e) = ResamplerError::from_speex(ret) {
            return Err(e);
        }
        Ok((in_len, out_len))
    }

    pub fn set_rates(&mut self, in_rate: u32, out_rate: u32) -> Result<(), ResamplerError> {
        let ret = unsafe {
            ffi::speex_resampler_set_rate_frac(self.state, in_rate, out_rate, in_rate, out_rate)
        };
        if let Some(e) = ResamplerError::from_speex(ret) {
            return Err(e);
        }
        self.in_rate = in_rate;
        self.out_rate = out_rate;
        Ok(())
    }

    pub fn reset(&mut self) {
        unsafe { ffi::speex_resampler_reset_mem(self.state) };
    }

    pub fn input_latency(&self) -> u32 {
        unsafe { ffi::speex_resampler_get_input_latency(self.state) as u32 }
    }

    pub fn output_latency(&self) -> u32 {
        unsafe { ffi::speex_resampler_get_output_latency(self.state) as u32 }
    }

    pub fn channels(&self) -> u32 {
        self.channels
    }

    pub fn in_rate(&self) -> u32 {
        self.in_rate
    }

    pub fn out_rate(&self) -> u32 {
        self.out_rate
    }

    /// Recommended output buffer length (in i16 samples) for a given input
    /// buffer length (also i16 samples). Adds 16 frames of headroom.
    pub fn output_buf_size(&self, input_samples: usize) -> usize {
        let input_frames = input_samples / self.channels as usize;
        let out_frames = (input_frames as u64 * self.out_rate as u64 / self.in_rate as u64)
            as usize
            + 16;
        out_frames * self.channels as usize
    }
}

impl Drop for Resampler {
    fn drop(&mut self) {
        unsafe { ffi::speex_resampler_destroy(self.state) };
        arena::arena_reset();
    }
}
