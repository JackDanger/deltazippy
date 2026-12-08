//! FFI anchors for the delta-transform confidence audit: the two competitor
//! delta filters, compiled from the vendored `external/` submodules behind
//! `--features ffi-anchor` (see `build.rs`). The production path never links
//! any of this; only `benches/` and `tests/ffi_oracle.rs` call these.
//!
//! Matched settings: both competitors transform byte arrays with a
//! zero-initialised per-call state, distances 1..=256, exactly like
//! `deltazippy::{encode, decode}`. 7-Zip takes an in-place buffer with a
//! caller-owned 256-byte state (`Delta_Init` semantics = zeroed). liblzma's
//! loops run inside its coder struct (`decode_buffer` transforms the buffer
//! in place; `copy_and_encode` reads an input, writes an output).

#![allow(clippy::missing_safety_doc)]

use std::os::raw::c_uint;

/// The v0.0.1 per-byte reference implementation (the pre-F50 state this
/// branch started from) — the oracle every fast path must match byte for
/// byte, in every direction.
pub fn v0_encode(data: &[u8], distance: usize) -> Vec<u8> {
    let distance = distance.clamp(1, 256);
    let mut buf = vec![0u8; distance];
    let mut out = Vec::with_capacity(data.len());
    for (i, &b) in data.iter().enumerate() {
        let delta = b.wrapping_sub(buf[i % distance]);
        out.push(delta);
        buf[i % distance] = b;
    }
    out
}

pub fn v0_decode(packed: &[u8], distance: usize) -> Vec<u8> {
    let distance = distance.clamp(1, 256);
    let mut buf = vec![0u8; distance];
    let mut out = Vec::with_capacity(packed.len());
    for (i, &b) in packed.iter().enumerate() {
        let restored = b.wrapping_add(buf[i % distance]);
        out.push(restored);
        buf[i % distance] = restored;
    }
    out
}

// 7-Zip 26.06 `external/7zip/C/Delta.c` — plain in-place loops over a
// 256-byte state buffer (the d=1..4 unrolled variants are commented out
// upstream).
extern "C" {
    #[allow(dead_code)] // zero-init is folded into the wrappers' [0u8; 256]
    fn Delta_Init(state: *mut u8);
    fn Delta_Encode(state: *mut u8, delta: c_uint, data: *mut u8, size: usize);
    fn Delta_Decode(state: *mut u8, delta: c_uint, data: *mut u8, size: usize);
}

// xz (liblzma) delta loops driven through `benches/ffi/lzma_delta.c`.
extern "C" {
    fn lzma_delta_decode_buf(distance: usize, buffer: *mut u8, size: usize);
    fn lzma_delta_encode_buf(distance: usize, input: *const u8, out: *mut u8, size: usize);
}

/// 7-Zip delta decode: `data[i] += state[i % delta]`, state zeroed per call.
pub fn z7_delta_decode(data: &mut [u8], distance: usize) {
    let mut state = [0u8; 256];
    // SAFETY: `data` is a valid slice; `state` has DELTA_STATE_SIZE bytes.
    unsafe {
        Delta_Decode(
            state.as_mut_ptr(),
            distance as c_uint,
            data.as_mut_ptr(),
            data.len(),
        )
    };
}

/// 7-Zip delta encode: `data[i] -= state[i % delta]`, state updated with the
/// original byte, state zeroed per call.
pub fn z7_delta_encode(data: &mut [u8], distance: usize) {
    let mut state = [0u8; 256];
    // SAFETY: `data` is a valid slice; `state` has DELTA_STATE_SIZE bytes.
    unsafe {
        Delta_Encode(
            state.as_mut_ptr(),
            distance as c_uint,
            data.as_mut_ptr(),
            data.len(),
        )
    };
}

/// liblzma delta decode (vendored `decode_buffer`): in-place on the buffer,
/// coder state zero-initialised as the chain's filter init does.
pub fn lzma_delta_decode(data: &mut [u8], distance: usize) {
    // SAFETY: `data` is a valid slice.
    unsafe { lzma_delta_decode_buf(distance, data.as_mut_ptr(), data.len()) };
}

/// liblzma delta encode (vendored `copy_and_encode`): `out[i] = in[i] -
/// in[i - distance]` against its history ring.
pub fn lzma_delta_encode(input: &[u8], out: &mut [u8], distance: usize) {
    // SAFETY: both are valid slices of equal length.
    unsafe { lzma_delta_encode_buf(distance, input.as_ptr(), out.as_mut_ptr(), input.len()) };
}
