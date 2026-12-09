//! Pinned decode/encode output digests (computed with the v0.0.1 per-byte
//! implementation) so any fast path stays byte-identical.

fn fnv1a(data: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in data {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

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

const DISTANCES: [usize; 12] = [1, 2, 3, 4, 5, 7, 8, 15, 16, 17, 100, 256];
const LENS: [usize; 6] = [0, 1, 15, 17, 1000, 65_537];

fn digest_all(f: fn(&[u8], usize) -> Vec<u8>) -> u64 {
    let mut acc = Vec::new();
    for &len in &LENS {
        let input = fixture(len, len as u64 + 7);
        for &d in &DISTANCES {
            acc.extend_from_slice(&fnv1a(&f(&input, d)).to_le_bytes());
        }
    }
    fnv1a(&acc)
}

#[test]
fn decode_digest_pinned() {
    assert_eq!(digest_all(deltazippy::decode), DECODE_DIGEST);
}

#[test]
fn encode_digest_pinned() {
    assert_eq!(digest_all(deltazippy::encode), ENCODE_DIGEST);
}

#[test]
#[ignore]
fn print_digests() {
    println!(
        "DECODE_DIGEST={:#x} ENCODE_DIGEST={:#x}",
        digest_all(deltazippy::decode),
        digest_all(deltazippy::encode)
    );
}

const DECODE_DIGEST: u64 = 0xc09d_982b_c0c4_8134;
const ENCODE_DIGEST: u64 = 0x766b_e29e_182d_e929;
