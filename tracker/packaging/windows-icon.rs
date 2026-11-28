use std::env;
use std::path::PathBuf;

fn main() {
    const ICON: &str = "../../packaging/parallax-icon.res";
    println!("cargo:rerun-if-changed={ICON}");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc")
    {
        // Windows MSVC links the generated icon resource directly; no resource compiler is needed at build time.
        let path =
            PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("package directory")).join(ICON);
        println!("cargo:rustc-link-arg-bins={}", path.display());
    }
}
