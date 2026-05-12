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
/// For each position `i` in `data`, output `data[i] - buf[i % distance]` (mod 256),
/// where `buf` is a circular buffer of length `distance` initialized to zeros.
///
/// `distance` is clamped to `1..=256`.
pub fn encode(data: &[u8], distance: usize) -> Vec<u8> {
    let distance = distance.clamp(1, MAX_DISTANCE);
    let mut buf = vec![0u8; distance];
    let mut out = Vec::with_capacity(data.len());
    for (i, &b) in data.iter().enumerate() {
        let channel = i % distance;
        let delta = b.wrapping_sub(buf[channel]);
        out.push(delta);
        buf[channel] = b;
    }
    out
}

/// Apply the Delta decoding transformation.
///
/// For each position `i` in `packed`, output `packed[i] + buf[i % distance]` (mod 256),
/// where `buf` is a circular buffer of length `distance` initialized to zeros.
///
/// `distance` is clamped to `1..=256`.
pub fn decode(packed: &[u8], distance: usize) -> Vec<u8> {
    let distance = distance.clamp(1, MAX_DISTANCE);
    let mut buf = vec![0u8; distance];
    let mut out = Vec::with_capacity(packed.len());
    for (i, &b) in packed.iter().enumerate() {
        let channel = i % distance;
        let restored = b.wrapping_add(buf[channel]);
        out.push(restored);
        buf[channel] = restored;
    }
    out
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

    #[test]
    fn distance_256_round_trip() {
        let data: Vec<u8> = (0u8..=255).cycle().take(2048).collect();
        let encoded = encode(&data, 256);
        let decoded = decode(&encoded, 256);
        assert_eq!(decoded, data);
    }
}
