//! `checks` lists the checks, `checks NAME` runs one. See `../checks.rs`.

fn main() {
    #[cfg(target_os = "linux")]
    linux_recorder_checks::checks::main();
}
