use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};
use parallax_core::account as saved;
use parallax_core::{paths, update};

use crate::account;

const INSTALL_USAGE: &str = "usage: parallax install [--no-login] [--keep-wakatime] [--server URL]";
const UNINSTALL_USAGE: &str = "usage: parallax uninstall [--purge]";

pub fn exe(name: &str) -> String {
    if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    }
}

fn command(program: &str, args: &[&str]) -> Command {
    let mut cmd = Command::new(program);
    cmd.args(args).stdin(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd
}

fn run(program: &str, args: &[&str]) -> bool {
    command(program, args)
        .stdout(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

pub fn output(program: &str, args: &[&str]) -> Option<String> {
    let out = command(program, args).output().ok()?;
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn same_file(a: &Path, b: &Path) -> bool {
    matches!((fs::canonicalize(a), fs::canonicalize(b)), (Ok(a), Ok(b)) if a == b)
}

fn random_hex() -> Result<String> {
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).map_err(|e| anyhow::anyhow!("random: {e}"))?;
    Ok(b.iter().map(|x| format!("{x:02x}")).collect())
}

fn private_staging_dir(parent: &Path) -> Result<PathBuf> {
    for _ in 0..20 {
        let dir = parent.join(format!(".parallax-place-{}", random_hex()?));
        let mut opts = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            opts.mode(0o700);
        }
        #[cfg(not(unix))]
        let _ = &mut opts;
        match opts.create(&dir) {
            Ok(()) => return Ok(dir),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e).with_context(|| format!("creating {}", dir.display())),
        }
    }
    bail!(
        "could not create a staging directory in {}",
        parent.display()
    )
}

fn place(from: &Path, to: &Path) -> Result<()> {
    if same_file(from, to) {
        return Ok(());
    }
    let parent = to.parent().context("bad target path")?;
    let staging = private_staging_dir(parent)?;
    let result = (|| -> Result<()> {
        let tmp = staging.join(random_hex()?);
        let mut src =
            fs::File::open(from).with_context(|| format!("opening {}", from.display()))?;
        let mut dst = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)
            .with_context(|| format!("creating {}", tmp.display()))?;
        std::io::copy(&mut src, &mut dst).with_context(|| format!("copying {}", from.display()))?;
        dst.sync_all().ok();
        drop(dst);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&tmp, fs::Permissions::from_mode(0o755))?;
        }
        replace_staged(&tmp, to)
    })();
    let _ = fs::remove_dir_all(&staging);
    result
}

fn replace_staged(tmp: &Path, to: &Path) -> Result<()> {
    replace_staged_with(tmp, to, Duration::from_millis(200), |from, target| {
        fs::rename(from, target)
    })
}

fn replace_staged_with(
    tmp: &Path,
    to: &Path,
    retry_wait: Duration,
    mut rename: impl FnMut(&Path, &Path) -> std::io::Result<()>,
) -> Result<()> {
    let old = to.with_extension("old");
    let mut backup = false;
    let mut last = None;
    for attempt in 0..10 {
        match rename(tmp, to) {
            Ok(()) => return Ok(()),
            Err(e) => {
                if !backup && fs::symlink_metadata(to).is_ok() {
                    let _ = fs::remove_file(&old);
                    // Keep the first backup across retries; deleting it again could lose the only working copy.
                    backup = rename(to, &old).is_ok();
                }
                last = Some(e);
                if attempt < 9 {
                    thread::sleep(retry_wait);
                }
            }
        }
    }
    if backup {
        rename(&old, to)
            .with_context(|| format!("restoring {} after install failed", to.display()))?;
    }
    Err(last.expect("the retry loop always attempts a rename"))
        .with_context(|| format!("writing {}", to.display()))
}

fn remove(path: &Path) -> bool {
    for _ in 0..10 {
        match fs::remove_file(path) {
            Ok(()) => return true,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return true,
            Err(_) => thread::sleep(Duration::from_millis(200)),
        }
    }
    false
}

pub fn install_dir() -> Result<PathBuf> {
    paths::install_dir().context("cannot find your home folder")
}

pub fn daemon_running() -> bool {
    let Ok(file) = fs::OpenOptions::new()
        .write(true)
        .open(paths::data_dir().join("parallaxd.lock"))
    else {
        return false;
    };
    matches!(file.try_lock(), Err(fs::TryLockError::WouldBlock))
}

pub fn daemon_pid() -> Option<u32> {
    if !daemon_running() {
        return None;
    }
    fs::read_to_string(paths::data_dir().join("parallaxd.pid"))
        .ok()?
        .trim()
        .parse()
        .ok()
}

fn terminate(pid: u32) {
    let pid = pid.to_string();
    if cfg!(windows) {
        run("taskkill", &["/PID", &pid, "/F"]);
    } else {
        run("kill", &["-TERM", &pid]);
    }
}

#[cfg_attr(windows, allow(dead_code))]
fn stop_running() {
    if let Some(pid) = daemon_pid() {
        terminate(pid);
        let deadline = Instant::now() + Duration::from_secs(5);
        while daemon_running() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(200));
        }
    }
}

fn start(daemon: &Path, args: &[&str]) -> Result<()> {
    let mut cmd = Command::new(daemon);
    cmd.args(args).stdin(Stdio::null()).stdout(Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        let log = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(paths::data_dir().join("parallaxd.log"));
        cmd.process_group(0)
            .stderr(log.map(Stdio::from).unwrap_or_else(|_| Stdio::null()));
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.stderr(Stdio::null())
            .creation_flags(DETACHED_PROCESS | NEW_PROCESS_GROUP | CREATE_NO_WINDOW);
    }
    cmd.spawn()
        .with_context(|| format!("starting {}", daemon.display()))?;
    Ok(())
}

/// The new one waits for the old one's lock before it starts tracking.
fn replace(daemon: &Path, pid: u32) -> Result<&'static str> {
    start(daemon, &["--replace", &pid.to_string()])?;
    terminate(pid);
    Ok("started the new version")
}

mod platform;
#[cfg(test)]
use platform::gen;
pub use platform::{autostart, refresh_entry, restart};
use platform::{desktop_integration, onpath, os, remove_desktop_integration};

pub fn install(args: &[String]) -> Result<()> {
    let mut sign_in = true;
    let mut editor_heartbeats = true;
    let mut server = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--no-login" => sign_in = false,
            "--keep-wakatime" => editor_heartbeats = false,
            "--server" => {
                server = Some(crate::account::validate_server(
                    it.next().context("--server needs a value")?,
                )?)
            }
            s if s.starts_with("--server=") => {
                server = Some(crate::account::validate_server(&s["--server=".len()..])?)
            }
            other => bail!("unknown option {other:?}\n{INSTALL_USAGE}"),
        }
    }
    let me = std::env::current_exe().context("finding the parallax program")?;
    let daemon_src = me.with_file_name(exe("parallaxd"));
    if !daemon_src.is_file() {
        bail!(
            "parallaxd was not found next to parallax ({}), download both files again",
            daemon_src.display()
        );
    }
    let dir = install_dir()?;

    println!("Installing Parallax...");
    os::stop();
    fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
    place(&me, &dir.join(exe("parallax")))?;
    let daemon = dir.join(exe("parallaxd"));
    place(&daemon_src, &daemon)?;
    os::enable(&daemon)?;
    desktop_integration();
    println!("Parallax is running now and will start by itself when you log in.");
    match onpath::add(&dir) {
        Ok(Some(line)) => println!("{line}"),
        Ok(None) => {}
        Err(e) => println!(
            "Could not add Parallax to your PATH ({e:#}), so run it as {}.",
            dir.join(exe("parallax")).display()
        ),
    }
    #[cfg(windows)]
    crate::pwsh::add_all();

    if editor_heartbeats {
        match crate::wakatime::take() {
            Ok(_) => crate::editors::add_missing(),
            Err(e) => println!("Could not connect WakaTime editor heartbeats ({e:#}). Run parallax wakatime on to try again."),
        }
    }

    if let Some(a) = saved::load(&paths::data_dir()) {
        println!("Already signed in as {}.", a.username);
    } else {
        let parallax = dir.join(exe("parallax"));
        if sign_in {
            let args = server
                .map(|url| vec!["--server".to_string(), url])
                .unwrap_or_default();
            match account::login(&args) {
                Ok(()) => println!("All set, Parallax is tracking in the background."),
                Err(e) => println!(
                    "Could not finish signing in ({e:#}).\nRun {} login to try again.",
                    parallax.display()
                ),
            }
        } else {
            println!(
                "Run {} login when you are ready to connect your account.",
                parallax.display()
            );
        }
    }
    Ok(())
}

/// Where the desktop app keeps its screen recordings: its local app data, under its own identifier.
fn desktop_recordings() -> Option<PathBuf> {
    Some(dirs::data_local_dir()?.join("app.parallax.desktop").join("recordings"))
}

/// Deletes a folder and what is in it, and says whether there was one. A link in its place is never
/// followed: what it points to was not put there by Parallax, so it is left for its owner to delete.
fn purge_folder(dir: &Path) -> Result<bool> {
    let meta = match fs::symlink_metadata(dir) {
        Ok(meta) => meta,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => bail!("could not delete {}: {e}", dir.display()),
    };
    if meta.file_type().is_symlink() {
        bail!("did not delete {}: it is a link to another folder, so delete what it points to yourself", dir.display());
    }
    // Links inside are removed as links.
    fs::remove_dir_all(dir).with_context(|| format!("could not delete {}", dir.display()))?;
    Ok(true)
}

/// `PARALLAX_DIR` can name any folder. One that holds the home folder, or is only relative to here, is never emptied.
fn safe_to_purge(data: &Path, home: Option<&Path>) -> bool {
    data.is_absolute() && data.parent().is_some() && !home.is_some_and(|home| home.starts_with(data))
}

pub fn uninstall(args: &[String]) -> Result<()> {
    let mut purge = false;
    for a in args {
        match a.as_str() {
            "--purge" => purge = true,
            other => bail!("unknown option {other:?}\n{UNINSTALL_USAGE}"),
        }
    }
    let dir = install_dir()?;
    let data = paths::data_dir();
    if let Some(acct) = saved::load(&data) {
        parallax_core::pairing::give_up(&acct);
    }
    // So the restart task does not bring it back while it is being removed.
    let _ = fs::write(paths::quit_marker(&data), "");
    os::stop();
    os::disable()?;
    remove_desktop_integration();
    if let Err(e) = onpath::remove(&dir) {
        println!("Could not take Parallax off your PATH ({e:#}).");
    }
    crate::editors::remove_added();
    parallax_core::sources::amp::remove_plugin();
    match crate::wakatime::release() {
        Ok(Some(line)) => println!("{line}"),
        Ok(None) => {}
        Err(e) => println!("Could not put back your WakaTime settings ({e:#})."),
    }
    let _ = saved::remove(&data);
    for name in ["wakatime.json", "wakatime-parked.json", "wakatime.lock"] {
        let _ = fs::remove_file(data.join(name));
    }
    let _ = fs::remove_dir_all(data.join("relay"));
    if let Ok(Some(_lock)) = update::lock(&data) {
        update::cleanup(&dir);
    }
    let mut busy = Vec::new();
    for name in ["parallax", "parallaxd"] {
        let path = dir.join(exe(name));
        if !remove(&path) {
            busy.push(path);
        }
    }
    if busy.is_empty() {
        let _ = fs::remove_dir(&dir);
    } else {
        os::remove_later(&busy, &dir)?;
    }
    println!("Parallax was removed and will no longer start when you log in.");
    if purge {
        // Both are tried, so that trouble with one does not leave the other behind.
        let recordings = desktop_recordings().map(|dir| (purge_folder(&dir), dir));
        match &recordings {
            Some((Ok(true), dir)) => println!("Deleted your screen recordings in {}.", dir.display()),
            Some((Err(e), _)) => println!("{e:#}. Close the Parallax app and delete the folder yourself."),
            _ => {}
        }
        if !safe_to_purge(&data, dirs::home_dir().as_deref()) {
            bail!("did not delete {}: PARALLAX_DIR names a folder that holds more than tracked data", data.display());
        }
        if purge_folder(&data)? {
            println!("Deleted your tracked data in {}.", data.display());
        }
        if recordings.is_some_and(|(result, _)| result.is_err()) {
            bail!("your screen recordings were not all deleted");
        }
    } else {
        println!(
            "Your tracked data stays in {}. Run with --purge to delete it and your screen recordings.",
            data.display()
        );
    }
    Ok(())
}

#[cfg(test)]
#[path = "install/tests.rs"]
mod tests;
