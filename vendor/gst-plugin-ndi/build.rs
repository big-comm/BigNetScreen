// The release metadata of the vendored 0.15.3, the values
// gst-plugin-version-helper gives a build outside git (Cargo.toml's
// `package.metadata.gstreamer.release_date`). Inside a BigNetScreen checkout
// the helper ran `git log` and stamped the plugin with BigNetScreen's own
// commit, so the version string changed with every commit and edit; it also
// pulled in the unmaintained chrono (RUSTSEC-2026-0543).
fn main() {
    // allow-noisy-log: cargo build-script instructions, not log output.
    println!("cargo::rustc-env=COMMIT_ID=RELEASE");
    println!("cargo::rustc-env=BUILD_REL_DATE=2026-06-30");
}
