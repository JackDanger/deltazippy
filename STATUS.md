# deltazippy STATUS

**Current focus:** Phase 2 done on this branch (`perf/native-delta`): the
standing-rule NEON in-place state (F50) landed here with its byte-identity
gates, and the confidence audit against 7-Zip 26.06 / liblzma is receipted in
`study/confidence-audit-deltazippy.md`. Production path stays pure Rust.

| Piece | Status |
|---|---|
| encode (distance 1) | ✅ |
| encode (distance 2–256) | ✅ (dependency-free zip, auto-vectorised) |
| decode (distance 1) | ✅ (NEON prefix scan, aarch64) |
| decode (distance 2–256) | ✅ (NEON scan d≤16 / block adds d≥17) |
| `decode_in_place` | ✅ |
| unit tests + exhaustive d=0..=258 reference | ✅ |
| pinned v0.0.1 digests | ✅ (`tests/fixtures.rs`) |
| oracle (byte identity vs 7zz + liblzma C) | ✅ (`tests/ffi_oracle.rs`, `--features ffi-anchor`) |
| competitor vendor (external/7zip, external/xz) | ✅ depth-1 submodules |
| bench grid vs competitors | ✅ (`benches/delta_grid.rs`) |
| confidence receipt | ✅ (`study/confidence-audit-deltazippy.md`) |
| fuzz | ⬜ |

Symbols: ⬜ not started, 🟡 in progress, ✅ done, ❌ blocked.
