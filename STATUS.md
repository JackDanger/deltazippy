# deltazippy STATUS

**Current focus:** Phase 1 complete (pure-Rust native implementation). Phase 2: SIMD optimization if warranted.

| Piece | Status |
|---|---|
| encode (distance 1) | ✅ |
| encode (distance 2–256) | ✅ |
| decode (distance 1) | ✅ |
| decode (distance 2–256) | ✅ |
| unit tests | ✅ |
| oracle (round-trip vs 7zz) | ⬜ |
| SIMD optimization (Phase 2) | ⬜ |
| bench | ⬜ |
| fuzz | ⬜ |

**Implementation:** Native pure-Rust (~10 lines each). No wrapper needed — the delta filter is trivially simple.

Symbols: ⬜ not started, 🟡 in progress, ✅ done, ❌ blocked.
