# Confidence audit — deltazippy delta transform (decode + encode, all distances to 256)

**Verdict: no other known implementation is faster than this crate in any
grid row.** Every per-section per-competitor row is **ours-under**; the
minimum headroom is **2.6x** (scan d=8 vs 7-Zip) and the typical row is
3–25x. No slower rows, so no lever list was needed this audit; the landed
fix called for by the standing rule (the F50 in-place/NEON state over the
v0.0.1 per-byte code) is part of this branch and is gated by byte-identity
tests.

**Box:** aarch64 Neoverse-V1, 4 cores (grid pinned to core 2 with
`taskset -c 2`), rustc 1.100.1, gcc 13.3.0 `-O2` for both C brands,
7-Zip 26.06 (`external/7zip` @ `d3296e3`), xz/liblzma master 5.8.5+graft
(`external/xz` @ `59fe283`). Numbers are for this box; compare ratios across
boxes, not absolute µs.

**Bench discipline:** every bench run on this box ran inside
`/tmp/jz-fleet/bench.lock` (the shared fleet lock, 60 s poll). Research and
code happened outside the lock.

## 1) Inventory (the standing-rule receipt list)

| competitor | its hot loop | code evidence |
|---|---|---|
| 7-Zip 26.06 `C/Delta.c` | plain scalar in-place loop, state buffer of 256 | `Delta_Decode`: `do *data = (Byte)(*data + state[i++]); while (++data != lim);` with a state-shift epilogue every call. The 1–4 unrolled variants are **commented out** upstream (`Delta.c:106..`). `Delta_Encode`: `temp[256]` copy then a backward pair loop. No SIMD anywhere in the file. |
| liblzma (xz 5.8.x) delta | plain scalar loops over a 256-byte history ring | `delta_decoder.c::decode_buffer`: `buffer[i] += coder->history[(distance + coder->pos) & 0xFF]; coder->history[coder->pos-- & 0xFF] = buffer[i];` — store→load-forward on the history cell every byte. Encoder: `copy_and_encode` / `encode_in_place`, same shape. **No SIMD/LPC-opt variant exists in-tree** (`grep -ri 'sse\|avx\|neon' external/xz/src/liblzma/delta/` is empty; the only vector hint is a `novector` pragma for NVHPC). |
| our own NEON prefix-scan (F50, standing-rule in-place state) | in-place `data[i] += data[i-d]`, NEON prefix scan for d<=16, block adds d>=17 | ported here unchanged from the base repo's landed commit `438553e` (`docs/DECODE_WALL_RECEIPT.md`); decode = `to_vec` + `decode_in_place`, new public `decode_in_place`, encode = dependency-free zip. |

That is the complete list of strongest known implementations for this
transform: 7-Zip's own filter, liblzma's filter, and our best landed work.
No sibling audit found a delta-SIMD lane, and neither upstream tree has one.

## 2) Vendoring (bench-only, production stays pure Rust)

* `external/7zip` and `external/xz` are depth-1 git submodules
  (`git submodule update --init --depth 1 external/7zip external/xz`).
* `build.rs` compiles the two oracles behind `--features ffi-anchor`
  (`cc`, `-O2`, `-DNDEBUG`; 7-Zip's `C/Delta.c` whole file; liblzma's
  delta via `benches/ffi/lzma_delta.c`, which includes the vendored
  `delta_decoder.c`/`delta_encoder.c` verbatim and stubs only the
  filter-chain lifecycle glue — `decode_buffer`/`copy_and_encode` are the
  real upstream loops). Without the feature `cc` is not a build dependency
  and the library stays pure Rust.
* Driver: `benches/ffi/mod.rs` wraps each C filter as a leg; Rust extern
  declarations are `Delta_{Encode,Decode}` and `lzma_delta_{encode_buf,
  decode_buf}`.

## 3) Byte identity (the gates)

`cargo test --release --features ffi-anchor --test ffi_oracle` proves
**ours == v0.0.1 reference == 7-Zip C == liblzma C** in both directions:
every length 0..=64 × every distance 1..=256 (~16 k cases/class), plus
block-edge lengths (65…69 999) × distances {1,2,4,8,15,16,17,32,100,255,256}
— decode, encode, and in-place arms all pinned. On the production path
(without the feature) `cargo test` keeps the older gates: pinned v0.0.1
FNV digests (`tests/fixtures.rs`) and the exhaustive d=0..=258 × 78 lengths
unit test against the per-byte reference. All green on this branch, both
feature configs.

## 4) The grid

`cargo bench --features ffi-anchor --bench delta_grid`, median-of-21, legs
interleaved per round, one 8 MiB xorshift buffer plus a 1 MiB startup row.
Sections follow our decode paths: the NEON prefix scan (d<=16), the
auto-vectorised block adds (d>=17), and the encode zip (one path for all
distances). Every in-place leg pays the same `copy_from_slice` refresh
inside the timed leg, so arms differ only in the transform itself; the
allocating arms are the arms' own API contracts. A byte-identity sanity
check (the oracle, floor of every timed verdict) runs inside the grid
binary before any timing is trusted.

Times in ms for one pass over the buffer; ratio = ours/competitor (< 1 =
ours faster).

### Decode — NEON-prefix-scan section (d <= 16), 8 MiB

| d | 7z ms | lzma ms | ours ms | ours-api ms | ours/7z | ours/lzma | verdict |
|---:|---:|---:|---:|---:|---:|---:|---|
| 1 | 16.665 | 19.827 | 1.558 | 1.559 | **0.09** | **0.08** | ours-under |
| 2 | 8.754 | 10.300 | 1.620 | 1.622 | **0.19** | **0.16** | ours-under |
| 4 | 4.875 | 8.111 | 1.594 | 1.600 | **0.33** | **0.20** | ours-under |
| 8 | 4.388 | 8.082 | 1.620 | 1.623 | **0.37** | **0.20** | ours-under |
| 16 | 4.382 | 8.078 | 1.154 | 1.150 | **0.26** | **0.14** | ours-under |

### Decode — block-adds section (d >= 17), 8 MiB

| d | 7z ms | lzma ms | ours ms | ours-api ms | ours/7z | ours/lzma | verdict |
|---:|---:|---:|---:|---:|---:|---:|---|
| 32 | 4.396 | 8.087 | 1.414 | 1.413 | **0.32** | **0.17** | ours-under |
| 64 | 4.382 | 8.075 | 0.898 | 0.903 | **0.20** | **0.11** | ours-under |
| 128 | 4.833 | 8.093 | 0.702 | 0.702 | **0.15** | **0.09** | ours-under |
| 256 | 4.840 | 8.100 | 0.676 | 0.684 | **0.14** | **0.08** | ours-under |

### Encode — zip section, 8 MiB (ours = the `encode` API; v0.0.1 arm is its own API)

| d | 7z ms | lzma ms | ours ms | ours/7z | ours/lzma | verdict |
|---:|---:|---:|---:|---:|---:|---|
| 1 | 3.696 | 7.827 | 0.368 | **0.10** | **0.05** | ours-under |
| 4 | 3.722 | 8.198 | 0.392 | **0.11** | **0.05** | ours-under |
| 16 | 3.683 | 7.777 | 0.359 | **0.10** | **0.05** | ours-under |
| 256 | 3.775 | 7.716 | 0.348 | **0.09** | **0.05** | ours-under |

### Startup row (1 MiB, d = 4)

| dir | 7z ms | lzma ms | ours ms | ours/7z | ours/lzma | verdict |
|---|---:|---:|---:|---:|---:|---|
| dec | 0.596 | 1.004 | 0.189 | **0.32** | **0.19** | ours-under |
| enc | 0.451 | 0.964 | 0.038 | **0.08** | **0.04** | ours-under |

(The v0.0.1 column of the bench table sits flat at ~19.5 ms for 8 MiB in
this grid — this harness allocates for that arm; the landed F50 receipt
measured 843 MB/s for it with its own harness. Both readings place the
pre-F50 code ~20x behind the shipped one on the decode direction.)

## 4) Where the margins come from (code level)

* **7-Zip / liblzma decode** are store→load-forward serial chains: one
  restored byte waits on the previous restored byte of its channel, ~every
  byte (7z `*data + state[i++]`; lzma `history[(distance + pos) & 0xFF]`).
  gcc at `-O2` does not break the chain: the d=1 rows pay it per byte
  (16.7/19.8 ms), the d>=4 rows amortise it over 4 independent channels
  (4.4/8.1 ms) and then sit at their memcpy-ish floor. No `tbl`-style
  lane shift exists in either tree; 7-Zip's own unrolls are commented out.
  Our NEON prefix scan turns the per-byte chain into a per-16-byte group
  (≤4 tbl+add steps in-register, then one tbl+add carry), and the block
  path is a dependency-free zip.
* **Encode** is dependency-free in both competitors too, but upstream rows
  walk a state buffer (7z's `temp[256]`, lzma's history ring): 3.7 and
  7.8 ms. Ours is a straight `data[i] - data[i-d]` zip that LLVM
  vectorises to memory-limited (~23 GB/s → 0.35 ms on this buffer).
* The **closest row** in the whole grid (d=8 scan, ours/7z = 0.37) is
  2.7x headroom; it is the NEON scan's 3-step `tbl` tier.

## 5) Landed fix / NO-GO ledger

No grid row has any competitor even tied with ours, so no lever list was
needed **against the competitors**. The one real slow row this branch
inherited was ours-vs-history: the v0.0.1 per-byte decode (0.44 GB/s in
this grid's harness) against the competitors — the standing-rule fix is
**landed in this branch** (F50 port: in-place decode, NEON prefix scan,
block adds, zip encode) and pinned by the byte-identity gates above;
`decode_in_place` is additive and `encode`/`decode` signatures are
unchanged, so the API surface stays put.

Levers we considered for further headroom and why they are NO-GO here:

| lever | verdict |
|---|---|
| wider (32-byte) prefix-scan groups (`u8x32`, two tbl lanes/carry) | NO-GO this box: the aarch64 carry table and the extra interleave double the register pressure for a pass already ~0.26–0.37x of the best C; the win shows only on wl-2-334+ class cores and we cannot verify there |
| x86_64 SSSE3 port of the same scan (`pshufb` out-of-range→0, same as `tbl`) | deferred, not rejected: needs an x86 box to verify; the scalar in-place path is already 0.33–0.37x of 7-Zip's C here |
| unrolled decode inside the NEON loop (2 vectors per iteration) | NO-GO: the filter is memory-bound at d>=16 and the serial `tbl`+`add` carry is 2 instructions/16 B; the earlier sweep showed no gain at width 16 |

## 6) Gates

* `cargo test` — 8 unit + pinned digests + doc test, both feature configs.
* `cargo test --release --features ffi-anchor --test ffi_oracle` —
  byte identity vs both C oracles.
* `cargo clippy --all-targets -- -D warnings` and the same with
  `--features ffi-anchor` — clean.
* `cargo fmt --check` — clean.
* Production path untouched by C: `ffi-anchor` is the only consumer of
  `external/`, and it is a dev/bench feature only.
