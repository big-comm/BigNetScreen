// The release metadata of the vendored 0.15.3 (crates.io, 2026-06-30), fixed
// instead of gst-plugin-version-helper: outside a git checkout of its own the
// helper dated the plugin by Cargo.toml's mtime, so two builds of one source
// differed, and it pulled in the unmaintained chrono (RUSTSEC-2026-0543).
fn main() {
    // allow-noisy-log: cargo build-script instructions, not log output.
    println!("cargo::rustc-env=COMMIT_ID=RELEASE");
    println!("cargo::rustc-env=BUILD_REL_DATE=2026-06-30");
}
