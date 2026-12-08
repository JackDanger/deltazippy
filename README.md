# deltazippy

Pure-Rust Delta filter for 7z archives, part of the
[7zippy](https://github.com/JackDanger/7zippy) umbrella of pure-Rust compression codecs.

The Delta filter is a simple byte-differencing pre-conditioner. It improves compression
of data with regularly-spaced channels (e.g. multi-channel audio or interleaved sample data)
by replacing each byte with the difference from the byte `distance` positions earlier.

See [STATUS.md](./STATUS.md) for the current implementation state.

## Usage

```rust
// Encode (forward transform: convert to differences)
let data = b"Hello, Delta filter!";
let encoded = deltazippy::encode(data, 1);

// Decode (inverse transform: reconstruct original)
let decoded = deltazippy::decode(&encoded, 1);
assert_eq!(decoded.as_slice(), data);
```

## API

| Function | Description |
|----------|-------------|
| `deltazippy::encode(data, distance)` | Apply delta encoding with given distance (1–256) |
| `deltazippy::decode(data, distance)` | Apply delta decoding with given distance (1–256) |
| `deltazippy::decode_in_place(data, distance)` | In-place decode on a buffer the caller already owns |

Distance 1 decodes through a NEON prefix scan on aarch64 (16 bytes per step,
in place, all-mod-256); distances 2..=16 scan in-register the same way;
distances >= 17 decode as independent block adds that LLVM vectorises; encode
is a dependency-free zip. Byte-identity with the v0.0.1 per-byte reference is
pinned by `tests/fixtures.rs` (digests) and an exhaustive d=0..=258 reference
test in the crate's unit tests.

## Build & Test

```sh
cargo build
cargo test
cargo bench --no-run   # verify bench targets compile
```

### Confidence audit (bench-only C oracles)

`external/` vendors the two strongest known delta implementations (7-Zip
26.06 `C/Delta.c`, liblzma's delta filter) as shallow git submodules:

```sh
git submodule update --init --depth 1 external/7zip external/xz
cargo test  --release --features ffi-anchor --test ffi_oracle   # byte identity: ours == 7z == lzma
cargo bench --features ffi-anchor --bench delta_grid            # the grid (see study/)
```

The feature only compiles the C oracle for benches/tests; the library's
production path stays pure Rust.
