// The release metadata of the vendored 0.15.3, as gst-plugin-version-helper
// gives it outside git, fixed here (see PATCHES.md).
fn main() {
    println!("cargo::rustc-env=COMMIT_ID=RELEASE");
    println!("cargo::rustc-env=BUILD_REL_DATE=2026-06-30");
}
