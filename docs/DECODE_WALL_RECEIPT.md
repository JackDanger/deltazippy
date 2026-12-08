# Delta decode wall: attribution receipt (7zippy adversarial review F50)

**Ask:** 7zippy census v19/v20 delta lane (`7zz a -t7z -m0=delta:4 -m1=lzma2
-mmt=1 -mx=5`) decodes at ~1.55× ours/7zz. The LZMA range-coder share is
receipted separately in 7zippy's `DECODE_LEDGER.md`. This doc covers the
Delta filter pass by itself.

**Box:** Neoverse-V1 aarch64, 4 vCPU, rustc 1.100.1, 7-Zip 23.01 (arm64).
Corpus: silesia `mozilla` and `x-ray` (the binary-ish members), staged with
7zippy's `make corpora`. enwik8 failed its SHA-256 check on this box, but it
is text and not part of this lane.

## Method

* **Ours:** `cargo run --release --example filter_wall -- <member> 21`. This
  times `deltazippy::decode` alone, median of 21, on fixed prefixes of
  0.5/1/2/4/8 MiB.
* **7zz:** `scripts/filter_wall_7zz.sh <member> <d> 15`. It builds a
  `-m0=delta:D -m1=copy` folder and its `-m0=copy` twin, then runs `7zz t`
  on each (decode + CRC, no output write), median of 15. The difference
  between the two is 7zz's delta pass. Process start-up and CRC cancel out.

## Where the wall lives (code evidence)

7-Zip 23.01 `C/Delta.c` `Delta_Decode` decodes in place with a scalar loop:
`do *data = (Byte)(*data + data[-delta]); while (++data != lim);`. Its
unrolled 1–4 specialisations are commented out. There is no SIMD, and the
only cost is the store→load chain.

deltazippy v0.0.1 `decode` did more work per byte:

1. a `%` (integer divide) for `i % distance`
2. a load and a store against a separate `buf[channel]` state vector (two
   array loads per byte, counting the input)
3. `Vec::push`, which does a capacity check per byte and blocks
   vectorisation
4. allocation of both the state `Vec` and the output `Vec`

The result was about 0.33 B/cycle and no SIMD. The delta:4 pass ran at
**843 MB/s against 7zz's ~1.25 GB/s, or 1.49× ours/7zz**. That is the same
class as the census's 1.55× lane ratio, so the filter is a real share of the
lane wall. (d=1 ran at 445 MB/s against 7zz's ~405 MB/s.)

## The fix (landed here, byte-identical)

* `decode` = `packed.to_vec()` + new `decode_in_place`
  (`data[i] += data[i-d]`). The `%`, the state buffer and the per-byte push
  are gone.
* **aarch64, d ≤ 16:** a NEON prefix scan, 16 bytes per step. Each vector is
  first scanned in-register (`v += v<<d`, `v += v<<2d`, … via `tbl`, at most
  4 steps for d=1, 2 for d=4). The carry from the previous vector is then a
  single `tbl` (lane `j` ← previous lane `16-d+(j mod d)`) plus an `add`. The
  loop-carried chain is 2 instructions per 16 bytes. This is the "by-64 /
  interleaved carries" idea at width 16: the per-byte chain of 7zz's loop
  becomes a per-vector chain.
* **d ≥ 17 (all targets):** block `k` depends only on block `k-1`, so each
  d-byte block add is a plain zip that LLVM auto-vectorises.
* **Other targets, d < 16:** 7zz's own loop shape (in place, no divide).
* `encode` now uses a dependency-free zip (`data[i] - data[i-d]`), which
  auto-vectorises.
* **Pinning:** `tests/fixtures.rs` pins FNV digests of encode/decode output
  computed with the v0.0.1 code (12 distances × 6 lengths). A unit test
  checks decode, encode and in-place decode against the v0.0.1 reference for
  every d in 0..=258 at 78 lengths.

## Walls (median-of-N, MB/s, mozilla; x-ray within ±3%)

| len | d | v0.0.1 crate | 7zz delta pass | deltazippy now | now/7zz wall |
|---|---|---|---|---|---|
| 0.5 MiB | 4 | 844 | 838 | 6435 | 0.13× |
| 1 MiB | 4 | 843 | 919 | 6372 | 0.14× |
| 2 MiB | 4 | 843 | 877 | 6244 | 0.14× |
| 4 MiB | 4 | 843 | 1125 | 6095 | 0.18× |
| 8 MiB | 4 | 843 | 1238 | 5985 | **0.21×** (was 1.47×) |
| 8 MiB | 1 | 446 | 406 | 5943 | 0.07× (was 0.91×) |
| 8 MiB | 16 | 838 | — | 8097 | — |
| 8 MiB | 256 | 843 | — | 12727 | — |

The "v0.0.1 crate" column is the crate's own `decode` at 61eb317, from the
same harness. The example's in-file copy of v0.0.1 inlines differently and
reads 465 MB/s. That copy is the `v0_ms` column of `filter_wall`. The 7zz
pass ratio is noisy below 2 MiB because the pass is under 1 ms against
~4 ms of process start-up, so 4–8 MiB is the reliable row.

## What remains (not done this session)

* **Umbrella re-verify:** 7zippy depends on `path = "../deltazippy"`, and
  the other sibling path deps (lazippy etc.) are not checked out on this
  box, so the census lane wasn't re-run here. Bump the sibling and re-run
  the delta lane on the frozen box. Expected effect: the filter's ~6.7 ms
  per 8 MiB drops to ~1.4 ms. What's left of the 1.55× is then the LZMA2
  leg plus the bond-graph walk's per-hop buffer clone
  (`src/pipeline/mod.rs decode_chain`, already named in the ledger).
* **Umbrella can call `decode_in_place`** on the buffer it already owns.
  That saves the `to_vec` copy (~0.3 ms per 8 MiB).
* **x86_64:** the NEON kernel ports 1:1 to SSSE3 (`pshufb` zeroes on a set
  high bit, the same as `tbl` out-of-range). It needs runtime detection and
  an x86 box to verify, so it wasn't done here. x86 currently takes the
  scalar in-place path for d < 16, which already removes the divide, the
  state buffer and the push.
