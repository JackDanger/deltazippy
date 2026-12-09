//! deltazippy — Pure-Rust Delta filter for 7z archives, part of the 7zippy umbrella.
//!
//! The Delta filter is a simple byte-differencing pre-conditioner used in 7z archives.
//! It improves compression of data with regularly-spaced channels (e.g. multi-channel
//! audio or interleaved sample data) by replacing each byte with the difference from
//! the byte `distance` positions earlier.
//!
//! ## Usage
//!
//! ```rust
//! // Default distance=1 (adjacent byte delta)
//! let data = b"Hello, Delta filter!";
//! let encoded = deltazippy::encode(data, 1);
//! let decoded = deltazippy::decode(&encoded, 1);
//! assert_eq!(decoded, data);
//! ```
//!
//! ## Properties
//!
//! One property byte: `distance - 1` (0x00 → distance 1, 0xFF → distance 256).
//! The maximum supported distance is 256 (matches 7z's own limit).

#![deny(unsafe_op_in_unsafe_fn)]

pub mod error;

/// Maximum supported distance value (matches 7z's own limit: 256 channels).
const MAX_DISTANCE: usize = 256;

/// Apply the Delta encoding transformation.
///
/// For each position `i` in `data`, output `data[i] - data[i - distance]` (mod 256),
/// treating bytes before the start as zero (7z's zero-initialised state).
///
/// `distance` is clamped to `1..=256`.
pub fn encode(data: &[u8], distance: usize) -> Vec<u8> {
    let d = distance.clamp(1, MAX_DISTANCE);
    let mut out = Vec::with_capacity(data.len());
    out.extend_from_slice(&data[..d.min(data.len())]);
    if data.len() > d {
        // No loop-carried dependency: a plain zip that LLVM vectorises.
        out.extend(
            data[d..]
                .iter()
                .zip(&data[..data.len() - d])
                .map(|(&b, &p)| b.wrapping_sub(p)),
        );
    }
    out
}

/// Apply the Delta decoding transformation.
///
/// For each position `i` in `packed`, output `packed[i] + out[i - distance]` (mod 256),
/// treating bytes before the start as zero (7z's zero-initialised state).
///
/// `distance` is clamped to `1..=256`.
pub fn decode(packed: &[u8], distance: usize) -> Vec<u8> {
    let mut out = packed.to_vec();
    decode_in_place(&mut out, distance);
    out
}

/// In-place [`decode`]: `data[i] += data[i - distance]` for `i >= distance`.
///
/// Byte-identical to [`decode`]; avoids the output allocation when the
/// caller already owns the buffer. `distance` is clamped to `1..=256`.
pub fn decode_in_place(data: &mut [u8], distance: usize) {
    let d = distance.clamp(1, MAX_DISTANCE);
    if data.len() <= d {
        return; // every byte's predecessor is the zero state
    }
    #[cfg(target_arch = "aarch64")]
    if d <= 16 {
        // SAFETY: NEON is a mandatory feature of every aarch64 target.
        unsafe { neon::decode_small(data, d) };
        return;
    }
    if d >= 16 {
        decode_blocks(data, d);
    } else {
        decode_scalar(data, d);
    }
}

/// `distance >= 16`: block `k` depends only on block `k - 1`, and within a
/// block there is no dependency, so each block add vectorises.
fn decode_blocks(data: &mut [u8], d: usize) {
    let mut i = d;
    while i < data.len() {
        let (head, tail) = data.split_at_mut(i);
        let prev = &head[i - d..];
        let n = d.min(tail.len());
        for (c, &p) in tail[..n].iter_mut().zip(&prev[..n]) {
            *c = c.wrapping_add(p);
        }
        i += d;
    }
}

/// Portable small-distance path (7zz's own loop shape): one serial add chain
/// per channel, no division, no state buffer.
#[cfg_attr(target_arch = "aarch64", allow(dead_code))]
fn decode_scalar(data: &mut [u8], d: usize) {
    for i in d..data.len() {
        data[i] = data[i].wrapping_add(data[i - d]);
    }
}

#[cfg(target_arch = "aarch64")]
mod neon {
    use core::arch::aarch64::*;

    /// Lane-shift-up-by-`s` index table for `vqtbl1q_u8` (out-of-range → 0).
    const fn shift_idx(s: usize) -> [u8; 16] {
        let mut t = [0xFFu8; 16];
        let mut j = s;
        while j < 16 {
            t[j] = (j - s) as u8;
            j += 1;
        }
        t
    }

    /// Distance-`d` prefix scan, 16 bytes per step, for `1 <= d <= 16`.
    ///
    /// Each 16-byte vector `v` is first scanned in-register (`v += v << d`,
    /// `v += v << 2d`, ... while the shift is < 16 lanes), so lane `j` holds
    /// the sum of its in-vector channel chain `j, j-d, ...`. The only
    /// loop-carried work is then one `tbl` + `add`: lane `j` adds the
    /// previous output vector's lane `16 - d + (j mod d)`, the last
    /// restored byte of its channel. The previous vector starts as zero —
    /// 7z's zero-initialised state.
    ///
    /// # Safety
    /// Requires NEON (always present on aarch64); `1 <= d <= 16`.
    #[target_feature(enable = "neon")]
    pub(super) unsafe fn decode_small(data: &mut [u8], d: usize) {
        debug_assert!((1..=16).contains(&d));
        // SAFETY: forwarded caller contract.
        unsafe {
            match d {
                1 => run::<4>(data, d),
                2 | 3 => run::<3>(data, d),
                4..=7 => run::<2>(data, d),
                8..=15 => run::<1>(data, d),
                _ => run::<0>(data, d),
            }
        }
    }

    #[target_feature(enable = "neon")]
    #[inline]
    unsafe fn run<const STEPS: usize>(data: &mut [u8], d: usize) {
        let mut shifts = [vdupq_n_u8(0); STEPS];
        for (k, sh) in shifts.iter_mut().enumerate() {
            let t = shift_idx(d << k);
            // SAFETY: `t` is a 16-byte array.
            *sh = unsafe { vld1q_u8(t.as_ptr()) };
        }
        let mut carry_t = [0u8; 16];
        for (j, c) in carry_t.iter_mut().enumerate() {
            *c = (16 - d + j % d) as u8;
        }
        // SAFETY: 16-byte array.
        let carry = unsafe { vld1q_u8(carry_t.as_ptr()) };

        let n = data.len();
        let p = data.as_mut_ptr();
        let mut prev = vdupq_n_u8(0);
        let mut i = 0;
        while i + 16 <= n {
            // SAFETY: `i + 16 <= n`, so `p.add(i)..p.add(i + 16)` is in bounds.
            unsafe {
                let mut v = vld1q_u8(p.add(i));
                for sh in &shifts {
                    v = vaddq_u8(v, vqtbl1q_u8(v, *sh));
                }
                v = vaddq_u8(v, vqtbl1q_u8(prev, carry));
                vst1q_u8(p.add(i), v);
                prev = v;
            }
            i += 16;
        }
        // Tail (< 16 bytes): every predecessor index `i - d` is either an
        // already-restored byte or, when `n < 16`, the zero state.
        for k in i.max(d)..n {
            data[k] = data[k].wrapping_add(data[k - d]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_distance_1() {
        let data = b"Hello, Delta filter!";
        let encoded = encode(data, 1);
        let decoded = decode(&encoded, 1);
        assert_eq!(decoded.as_slice(), data);
    }

    #[test]
    fn round_trip_distance_4() {
        let data: Vec<u8> = (0u8..=255).cycle().take(1024).collect();
        let encoded = encode(&data, 4);
        let decoded = decode(&encoded, 4);
        assert_eq!(decoded, data);
    }

    #[test]
    fn encode_known_values_distance_1() {
        // Input: [1, 3, 6, 10, 15, 21] → differences: [1, 2, 3, 4, 5, 6]
        let input = [1u8, 3, 6, 10, 15, 21];
        let encoded = encode(&input, 1);
        assert_eq!(encoded, vec![1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn decode_known_values_distance_1() {
        // Packed: [1, 2, 3, 4, 5, 6] → cumulative sums: [1, 3, 6, 10, 15, 21]
        let packed = [1u8, 2, 3, 4, 5, 6];
        let decoded = decode(&packed, 1);
        assert_eq!(decoded, vec![1, 3, 6, 10, 15, 21]);
    }

    #[test]
    fn wrap_around_is_modulo_256() {
        // 5 - 250 = -245 → wraps to 11 (mod 256)
        let input = [250u8, 5];
        let encoded = encode(&input, 1);
        assert_eq!(encoded[0], 250); // first byte: prev=0, 250-0=250
        assert_eq!(encoded[1], 5u8.wrapping_sub(250)); // = 11
        let decoded = decode(&encoded, 1);
        assert_eq!(decoded, input.to_vec());
    }

    #[test]
    fn empty_input() {
        assert!(encode(&[], 1).is_empty());
        assert!(decode(&[], 1).is_empty());
    }

    /// The v0.0.1 per-byte decode: the reference every fast path must match.
    fn decode_ref(packed: &[u8], distance: usize) -> Vec<u8> {
        let distance = distance.clamp(1, MAX_DISTANCE);
        let mut buf = vec![0u8; distance];
        let mut out = Vec::with_capacity(packed.len());
        for (i, &b) in packed.iter().enumerate() {
            let restored = b.wrapping_add(buf[i % distance]);
            out.push(restored);
            buf[i % distance] = restored;
        }
        out
    }

    fn encode_ref(data: &[u8], distance: usize) -> Vec<u8> {
        let distance = distance.clamp(1, MAX_DISTANCE);
        let mut buf = vec![0u8; distance];
        let mut out = Vec::with_capacity(data.len());
        for (i, &b) in data.iter().enumerate() {
            out.push(b.wrapping_sub(buf[i % distance]));
            buf[i % distance] = b;
        }
        out
    }

    #[test]
    fn matches_reference_every_distance_and_short_length() {
        let mut s: u32 = 1;
        let data: Vec<u8> = (0..1100)
            .map(|_| {
                s = s.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                (s >> 16) as u8
            })
            .collect();
        for d in 0..=258 {
            for len in (0..=70).chain([255, 256, 257, 511, 512, 513, 1100]) {
                let x = &data[..len];
                assert_eq!(decode(x, d), decode_ref(x, d), "decode d={d} len={len}");
                assert_eq!(encode(x, d), encode_ref(x, d), "encode d={d} len={len}");
                let mut ip = x.to_vec();
                decode_in_place(&mut ip, d);
                assert_eq!(ip, decode_ref(x, d), "in-place d={d} len={len}");
            }
        }
    }

    #[test]
    fn distance_256_round_trip() {
        let data: Vec<u8> = (0u8..=255).cycle().take(2048).collect();
        let encoded = encode(&data, 256);
        let decoded = decode(&encoded, 256);
        assert_eq!(decoded, data);
    }
}
