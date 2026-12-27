//! Offline pitch-preserving time-stretch over the vendored Signalsmith Stretch header.
//!
//! `stretch_offline` is the only entry point: it stretches a whole mono buffer at a fixed
//! `playback_rate` (output/input) and is meant for the UI thread, never the audio callback.

use std::ffi::c_void;

unsafe extern "C" {
    fn acid_stretch_create(sample_rate: f32) -> *mut c_void;
    fn acid_stretch_destroy(handle: *mut c_void);
    fn acid_stretch_min_input(handle: *mut c_void, playback_rate: f64) -> usize;
    fn acid_stretch_exact(
        handle: *mut c_void,
        input: *const f32,
        input_len: usize,
        output: *mut f32,
        output_len: usize,
    ) -> bool;
}

struct StretchHandle(*mut c_void);

impl Drop for StretchHandle {
    fn drop(&mut self) {
        unsafe { acid_stretch_destroy(self.0) };
    }
}

/// Time-stretch `input` at `playback_rate` (output/input: `0.5` doubles duration, `2.0` halves
/// it) while keeping pitch. `1.0`, empty input, non-finite/non-positive rates or sample rate and
/// a library refusal all fall back to returning the input unchanged.
pub fn stretch_offline(input: &[f32], sample_rate: f32, playback_rate: f32) -> Vec<f32> {
    let invalid = input.is_empty()
        || !sample_rate.is_finite()
        || sample_rate <= 0.0
        || !playback_rate.is_finite()
        || playback_rate <= 0.0
        || input.iter().any(|s| !s.is_finite());
    if invalid || playback_rate == 1.0 {
        return input.to_vec();
    }

    let out_len_f = (input.len() as f64 / playback_rate as f64).round();
    if !out_len_f.is_finite() || out_len_f < 1.0 || out_len_f > i32::MAX as f64 {
        return input.to_vec();
    }
    let out_len = out_len_f as usize;

    unsafe {
        let handle = StretchHandle(acid_stretch_create(sample_rate));
        if handle.0.is_null() {
            return input.to_vec();
        }

        let min_input = acid_stretch_min_input(handle.0, playback_rate as f64);
        if min_input == 0 {
            return input.to_vec();
        }

        // `exact()` refuses input shorter than its seek length, so pad trailing zeros and
        // stretch the padded timeline; trimming below drops the padding's tail.
        let padded;
        let input_slice: &[f32] = if input.len() < min_input {
            padded = {
                let mut buf = Vec::with_capacity(min_input);
                buf.extend_from_slice(input);
                buf.resize(min_input, 0.0);
                buf
            };
            &padded
        } else {
            input
        };
        let padded_out_len = if input_slice.len() == input.len() {
            out_len
        } else {
            ((input_slice.len() as f64) / (playback_rate as f64)).round() as usize
        };

        let mut out = vec![0.0f32; padded_out_len];
        let ok = acid_stretch_exact(
            handle.0,
            input_slice.as_ptr(),
            input_slice.len(),
            out.as_mut_ptr(),
            out.len(),
        );
        if !ok {
            return input.to_vec();
        }
        out.truncate(out_len);
        out
    }
}
