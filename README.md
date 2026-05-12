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

## Build & Test

```sh
cargo build
cargo test
cargo bench --no-run   # verify bench targets compile
```
