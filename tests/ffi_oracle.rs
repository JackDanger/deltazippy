//! Byte-identity oracle: ours == v0.0.1 reference == 7-Zip C == liblzma C,
//! for every distance and shape the audit's fast paths touch.
//!
//! Run: `cargo test --release --features ffi-anchor --test ffi_oracle`
//! (the oracle links the vendored `external/` sources compiled by
//! `build.rs`; without the feature this file compiles to nothing).

#![cfg(feature = "ffi-anchor")]

#[path = "../benches/ffi/mod.rs"]
mod ffi;

/// Seeded pseudo-random bytes (same generator as the pinned fixtures).
fn fixture(len: usize, seed: u64) -> Vec<u8> {
    let mut s = seed;
    (0..len)
        .map(|_| {
            s = s
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (s >> 33) as u8
        })
        .collect()
}

fn check_all_arms(input: &[u8], d: usize) {
    // decode: both C filters and our fast paths match the v0.0.1 reference.
    let expected = ffi::v0_decode(input, d);
    assert_eq!(
        deltazippy::decode(input, d),
        expected,
        "decode d={} len={}",
        d,
        input.len()
    );
    let mut c7z = input.to_vec();
    ffi::z7_delta_decode(&mut c7z, d);
    assert_eq!(c7z, expected, "7z decode d={} len={}", d, input.len());
    let mut clzma = input.to_vec();
    ffi::lzma_delta_decode(&mut clzma, d);
    assert_eq!(clzma, expected, "lzma decode d={} len={}", d, input.len());
    let mut inplace = input.to_vec();
    deltazippy::decode_in_place(&mut inplace, d);
    assert_eq!(inplace, expected, "in-place d={} len={}", d, input.len());

    // encode
    let expected = ffi::v0_encode(input, d);
    assert_eq!(
        deltazippy::encode(input, d),
        expected,
        "encode d={} len={}",
        d,
        input.len()
    );
    let mut c7z = input.to_vec();
    ffi::z7_delta_encode(&mut c7z, d);
    assert_eq!(c7z, expected, "7z encode d={} len={}", d, input.len());
    let mut clzma = vec![0u8; input.len()];
    ffi::lzma_delta_encode(input, &mut clzma, d);
    assert_eq!(clzma, expected, "lzma encode d={} len={}", d, input.len());
}

/// Every length 0..=64 x every distance 1..=256, all six arms.
#[test]
fn oracle_every_short_length_and_distance() {
    let data = fixture(70, 1);
    for len in 0..=64usize {
        for d in 1..=256usize {
            check_all_arms(&data[..len], d);
        }
    }
}

/// Block-edge lengths and large buffers, sampled distances on both decode
/// tiers (scan d<=16, block d>=17).
#[test]
fn oracle_block_edges_and_large_lengths() {
    let data = fixture(70_000, 2);
    for len in [
        65usize, 100, 127, 128, 129, 255, 256, 257, 511, 512, 65_536, 69_999,
    ] {
        for d in [1usize, 2, 4, 8, 15, 16, 17, 32, 100, 255, 256] {
            check_all_arms(&data[..len], d);
        }
    }
}
