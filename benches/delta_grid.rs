//! Delta-transform confidence grid: ours vs the two strongest known
//! implementations under matched settings.
//!
//! Arms, all on byte buffers of the same shape and distance:
//! - `ours` — this crate's production path (`decode_in_place` / `encode`)
//! - `ours-api` — the full allocating `decode` API, for context
//! - `v0.0.1` — the per-byte pre-F50 code this branch started from (the
//!   reference every fast path must match), for the landed-fix slope
//! - `7z` — 7-Zip 26.06 `C/Delta.c` (vendored C, in place)
//! - `lzma` — liblzma's delta loops (vendored C; in place / in→out)
//!
//! The in-place arms each pay one `copy_from_slice` refresh inside the timed
//! leg, so every arm pays the same memcpy; the allocating arms are the arms'
//! own API contracts.
//!
//! Run under the bench lock:
//! `cargo bench --features ffi-anchor --bench delta_grid`

#[cfg(feature = "ffi-anchor")]
mod ffi;

/// Seeded pseudo-random bytes (deterministic across arms).
#[cfg(feature = "ffi-anchor")]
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

// The v0.0.1 reference lives in `ffi::{v0_decode, v0_encode}` so the bench
// and the oracle test share one source.
#[cfg(feature = "ffi-anchor")]
mod grid {
    use crate::ffi;
    use crate::ffi::{v0_decode, v0_encode};
    use std::hint::black_box;
    use std::time::Instant;
    fn median_ns(times: &mut [u128]) -> f64 {
        times.sort_unstable();
        times[times.len() / 2] as f64 / 1e6
    }

    type Arm<'a> = (&'static str, Box<dyn FnMut() -> u128 + 'a>);

    /// One-shot byte-identity sanity inside the grid binary itself.
    pub fn oracle_sanity() {
        let small = super::fixture(4096, 0xC0FFEE);
        for d in [1usize, 2, 4, 16, 17, 256] {
            let mut by_7z = small.clone();
            ffi::z7_delta_decode(&mut by_7z, d);
            assert_eq!(by_7z, deltazippy::decode(&small, d), "7z decode d={d}");
            let mut by_lzma = small.clone();
            ffi::lzma_delta_decode(&mut by_lzma, d);
            assert_eq!(by_lzma, deltazippy::decode(&small, d), "lzma decode d={d}");
            let mut by_7z = small.clone();
            ffi::z7_delta_encode(&mut by_7z, d);
            assert_eq!(by_7z, deltazippy::encode(&small, d), "7z encode d={d}");
            let mut by_lzma = vec![0u8; small.len()];
            ffi::lzma_delta_encode(&small, &mut by_lzma, d);
            assert_eq!(by_lzma, deltazippy::encode(&small, d), "lzma encode d={d}");
        }
    }

    /// A decode row: `v0.0.1 / 7z / lzma / ours / ours-api` medians.
    pub fn decode_row(section: &str, d: usize, input: &[u8], iters: usize) {
        let mut s7z = input.to_vec();
        let mut slzma = input.to_vec();
        let mut sours = input.to_vec();

        let mut arms: Vec<Arm> = vec![
            (
                "v0.0.1",
                Box::new(move || {
                    let t = Instant::now();
                    let out = v0_decode(black_box(input), d);
                    black_box(&out);
                    t.elapsed().as_nanos()
                }),
            ),
            (
                "7z",
                Box::new(move || {
                    let t = Instant::now();
                    s7z.copy_from_slice(input);
                    ffi::z7_delta_decode(&mut s7z, d);
                    black_box(&s7z[..]);
                    t.elapsed().as_nanos()
                }),
            ),
            (
                "lzma",
                Box::new(move || {
                    let t = Instant::now();
                    slzma.copy_from_slice(input);
                    ffi::lzma_delta_decode(&mut slzma, d);
                    black_box(&slzma[..]);
                    t.elapsed().as_nanos()
                }),
            ),
            (
                "ours",
                Box::new(move || {
                    let t = Instant::now();
                    sours.copy_from_slice(input);
                    deltazippy::decode_in_place(&mut sours, d);
                    black_box(&sours[..]);
                    t.elapsed().as_nanos()
                }),
            ),
            (
                "ours-api",
                Box::new(move || {
                    let t = Instant::now();
                    let out = deltazippy::decode(black_box(input), d);
                    black_box(&out);
                    t.elapsed().as_nanos()
                }),
            ),
        ];
        run_row(section, d, input, iters, &mut arms);
    }

    /// An encode row: `v0.0.1 / 7z / lzma / ours` medians.
    pub fn encode_row(section: &str, d: usize, input: &[u8], iters: usize) {
        let mut s7z = input.to_vec();
        let mut slzma = vec![0u8; input.len()];

        let mut arms: Vec<Arm> = vec![
            (
                "v0.0.1",
                Box::new(move || {
                    let t = Instant::now();
                    let out = v0_encode(black_box(input), d);
                    black_box(&out);
                    t.elapsed().as_nanos()
                }),
            ),
            (
                "7z",
                Box::new(move || {
                    let t = Instant::now();
                    s7z.copy_from_slice(input);
                    ffi::z7_delta_encode(&mut s7z, d);
                    black_box(&s7z[..]);
                    t.elapsed().as_nanos()
                }),
            ),
            (
                "lzma",
                Box::new(move || {
                    let t = Instant::now();
                    ffi::lzma_delta_encode(black_box(input), &mut slzma, d);
                    black_box(&slzma[..]);
                    t.elapsed().as_nanos()
                }),
            ),
            (
                "ours",
                Box::new(move || {
                    let t = Instant::now();
                    let out = deltazippy::encode(black_box(input), d);
                    black_box(&out);
                    t.elapsed().as_nanos()
                }),
            ),
        ];
        run_row(section, d, input, iters, &mut arms);
    }

    /// Interleave legs per round (rotating which leg goes first) and print
    /// the median row with ratios ours/7z and ours/lzma.
    fn run_row(section: &str, d: usize, input: &[u8], iters: usize, arms: &mut [Arm]) {
        let mut times: Vec<Vec<u128>> =
            vec![Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new()];
        times.truncate(arms.len());
        for r in 0..iters {
            let start = r % arms.len();
            for k in 0..arms.len() {
                let i = (start + k) % arms.len();
                let row = &mut times[i];
                row.push((arms[i].1)());
            }
        }
        let ms: Vec<f64> = times.iter_mut().map(|t| median_ns(t)).collect();
        let ratio = |ours_ms: f64, i: usize| ours_ms / ms[i];
        let v0i = arms.iter().position(|(n, _)| *n == "v0.0.1").unwrap();
        let z7i = arms.iter().position(|(n, _)| *n == "7z").unwrap();
        let lzmai = arms.iter().position(|(n, _)| *n == "lzma").unwrap();
        let oersi = arms.iter().position(|(n, _)| *n == "ours").unwrap();
        let oapi = arms.iter().position(|(n, _)| *n == "ours-api");
        let ours = ms[oersi];
        let oapi_col = oapi.map(|i| format!(" | {:.3}", ms[i])).unwrap_or_default();
        println!(
            "| {section} | {d} | {} | {:.3} | {:.3} | {:.3} | {:.3}{oapi_col} | {:.2} | {:.2} |",
            input.len() / 1024 / 1024,
            ms[v0i],
            ms[z7i],
            ms[lzmai],
            ours,
            ratio(ours, z7i),
            ratio(ours, lzmai),
        );
    }
}

#[cfg(feature = "ffi-anchor")]
fn main() {
    let iters: usize = std::env::var("DTZ_ITERS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(15);
    let input8 = crate::fixture(8 * 1024 * 1024, 0xA11CE);
    let input1 = crate::fixture(1024 * 1024, 0xB0B);

    println!(
        "deltazippy confidence grid — aarch64 Neoverse, median of {iters}, legs interleaved per round"
    );
    grid::oracle_sanity();
    println!("oracle sanity passed");
    println!("| section | d | MiB | v0.0.1 ms | 7z ms | lzma ms | ours ms | ours-api ms | ours/7z | ours/lzma |");
    println!("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|");

    // Decode sections follow our two decode paths: the NEON prefix scan for
    // d<=16 and the auto-vectorised block adds for d>=17. Encode is one
    // dependency-free zip for every distance.
    for d in [1usize, 2, 4, 8, 16] {
        grid::decode_row("decode/scan d<=16", d, &input8, iters);
    }
    for d in [32usize, 64, 128, 256] {
        grid::decode_row("decode/block d>=17", d, &input8, iters);
    }
    for d in [1usize, 4, 16, 256] {
        grid::encode_row("encode/zip", d, &input8, iters);
    }
    grid::decode_row("startup 1 MiB", 4, &input1, iters);
    grid::encode_row("startup 1 MiB", 4, &input1, iters);
}

#[cfg(not(feature = "ffi-anchor"))]
fn main() {
    eprintln!("build with --features ffi-anchor to run the confidence grid");
}
