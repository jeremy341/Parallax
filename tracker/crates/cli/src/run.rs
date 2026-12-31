//! `parallax run -- <command>`: runs it as it would run alone (same stdio, signals and exit code), then tells parallaxd
//! what kind it was, how it ended and how long it took. The command line, its arguments and its output go nowhere.

use std::ffi::OsString;
use std::process::{Command, ExitStatus};
use std::time::Instant;

use anyhow::{bail, Result};
use parallax_core::event::{Exit, Tool};
use serde_json::json;

/// Runs the command and leaves with its exit code. Returns only when it could not be started.
pub fn run(args: Vec<OsString>) -> Result<std::convert::Infallible> {
    let args = if args.first().is_some_and(|a| a == "--") { &args[1..] } else { &args[..] };
    let Some((program, rest)) = args.split_first() else {
        bail!("usage: parallax run [--] <command> [args...]");
    };
    let words: Vec<String> = args.iter().map(|a| a.to_string_lossy().into_owned()).collect();
    let tool = classify(&words);
    let started = Instant::now();
    let mut child = match Command::new(resolve(program)).args(rest).spawn() {
        Ok(child) => child,
        Err(e) => {
            eprintln!("parallax: cannot run {}: {e}", program.to_string_lossy());
            std::process::exit(if e.kind() == std::io::ErrorKind::NotFound { 127 } else { 126 });
        }
    };
    signals::leave_to(child.id());
    let status = child.wait()?;
    report(tool, ended(status), started.elapsed().as_secs());
    finish(status)
}

fn report(tool: Tool, exit: Exit, seconds: u64) {
    let Ok(folder) = std::env::current_dir() else { return };
    // Whether parallaxd is there or not changes nothing about the run.
    let _ = crate::local_api::evidence(&json!({ "event": "run", "folder": folder, "tool": tool, "exit": exit, "seconds": u32::try_from(seconds).unwrap_or(u32::MAX) }));
}

#[cfg(unix)]
fn ended(status: ExitStatus) -> Exit {
    use std::os::unix::process::ExitStatusExt;
    match status.signal() {
        Some(_) => Exit::Stopped,
        None if status.success() => Exit::Ok,
        None => Exit::Failed,
    }
}

#[cfg(not(unix))]
fn ended(status: ExitStatus) -> Exit {
    // STATUS_CONTROL_C_EXIT.
    match status.code() {
        Some(0) => Exit::Ok,
        Some(code) if code as u32 == 0xC000_013A => Exit::Stopped,
        _ => Exit::Failed,
    }
}

fn finish(status: ExitStatus) -> ! {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        // Ends the way the command did, so a shell sees the signal and not just a number.
        if let Some(signal) = status.signal() {
            unsafe {
                libc::signal(signal, libc::SIG_DFL);
                libc::raise(signal);
            }
            std::process::exit(128 + signal);
        }
    }
    std::process::exit(status.code().unwrap_or(1))
}

/// While the command runs, signals are its to act on: Ctrl-C reaches it from the terminal or console anyway, and one
/// sent to this process alone is passed to it.
#[cfg(unix)]
mod signals {
    use std::sync::atomic::{AtomicI32, Ordering};

    static CHILD: AtomicI32 = AtomicI32::new(0);

    extern "C" fn pass_on(signal: libc::c_int) {
        let child = CHILD.load(Ordering::Relaxed);
        if child > 0 {
            unsafe { libc::kill(child, signal) };
        }
    }

    pub fn leave_to(child: u32) {
        CHILD.store(child as i32, Ordering::Relaxed);
        let pass_on = pass_on as extern "C" fn(libc::c_int) as libc::sighandler_t;
        unsafe {
            libc::signal(libc::SIGINT, libc::SIG_IGN);
            libc::signal(libc::SIGQUIT, libc::SIG_IGN);
            libc::signal(libc::SIGTERM, pass_on);
            libc::signal(libc::SIGHUP, pass_on);
        }
    }
}

#[cfg(windows)]
mod signals {
    use windows_sys::Win32::System::Console::{SetConsoleCtrlHandler, CTRL_BREAK_EVENT, CTRL_C_EVENT};

    unsafe extern "system" fn ignore_interrupts(event: u32) -> i32 {
        i32::from(event == CTRL_C_EVENT || event == CTRL_BREAK_EVENT)
    }

    pub fn leave_to(_child: u32) {
        unsafe { SetConsoleCtrlHandler(Some(ignore_interrupts), 1) };
    }
}

#[cfg(unix)]
fn resolve(program: &std::ffi::OsStr) -> std::path::PathBuf {
    program.into()
}

/// The file a Windows shell would run for `program`: `npm` is `npm.cmd`, which `Command` alone does not find.
#[cfg(windows)]
fn resolve(program: &std::ffi::OsStr) -> std::path::PathBuf {
    use std::path::{Path, PathBuf};
    let path = Path::new(program);
    let endings = std::env::var("PATHEXT").unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".into());
    let found = |base: PathBuf| {
        if base.extension().is_some() && base.is_file() {
            return Some(base);
        }
        endings.split(';').filter(|e| !e.is_empty()).find_map(|ending| {
            let mut name = base.clone().into_os_string();
            name.push(ending);
            Some(PathBuf::from(name)).filter(|p| p.is_file())
        })
    };
    let has_folder = path.parent().is_some_and(|p| !p.as_os_str().is_empty());
    let resolved = if has_folder {
        found(path.to_path_buf())
    } else {
        std::env::var_os("PATH").and_then(|dirs| std::env::split_paths(&dirs).find_map(|dir| found(dir.join(path))))
    };
    resolved.unwrap_or_else(|| path.to_path_buf())
}

/// What a command is for, by the tools listed here. Anything else is `Other`.
fn classify(words: &[String]) -> Tool {
    let Some(first) = words.first() else { return Tool::Other };
    let base = first.rsplit(['/', '\\']).next().unwrap_or(first).to_lowercase();
    let name = [".exe", ".cmd", ".bat", ".ps1", ".sh"].iter().find_map(|e| base.strip_suffix(e)).unwrap_or(&base);
    let rest = &words[1..];
    let has = |wanted: &[&str]| rest.iter().any(|a| wanted.contains(&a.as_str()));
    // The first word that is not a flag or a toolchain, and what follows it.
    let at = rest.iter().position(|a| !a.starts_with('-') && !a.starts_with('+'));
    let sub = at.map_or("", |i| rest[i].as_str());
    let after = at.map_or(&[][..], |i| &rest[i + 1..]);
    let named = |script: &str| {
        let is = |kind: &str| script == kind || script.strip_prefix(kind).is_some_and(|s| s.starts_with([':', '-']));
        if is("test") {
            Tool::Test
        } else if is("build") || is("compile") || is("typecheck") {
            Tool::Build
        } else if is("lint") {
            Tool::Lint
        } else {
            Tool::Other
        }
    };
    match name {
        "pytest" | "jest" | "vitest" | "mocha" | "ava" | "rspec" | "phpunit" | "ctest" | "tox" | "nox" => Tool::Test,
        "tsc" | "webpack" | "rollup" | "esbuild" | "ninja" | "msbuild" => Tool::Build,
        "eslint" | "flake8" | "pylint" | "mypy" | "pyright" | "golangci-lint" | "stylelint" | "rubocop" | "shellcheck" => Tool::Lint,
        "ruff" if sub == "check" || has(&["--check"]) => Tool::Lint,
        "prettier" if has(&["--check", "-c", "--list-different", "-l"]) => Tool::Lint,
        "biome" if sub == "lint" || sub == "check" || sub == "ci" => Tool::Lint,
        "cargo" => match sub {
            "test" | "t" | "nextest" => Tool::Test,
            "build" | "b" | "check" | "c" => Tool::Build,
            "clippy" => Tool::Lint,
            "fmt" if has(&["--check"]) => Tool::Lint,
            _ => Tool::Other,
        },
        "go" => match sub {
            "test" => Tool::Test,
            "build" | "install" => Tool::Build,
            "vet" => Tool::Lint,
            _ => Tool::Other,
        },
        "npm" | "pnpm" | "yarn" | "bun" => match sub {
            "run" | "run-script" => after.iter().find(|a| !a.starts_with('-')).map_or(Tool::Other, |s| named(s)),
            "exec" | "dlx" | "x" => classify(after),
            "t" | "tst" => Tool::Test,
            other => named(other),
        },
        "npx" | "bunx" => at.map_or(Tool::Other, |i| classify(&rest[i..])),
        "poetry" | "uv" | "pipenv" | "bundle" | "rye" if sub == "run" || sub == "exec" => classify(after),
        "python" | "python3" | "py" => match rest.iter().position(|a| a == "-m") {
            Some(i) => classify(&rest[i + 1..]),
            None => Tool::Other,
        },
        "unittest" => Tool::Test,
        "make" | "just" | "task" => match sub {
            "" | "all" => Tool::Build,
            "check" => Tool::Test,
            other => named(other),
        },
        "cmake" if has(&["--build"]) => Tool::Build,
        "vite" | "next" | "astro" | "nuxt" if sub == "build" => Tool::Build,
        "next" if sub == "lint" => Tool::Lint,
        "dotnet" | "swift" | "zig" | "deno" | "mix" | "rails" => match sub {
            "test" => Tool::Test,
            "build" | "compile" => Tool::Build,
            "lint" => Tool::Lint,
            _ => Tool::Other,
        },
        "mvn" | "mvnw" | "gradle" | "gradlew" => {
            let goal = |wanted: &[&str]| rest.iter().any(|a| !a.starts_with('-') && wanted.contains(&a.rsplit(':').next().unwrap_or(a)));
            if goal(&["test", "check", "verify"]) {
                Tool::Test
            } else if goal(&["compile", "package", "assemble", "build", "install"]) {
                Tool::Build
            } else {
                Tool::Other
            }
        }
        _ => Tool::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_are_told_apart_by_known_tools_only() {
        let kind = |line: &str| classify(&line.split(' ').map(String::from).collect::<Vec<_>>());
        for line in ["pytest -q", "cargo test -p x", "cargo +nightly nextest run", "npm test", "pnpm run test:unit", "npx vitest run", "go test ./...",
            "python -m pytest", "uv run pytest", "C:\\tools\\jest.cmd", "make check", "./gradlew :app:test", "bun x jest"] {
            assert_eq!(kind(line), Tool::Test, "{line}");
        }
        for line in ["cargo build --release", "cargo check", "npm run build", "tsc -p .", "make", "cmake --build out", "next build", "mvn -q package", "go build"] {
            assert_eq!(kind(line), Tool::Build, "{line}");
        }
        for line in ["cargo clippy", "cargo fmt --check", "npm run lint", "eslint .", "ruff check", "prettier --check .", "go vet ./...", "python -m mypy x"] {
            assert_eq!(kind(line), Tool::Lint, "{line}");
        }
        for line in ["cargo run", "npm install", "git push", "python manage.py", "prettier --write .", "cargo fmt", "node test.js", "latest-test-thing"] {
            assert_eq!(kind(line), Tool::Other, "{line}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn a_name_without_an_ending_finds_the_batch_file_a_shell_would_run() {
        assert!(resolve("cmd".as_ref()).to_string_lossy().to_lowercase().ends_with("cmd.exe"));
        assert_eq!(resolve("no-such-program-here".as_ref()), std::path::PathBuf::from("no-such-program-here"));
    }
}
