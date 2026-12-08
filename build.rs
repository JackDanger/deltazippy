//! Build script for lazippy.
//!
//! Idempotently installs git hooks from scripts/ into .git/hooks/ on every
//! `cargo build`. The hooks enforce formatting and prevent direct pushes to main.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=scripts/pre-commit");
    println!("cargo:rerun-if-changed=scripts/pre-push");
    install_git_hooks();
    #[cfg(feature = "ffi-anchor")]
    ffi_anchor::build();
}

/// `--features ffi-anchor`: compile the two competitor delta filters (the
/// vendored `external/` submodules) as the bench/test oracle. Never part of
/// the production crate: without the feature `cc` is not even a build
/// dependency and the library stays pure Rust.
#[cfg(feature = "ffi-anchor")]
mod ffi_anchor {
    use std::path::Path;

    pub fn build() {
        let z7_dir = Path::new("external/7zip/C");
        let xz_dir = Path::new("external/xz/src/liblzma");
        if !z7_dir.join("Delta.c").exists() || !xz_dir.join("delta").exists() {
            panic!(
                "ffi-anchor needs the competitor sources: \
                 git submodule update --init --depth 1 external/7zip external/xz"
            );
        }
        println!("cargo:rerun-if-changed=benches/ffi");

        // 7-Zip 26.06 `C/Delta.c`: `Delta_Encode`/`Delta_Decode` are plain
        // in-place loops over a 256-byte state buffer (the d=1..4 unrolled
        // variants in Delta_Decode are commented out upstream). `-O2` is what
        // upstream's `CPP/7zip/7zip_gcc.mak` uses.
        let mut z7 = cc::Build::new();
        z7.include(z7_dir)
            .file(z7_dir.join("Delta.c"))
            .opt_level(2)
            .define("NDEBUG", None)
            .warnings(false)
            .compile("deltazippy_7zip_delta");

        // xz (liblzma) `delta/delta_decoder.c` + `delta_encoder.c`: their
        // `decode_buffer` / `copy_and_encode` / `encode_in_place` loops
        // included verbatim by `benches/ffi/lzma_delta.c` (the filter-chain
        // init glue is stubbed there; the loops are the vendored source).
        // `SIZEOF_SIZE_T`/`HAVE_STDBOOL_H` are what liblzma's CMake sets in
        // config.h; `-O2` is its release default.
        let mut xz = cc::Build::new();
        xz.include(xz_dir.join("api"))
            .include(xz_dir.join("common"))
            .include(xz_dir.join("check"))
            .include(xz_dir.parent().unwrap().join("common"))
            .include(xz_dir.join("delta"))
            .file("benches/ffi/lzma_delta.c")
            .opt_level(2)
            .define("NDEBUG", None)
            .define("SIZEOF_SIZE_T", "8")
            .define("HAVE_STDBOOL_H", None)
            .warnings(false)
            .compile("deltazippy_lzma_delta");
    }
}

fn install_git_hooks() {
    let git = std::path::Path::new(".git");
    if !git.is_dir() {
        return; // missing or a file (git worktree)
    }
    install_hook("scripts/pre-commit", ".git/hooks/pre-commit");
    install_hook("scripts/pre-push", ".git/hooks/pre-push");
}

fn install_hook(src: &str, dst: &str) {
    let src = std::path::Path::new(src);
    let dst = std::path::Path::new(dst);

    if !src.exists() {
        return;
    }

    let needs_update = !dst.exists() || {
        let src_mtime = src.metadata().and_then(|m| m.modified()).ok();
        let dst_mtime = dst.metadata().and_then(|m| m.modified()).ok();
        src_mtime > dst_mtime
    };

    if needs_update {
        let content = std::fs::read(src).unwrap_or_else(|_| panic!("read {}", src.display()));
        std::fs::write(dst, &content).unwrap_or_else(|_| panic!("write {}", dst.display()));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(dst, std::fs::Permissions::from_mode(0o755))
                .unwrap_or_else(|_| panic!("chmod +x {}", dst.display()));
        }
    }
}
