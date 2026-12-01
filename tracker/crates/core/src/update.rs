
use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{bail, ensure, Context, Result};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use ed25519_dalek::{Signature, Signer};
pub use ed25519_dalek::{SigningKey, VerifyingKey};
use semver::Version;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{account, paths};

/// Release verification keys are supplied by the distributor at compile time.
/// An unset value disables update checks; never inherit a key from the upstream project.
pub const RELEASE_PUBKEY: Option<&str> = option_env!("PARALLAX_RELEASE_PUBKEY");

pub const TARGETS: &[&str] = &["windows-x86_64", "macos-aarch64", "macos-x86_64", "linux-x86_64", "linux-aarch64"];

pub const MANIFEST: &str = "manifest.json";
pub const SIGNATURE: &str = "manifest.json.sig";
pub const SUMS: &str = "SHA256SUMS";

#[cfg(feature = "client")]
const MAX_MANIFEST: u64 = 256 * 1024;
#[cfg(feature = "client")]
const MAX_SIGNATURE: u64 = 1024;
const MAX_FILE: u64 = 512 * 1024 * 1024;
const VERSION_TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    pub version: String,
    pub published_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<String>,
    pub targets: BTreeMap<String, Target>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Target {
    pub files: BTreeMap<String, FileInfo>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FileInfo {
    pub sha256: String,
    pub size: u64,
}

impl Manifest {
    /// The exact bytes that get signed: pretty JSON (keys in a fixed order) and a final newline.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = serde_json::to_vec_pretty(self).expect("manifest serializes");
        out.push(b'\n');
        out
    }
}

pub fn target_for_triple(triple: &str) -> Option<&'static str> {
    let arch = triple.split('-').next()?;
    let os = if triple.contains("-windows") {
        "windows"
    } else if triple.contains("-apple-darwin") {
        "macos"
    } else if triple.contains("-linux") {
        "linux"
    } else {
        return None;
    };
    target_name(os, arch)
}

pub fn target_name(os: &str, arch: &str) -> Option<&'static str> {
    Some(match (os, arch) {
        ("windows", "x86_64") => "windows-x86_64",
        ("macos", "aarch64") => "macos-aarch64",
        ("macos", "x86_64") => "macos-x86_64",
        ("linux", "x86_64") => "linux-x86_64",
        ("linux", "aarch64") => "linux-aarch64",
        _ => return None,
    })
}

pub fn current_target() -> Option<&'static str> {
    target_name(std::env::consts::OS, std::env::consts::ARCH)
}

pub fn binaries(target: &str) -> [String; 2] {
    let ext = if target.starts_with("windows-") { ".exe" } else { "" };
    [format!("parallax{ext}"), format!("parallaxd{ext}")]
}

pub fn plain_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && name.len() <= 64
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
}

/// A release version: semver without build metadata (it would not survive a URL path).
pub fn release_version(s: &str) -> Result<Version> {
    let v = Version::parse(s).with_context(|| format!("{s:?} is not a valid version"))?;
    ensure!(v.build.is_empty(), "release version {s:?} must not have build metadata");
    Ok(v)
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn sums_file(files: &BTreeMap<String, FileInfo>) -> String {
    files.iter().map(|(name, f)| format!("{}  {name}\n", f.sha256)).collect()
}

fn check(m: &Manifest) -> Result<Version> {
    let version = release_version(&m.version)?;
    if let Some(exp) = &m.expires_at {
        let exp = chrono::DateTime::parse_from_rfc3339(exp)
            .with_context(|| format!("release manifest has invalid expires_at {exp:?}"))?;
        ensure!(chrono::Utc::now() < exp, "the release manifest has expired");
    }
    for (target, t) in &m.targets {
        ensure!(plain_name(target), "the manifest has a bad target name {target:?}");
        for (name, f) in &t.files {
            ensure!(plain_name(name), "the manifest has a bad file name {name:?}");
            ensure!(
                f.sha256.len() == 64 && f.sha256.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')),
                "the manifest has a bad checksum for {target}/{name}"
            );
            ensure!(f.size <= MAX_FILE, "{target}/{name} is too large");
        }
    }
    Ok(version)
}

pub fn parse_key(b64: &str) -> Result<VerifyingKey> {
    let bytes = B64.decode(b64.trim()).context("public key is not base64")?;
    let bytes: [u8; 32] = bytes.try_into().map_err(|_| anyhow::anyhow!("public key must be 32 bytes"))?;
    VerifyingKey::from_bytes(&bytes).context("not a valid ed25519 public key")
}

pub fn encode_key(key: &VerifyingKey) -> String {
    B64.encode(key.as_bytes())
}

pub fn trusted_keys() -> Result<Vec<VerifyingKey>> {
    RELEASE_PUBKEY
        .into_iter()
        .filter(|key| !key.trim().is_empty())
        .map(|key| parse_key(key).context("PARALLAX_RELEASE_PUBKEY must be a valid base64 Ed25519 public key"))
        .collect()
}

pub fn signing_key(seed_b64: &str) -> Result<SigningKey> {
    let bytes = B64.decode(seed_b64.trim()).context("signing key is not base64")?;
    let seed: [u8; 32] = bytes.try_into().map_err(|_| anyhow::anyhow!("signing key must be a 32-byte seed"))?;
    Ok(SigningKey::from_bytes(&seed))
}

pub fn sign(manifest: &[u8], key: &SigningKey) -> String {
    format!("{}\n", B64.encode(key.sign(manifest).to_bytes()))
}

#[derive(Debug, Clone)]
pub struct Release {
    pub manifest: Manifest,
    pub version: Version,
}

impl Release {
    pub fn verify(manifest: &[u8], sig: &[u8], keys: &[VerifyingKey]) -> Result<Release> {
        let text = std::str::from_utf8(sig).context("the release signature is not text")?;
        let raw = B64.decode(text.trim()).context("the release signature is not base64")?;
        let sig = Signature::from_slice(&raw).context("the release signature has the wrong length")?;
        ensure!(
            keys.iter().any(|k| k.verify_strict(manifest, &sig).is_ok()),
            "the release manifest is not signed by a trusted Parallax key"
        );
        let manifest: Manifest = serde_json::from_slice(manifest).context("the release manifest is not valid")?;
        let version = check(&manifest)?;
        Ok(Release { manifest, version })
    }

    pub fn newer_than(&self, current: &str) -> Result<Option<&Version>> {
        let current = Version::parse(current).with_context(|| format!("{current:?} is not a valid version"))?;
        Ok((self.version > current).then_some(&self.version))
    }
}

fn https_or_loopback(url: &str) -> bool {
    let Some((scheme, rest)) = url.split_once("://") else { return false };
    let authority = rest.split('/').next().unwrap_or("").split('?').next().unwrap_or("").split('#').next().unwrap_or("");
    let authority = authority.rsplit('@').next().unwrap_or("");
    let host = if let Some(bracketed) = authority.strip_prefix('[') {
        bracketed.split(']').next().unwrap_or("")
    } else {
        authority.rsplit_once(':').filter(|(_, p)| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())).map(|(h, _)| h).unwrap_or(authority)
    };
    let host = host.to_ascii_lowercase();
    match scheme {
        "https" => !host.is_empty(),
        "http" => matches!(host.as_str(), "localhost" | "127.0.0.1" | "::1"),
        _ => false,
    }
}

pub fn validate_server_url(url: &str) -> Result<String> {
    let url = url.trim_end_matches('/').to_string();
    ensure!(https_or_loopback(&url), "update server must use HTTPS (HTTP is allowed only for loopback): {url:?}");
    Ok(url)
}

pub fn server_for(data_dir: &Path) -> String {
    let raw = account::load(data_dir)
        .map(|a| a.server)
        .or_else(|| std::env::var("PARALLAX_SERVER").ok().filter(|s| !s.is_empty()))
        .unwrap_or_else(|| account::DEFAULT_SERVER.to_string());
    let raw = raw.trim_end_matches('/').to_string();
    validate_server_url(&raw).unwrap_or_else(|_| account::DEFAULT_SERVER.to_string())
}

/// Held while staging and swapping, so the daemon and the CLI never update at the same time.
pub struct UpdateLock(#[allow(dead_code)] File);

pub fn lock(data_dir: &Path) -> Result<Option<UpdateLock>> {
    fs::create_dir_all(data_dir).with_context(|| format!("creating {}", data_dir.display()))?;
    let path = data_dir.join("update.lock");
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&path)
        .with_context(|| format!("opening {}", path.display()))?;
    match file.try_lock() {
        Ok(()) => Ok(Some(UpdateLock(file))),
        Err(fs::TryLockError::WouldBlock) => Ok(None),
        Err(fs::TryLockError::Error(e)) => Err(e).with_context(|| format!("locking {}", path.display())),
    }
}

/// Downloads land here before they are checked and swapped in: next to the install folder, so the
/// final rename stays on one file system.
pub fn staging_dir(install_dir: &Path) -> PathBuf {
    install_dir.with_file_name(".parallax-update")
}

fn old_name(dest: &Path) -> PathBuf {
    let stem = dest.file_stem().unwrap_or_default().to_string_lossy();
    match dest.extension() {
        Some(ext) => dest.with_file_name(format!("{stem}.old.{}", ext.to_string_lossy())),
        None => dest.with_file_name(format!("{stem}.old")),
    }
}

/// How many times a just-installed parallaxd may start without staying up before the one it replaced is put back.
const TRIAL_STARTS: u32 = 3;

/// Written when an update is swapped in and removed (with the binaries it set aside) once the new parallaxd has stayed
/// up: while it is there, the previous version can still be put back.
#[derive(Debug, Serialize, Deserialize)]
struct Trial {
    version: String,
    starts: u32,
    /// Installed file name and the name its previous version was set aside under.
    backups: Vec<(String, String)>,
}

fn trial_path(install_dir: &Path) -> PathBuf {
    install_dir.join("parallax.old-trial.json")
}

fn trial(install_dir: &Path) -> Option<Trial> {
    serde_json::from_str(&fs::read_to_string(trial_path(install_dir)).ok()?).ok()
}

fn skip_path(data_dir: &Path) -> PathBuf {
    data_dir.join("update-skip")
}

/// The version that was put back after it would not stay up. The updater leaves it alone.
pub fn skipped(data_dir: &Path) -> Option<Version> {
    Version::parse(fs::read_to_string(skip_path(data_dir)).ok()?.trim()).ok()
}

fn accepted_path(data_dir: &Path) -> PathBuf {
    data_dir.join("update-accepted-version")
}

/// Highest release version accepted on this device (replay/freshness guard).
pub fn accepted_version(data_dir: &Path) -> Option<Version> {
    Version::parse(fs::read_to_string(accepted_path(data_dir)).ok()?.trim()).ok()
}

pub fn record_accepted(data_dir: &Path, version: &Version) -> Result<()> {
    if let Some(current) = accepted_version(data_dir) {
        if *version <= current {
            return Ok(());
        }
    }
    fs::create_dir_all(data_dir).with_context(|| format!("creating {}", data_dir.display()))?;
    let path = accepted_path(data_dir);
    let tmp = path.with_extension("tmp");
    let mut opts = OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut opts, 0o600);
    let mut file = opts.open(&tmp).with_context(|| format!("writing {}", tmp.display()))?;
    file.write_all(format!("{version}\n").as_bytes())?;
    file.sync_all()?;
    drop(file);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
    }
    fs::rename(&tmp, &path).with_context(|| format!("saving {}", path.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

pub fn check_replay(data_dir: &Path, version: &Version) -> Result<()> {
    if let Some(accepted) = accepted_version(data_dir) {
        ensure!(
            *version > accepted,
            "release {version} is at or below the highest accepted version {accepted}"
        );
    }
    Ok(())
}

/// The parallaxd the last update set aside, while it can still be put back.
pub fn previous_daemon(install_dir: &Path, target: &str) -> Option<PathBuf> {
    let daemon = &binaries(target)[1];
    let name = trial(install_dir)?.backups.into_iter().find(|b| b.0 == *daemon)?.1;
    Some(install_dir.join(name)).filter(|p| p.is_file())
}

/// A starting parallaxd calls this once it knows it is the only one. True when it put the previous version back because
/// this one kept starting without staying up: the caller starts that one and exits.
pub fn begin(install_dir: &Path, data_dir: &Path, running: &str) -> bool {
    let Some(mut t) = trial(install_dir) else { return false };
    if t.version != running {
        let _ = fs::remove_file(trial_path(install_dir));
        return false;
    }
    if t.starts >= TRIAL_STARTS {
        return roll_back(install_dir, data_dir);
    }
    t.starts += 1;
    let _ = fs::write(trial_path(install_dir), serde_json::to_string(&t).unwrap_or_default());
    false
}

/// Puts back the binaries the last update set aside and marks its version to be skipped. False when there is nothing
/// to put back.
pub fn roll_back(install_dir: &Path, data_dir: &Path) -> bool {
    let Some(t) = trial(install_dir) else { return false };
    let _ = fs::remove_file(trial_path(install_dir));
    let plain = |n: &str| !n.is_empty() && !n.contains(['/', '\\']) && n != "." && n != "..";
    if t.backups.is_empty() || !t.backups.iter().all(|(name, old)| plain(name) && plain(old) && install_dir.join(old).is_file()) {
        return false;
    }
    let mut done = Vec::new();
    for (name, old) in &t.backups {
        match restore(&install_dir.join(name), &install_dir.join(old)) {
            Ok(bad) => done.push((name, old, bad)),
            Err(_) => {
                for (name, old, bad) in done.into_iter().rev() {
                    let _ = fs::rename(install_dir.join(name), install_dir.join(old));
                    if let Some(bad) = bad {
                        let _ = fs::rename(bad, install_dir.join(name));
                    }
                }
                return false;
            }
        }
    }
    let _ = fs::write(skip_path(data_dir), &t.version);
    true
}

#[cfg(not(windows))]
fn restore(dest: &Path, old: &Path) -> io::Result<Option<PathBuf>> {
    fs::rename(old, dest).map(|()| None)
}

// The running exe is renamed out of the way first; cleanup removes it later.
#[cfg(windows)]
fn restore(dest: &Path, old: &Path) -> io::Result<Option<PathBuf>> {
    let stem = dest.file_stem().unwrap_or_default().to_string_lossy();
    let bad = dest.with_file_name(format!("{stem}.old-bad-{}.exe", std::process::id()));
    let _ = fs::remove_file(&bad);
    let moved = fs::rename(dest, &bad).is_ok();
    match fs::rename(old, dest) {
        Ok(()) => Ok(moved.then_some(bad)),
        Err(e) => {
            if moved {
                let _ = fs::rename(&bad, dest);
            }
            Err(e)
        }
    }
}

fn is_parallax_backup_name(name: &str) -> bool {
    let Some((stem, rest)) = [("parallax", name.strip_prefix("parallax.old")), ("parallaxd", name.strip_prefix("parallaxd.old"))]
        .into_iter()
        .find_map(|(stem, rest)| rest.map(|r| (stem, r)))
    else {
        return false;
    };
    let _ = stem;
    matches!(rest, "" | ".exe")
        || rest
            .strip_prefix('-')
            .and_then(|s| s.strip_suffix(".exe"))
            .is_some_and(|mid| {
                let digits = mid.strip_prefix("bad-").unwrap_or(mid);
                !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
            })
}

/// Removes what an update leaves behind, the previous binaries included, so nothing can be put back after it. Call it
/// while holding the update lock. Only exact Parallax-owned backup names are removed; the trial file and backups stay while a trial is pending.
pub fn cleanup(install_dir: &Path) {
    let _ = fs::remove_dir_all(staging_dir(install_dir));
    if trial(install_dir).is_some() {
        return;
    }
    for e in fs::read_dir(install_dir).into_iter().flatten().flatten() {
        let name = e.file_name();
        let Some(name) = name.to_str() else { continue };
        if name == "parallax.old-trial.json" || is_parallax_backup_name(name) {
            let _ = fs::remove_file(e.path());
        }
    }
}

/// Finalize a trial only after the running daemon for that exact version has stayed up.
/// The caller holds the update lock.
pub fn confirm_trial(install_dir: &Path, running: &str) -> io::Result<bool> {
    let Some(t) = trial(install_dir) else { return Ok(false) };
    if t.version != running {
        return Ok(false);
    }
    fs::remove_file(trial_path(install_dir))?;
    cleanup(install_dir);
    Ok(true)
}

pub type Fetch<'a> = dyn FnMut(&str) -> Result<Box<dyn Read>> + 'a;

/// On any error the installed files stay as they were. The caller holds the update lock.
pub fn install(release: &Release, target: &str, install_dir: &Path, fetch: &mut Fetch) -> Result<()> {
    let staging = staging_dir(install_dir);
    let names = binaries(target);
    let result = stage(&staging, release, target, fetch)
        .and_then(|()| smoke_test(&staging.join(&names[1]), &release.version))
        .and_then(|()| swap(&staging, install_dir, &names, &release.version.to_string()));
    let _ = fs::remove_dir_all(&staging);
    result
}

fn stage(staging: &Path, release: &Release, target: &str, fetch: &mut Fetch) -> Result<()> {
    let files = &release
        .manifest
        .targets
        .get(target)
        .with_context(|| format!("release {} has no download for {target}", release.version))?
        .files;
    match fs::remove_dir_all(staging) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e).with_context(|| format!("clearing {}", staging.display())),
    }
    #[cfg_attr(not(unix), allow(unused_mut))]
    let mut dir = fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut dir, 0o700);
    dir.create(staging).with_context(|| format!("creating {}", staging.display()))?;
    for name in binaries(target) {
        let want = files.get(&name).with_context(|| format!("release {} is missing {name} for {target}", release.version))?;
        let body = fetch(&format!("{}/{target}/{name}", release.manifest.version))
            .with_context(|| format!("downloading {name}"))?;
        download(body, &staging.join(&name), want).with_context(|| format!("downloading {name}"))?;
    }
    Ok(())
}

/// Writes `body` to a new file, checking size and SHA-256 as it streams. The file is never reopened,
/// so what was checked is what gets run and swapped in.
fn download(mut body: impl Read, path: &Path, want: &FileInfo) -> Result<()> {
    let mut opts = OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut opts, 0o755);
    let mut file = opts.open(path).with_context(|| format!("creating {}", path.display()))?;
    let mut hash = Sha256::new();
    let mut size = 0u64;
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = match body.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e.into()),
        };
        size += n as u64;
        ensure!(size <= want.size, "the download is larger than the release says ({} bytes)", want.size);
        hash.update(&buf[..n]);
        file.write_all(&buf[..n])?;
    }
    ensure!(size == want.size, "the download stopped early ({size} of {} bytes)", want.size);
    ensure!(hex(&hash.finalize()) == want.sha256, "the download does not match the release checksum");
    file.sync_all()?;
    Ok(())
}

pub fn binary_version(exe: &Path) -> Result<String> {
    let mut cmd = Command::new(exe);
    cmd.arg("--version").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut cmd, 0x0800_0000);
    let mut tries = 0;
    let mut child = loop {
        match cmd.spawn() {
            Err(e) if e.kind() == io::ErrorKind::ExecutableFileBusy && tries < 20 => {
                tries += 1;
                thread::sleep(Duration::from_millis(50));
            }
            r => break r.with_context(|| format!("running {}", exe.display()))?,
        }
    };
    let mut out = child.stdout.take().expect("piped stdout");
    let reader = thread::spawn(move || {
        let mut text = String::new();
        let _ = (&mut out).take(4096).read_to_string(&mut text);
        text
    });
    let deadline = Instant::now() + VERSION_TIMEOUT;
    let status = loop {
        if let Some(s) = child.try_wait()? {
            break s;
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            let _ = child.wait();
            bail!("{} did not answer --version in time", exe.display());
        }
        thread::sleep(Duration::from_millis(25));
    };
    let text = reader.join().unwrap_or_default();
    ensure!(status.success(), "{} --version failed ({status})", exe.display());
    Ok(text.trim().to_string())
}

pub fn installed_version(daemon: &Path) -> Option<Version> {
    let text = binary_version(daemon).ok()?;
    Version::parse(text.strip_prefix("parallaxd ")?).ok()
}

fn smoke_test(daemon: &Path, version: &Version) -> Result<()> {
    let said = binary_version(daemon).context("the new parallaxd does not start on this computer")?;
    ensure!(said == format!("parallaxd {version}"), "the new parallaxd reports {said:?} instead of parallaxd {version}");
    Ok(())
}

fn swap(staging: &Path, install_dir: &Path, names: &[String], version: &str) -> Result<()> {
    let mut set_aside_done: Vec<(PathBuf, Option<PathBuf>)> = Vec::new();
    for name in names {
        let dest = install_dir.join(name);
        match set_aside(&dest) {
            Ok(backup) => set_aside_done.push((dest, backup)),
            Err(e) => {
                for (dest, backup) in set_aside_done.iter().rev() {
                    put_back(dest, backup.as_deref());
                }
                return Err(e).with_context(|| format!("replacing {}", dest.display()));
            }
        }
    }

    let file = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned());
    let backups = set_aside_done
        .iter()
        .filter_map(|(dest, backup)| Some((file(dest)?, file(backup.as_deref()?)?)))
        .collect();
    let trial = Trial { version: version.to_string(), starts: 0, backups };
    let trial_bytes = serde_json::to_vec(&trial).context("encoding update trial state")?;
    let tp = trial_path(install_dir);
    let tmp = tp.with_extension("json.tmp");
    let mut f = fs::File::create(&tmp).with_context(|| format!("writing {}", tmp.display()))?;
    f.write_all(&trial_bytes).with_context(|| format!("writing {}", tmp.display()))?;
    f.sync_all().with_context(|| format!("syncing {}", tmp.display()))?;
    drop(f);
    fs::rename(&tmp, &tp).with_context(|| format!("saving {}", tp.display()))?;
    if let Some(parent) = tp.parent() {
        if let Ok(dir) = fs::File::open(parent) {
            let _ = dir.sync_all();
        }
    }

    let mut renamed: usize = 0;
    for (dest, _backup) in &set_aside_done {
        let name = dest.file_name().unwrap_or_default();
        match fs::rename(staging.join(name), dest) {
            Ok(()) => renamed += 1,
            Err(e) => {
                for (dest, backup) in set_aside_done[..renamed].iter().rev() {
                    let _ = fs::remove_file(dest);
                    put_back(dest, backup.as_deref());
                }
                for (dest, backup) in set_aside_done[renamed..].iter().rev() {
                    put_back(dest, backup.as_deref());
                }
                let _ = fs::remove_file(&tp);
                return Err(e).with_context(|| format!("replacing {}", dest.display()));
            }
        }
    }
    Ok(())
}

#[cfg(unix)]
fn set_aside(dest: &Path) -> io::Result<Option<PathBuf>> {
    if fs::symlink_metadata(dest).is_err() {
        return Ok(None);
    }
    let old = old_name(dest);
    let _ = fs::remove_file(&old);
    if fs::hard_link(dest, &old).is_err() {
        fs::copy(dest, &old)?;
    }
    Ok(Some(old))
}

// A running exe cannot be replaced on Windows, but it can be renamed.
#[cfg(windows)]
fn set_aside(dest: &Path) -> io::Result<Option<PathBuf>> {
    if fs::symlink_metadata(dest).is_err() {
        return Ok(None);
    }
    let mut old = old_name(dest);
    if fs::remove_file(&old).is_err() && old.exists() {
        let stem = dest.file_stem().unwrap_or_default().to_string_lossy();
        old = dest.with_file_name(format!("{stem}.old-{}.exe", std::process::id()));
        let _ = fs::remove_file(&old);
    }
    fs::rename(dest, &old)?;
    Ok(Some(old))
}

fn put_back(dest: &Path, backup: Option<&Path>) {
    match backup {
        Some(b) => {
            let _ = fs::rename(b, dest);
        }
        None => {
            let _ = fs::remove_file(dest);
        }
    }
}

#[cfg(feature = "client")]
pub struct Client {
    http: reqwest::blocking::Client,
    server: String,
    keys: Vec<VerifyingKey>,
}

#[cfg(feature = "client")]
impl Client {
    pub fn new(server: &str) -> Result<Client> {
        let keys = trusted_keys()?;
        ensure!(!keys.is_empty(), "updates are disabled: this build has no PARALLAX_RELEASE_PUBKEY configured");
        Client::with_keys(server, keys)
    }

    pub fn with_keys(server: &str, keys: Vec<VerifyingKey>) -> Result<Client> {
        let server = validate_server_url(server)?;
        let http = reqwest::blocking::Client::builder()
            .connect_timeout(Duration::from_secs(15))
            .timeout(Duration::from_secs(15 * 60))
            .redirect(reqwest::redirect::Policy::custom(|attempt| {
                if attempt.previous().len() >= 10 {
                    return attempt.error("too many redirects");
                }
                let next = attempt.url();
                let downgraded = next.scheme() == "http"
                    && attempt.previous().iter().any(|u| u.scheme() == "https");
                if downgraded {
                    return attempt.error("update redirect downgraded HTTPS to HTTP");
                }
                attempt.follow()
            }))
            .user_agent(concat!("parallax/", env!("CARGO_PKG_VERSION")))
            .build()?;
        Ok(Client { http, server, keys })
    }

    pub fn server(&self) -> &str {
        &self.server
    }

    fn get(&self, path: &str) -> Result<reqwest::blocking::Response> {
        let url = format!("{}/download/{path}", self.server);
        let res = self.http.get(&url).send().with_context(|| format!("could not reach {}", self.server))?;
        ensure!(res.status().is_success(), "{url} answered {}", res.status());
        Ok(res)
    }

    fn small(&self, path: &str, max: u64) -> Result<Vec<u8>> {
        let mut buf = Vec::new();
        self.get(path)?.take(max + 1).read_to_end(&mut buf)?;
        ensure!(buf.len() as u64 <= max, "{path} is larger than expected");
        Ok(buf)
    }

    pub fn latest(&self) -> Result<Release> {
        let manifest = self.small(&format!("latest/{MANIFEST}"), MAX_MANIFEST)?;
        let sig = self.small(&format!("latest/{SIGNATURE}"), MAX_SIGNATURE)?;
        Release::verify(&manifest, &sig, &self.keys)
    }

    pub fn install(&self, release: &Release, target: &str, install_dir: &Path) -> Result<()> {
        install(release, target, install_dir, &mut |path| Ok(Box::new(self.get(path)?) as Box<dyn Read>))
    }
}

/// A development build never updates itself.
pub fn running_installed() -> Option<PathBuf> {
    let dir = paths::install_dir()?;
    let exe = std::env::current_exe().ok()?.canonicalize().ok()?;
    (exe.parent()? == dir.canonicalize().ok()?).then_some(dir)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    pub fn key(n: u8) -> SigningKey {
        SigningKey::from_bytes(&[n; 32])
    }

    fn info(bytes: &[u8]) -> FileInfo {
        FileInfo { sha256: sha256_hex(bytes), size: bytes.len() as u64 }
    }

    fn manifest(version: &str, files: &[(&str, &[u8])]) -> Manifest {
        let files = files.iter().map(|(n, b)| (n.to_string(), info(b))).collect();
        Manifest {
            version: version.into(),
            published_at: "2026-11-19T00:00:00Z".into(),
            expires_at: None,
            targets: BTreeMap::from([("linux-x86_64".to_string(), Target { files })]),
        }
    }

    fn release(m: &Manifest) -> Release {
        let bytes = m.to_bytes();
        Release::verify(&bytes, sign(&bytes, &key(1)).as_bytes(), &[key(1).verifying_key()]).unwrap()
    }

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("parallax-update-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("bin")).unwrap();
        dir
    }

    #[test]
    fn compiled_keys_parse() {
        assert_eq!(trusted_keys().unwrap().len(), usize::from(RELEASE_PUBKEY.is_some()));
    }

    #[test]
    fn target_mapping() {
        assert_eq!(target_for_triple("x86_64-pc-windows-msvc"), Some("windows-x86_64"));
        assert_eq!(target_for_triple("x86_64-pc-windows-gnu"), Some("windows-x86_64"));
        assert_eq!(target_for_triple("aarch64-apple-darwin"), Some("macos-aarch64"));
        assert_eq!(target_for_triple("x86_64-apple-darwin"), Some("macos-x86_64"));
        assert_eq!(target_for_triple("x86_64-unknown-linux-musl"), Some("linux-x86_64"));
        assert_eq!(target_for_triple("aarch64-unknown-linux-musl"), Some("linux-aarch64"));
        assert_eq!(target_for_triple("aarch64-unknown-linux-gnu"), Some("linux-aarch64"));
        assert_eq!(target_for_triple("aarch64-pc-windows-msvc"), None);
        assert_eq!(target_for_triple("i686-unknown-linux-gnu"), None);
        assert_eq!(target_for_triple("wasm32-unknown-unknown"), None);
        for t in TARGETS {
            assert!(plain_name(t));
        }
        let me = current_target();
        if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
            assert_eq!(me, Some("linux-x86_64"));
        }
        assert_eq!(binaries("windows-x86_64"), ["parallax.exe", "parallaxd.exe"]);
        assert_eq!(binaries("macos-aarch64"), ["parallax", "parallaxd"]);
    }

    #[test]
    fn manifest_bytes_are_stable() {
        let m = manifest("1.2.3", &[("parallaxd", b"d"), ("parallax", b"c")]);
        let text = String::from_utf8(m.to_bytes()).unwrap();
        assert!(text.starts_with("{\n  \"version\": \"1.2.3\",\n  \"published_at\""));
        assert!(text.find("\"parallax\"").unwrap() < text.find("\"parallaxd\"").unwrap());
        assert!(text.ends_with("}\n"));
        assert_eq!(m.to_bytes(), m.to_bytes());
    }

    #[test]
    fn verify_accepts_only_trusted_untampered_manifests() {
        let m = manifest("1.2.3", &[("parallax", b"c"), ("parallaxd", b"d")]);
        let bytes = m.to_bytes();
        let sig = sign(&bytes, &key(1));
        let keys = [key(2).verifying_key(), key(1).verifying_key()];
        assert_eq!(Release::verify(&bytes, sig.as_bytes(), &keys).unwrap().manifest, m);

        let err = |b: &[u8], s: &[u8], k: &[VerifyingKey]| Release::verify(b, s, k).unwrap_err().to_string();
        assert!(err(&bytes, sig.as_bytes(), &[key(2).verifying_key()]).contains("not signed"));
        let mut tampered = bytes.clone();
        tampered[20] ^= 1;
        assert!(err(&tampered, sig.as_bytes(), &keys).contains("not signed"));
        let mut sig_raw = B64.decode(sig.trim()).unwrap();
        sig_raw[0] ^= 1;
        assert!(err(&bytes, B64.encode(&sig_raw).as_bytes(), &keys).contains("not signed"));
        assert!(err(&bytes, b"not base64!", &keys).contains("base64"));
        assert!(err(&bytes, B64.encode([0u8; 10]).as_bytes(), &keys).contains("length"));
        assert!(err(&bytes, sig.as_bytes(), &[]).contains("not signed"));
    }

    #[test]
    fn verify_rejects_signed_but_unsafe_manifests() {
        let signed = |m: &Manifest| {
            let b = m.to_bytes();
            Release::verify(&b, sign(&b, &key(1)).as_bytes(), &[key(1).verifying_key()])
        };
        assert!(signed(&manifest("1.2.3+build", &[])).is_err());
        assert!(signed(&manifest("one", &[])).is_err());
        assert!(signed(&manifest("1.2.3", &[("../parallax", b"x")])).is_err());
        let mut m = manifest("1.2.3", &[("parallax", b"x")]);
        m.targets.get_mut("linux-x86_64").unwrap().files.get_mut("parallax").unwrap().sha256 = "AB".repeat(32);
        assert!(signed(&m).is_err());
        let mut m = manifest("1.2.3", &[]);
        m.targets.insert("../x".into(), Target { files: BTreeMap::new() });
        assert!(signed(&m).is_err());
    }

    #[test]
    fn only_strictly_newer_versions() {
        let r = release(&manifest("1.2.3", &[]));
        assert_eq!(r.newer_than("1.2.2").unwrap().map(|v| v.to_string()), Some("1.2.3".into()));
        assert_eq!(r.newer_than("1.2.3").unwrap(), None);
        assert_eq!(r.newer_than("1.10.0").unwrap(), None);
        assert_eq!(r.newer_than("1.2.3-rc.1").unwrap().map(|v| v.to_string()), Some("1.2.3".into()));
        assert!(r.newer_than("garbage").is_err());
    }

    #[test]
    fn download_checks_size_and_hash_while_streaming() {
        let dir = temp("download");
        let want = info(b"hello");
        download(Cursor::new(b"hello".to_vec()), &dir.join("ok"), &want).unwrap();
        assert_eq!(fs::read(dir.join("ok")).unwrap(), b"hello");
        let e = download(Cursor::new(b"hello!".to_vec()), &dir.join("long"), &want).unwrap_err();
        assert!(e.to_string().contains("larger"));
        let e = download(Cursor::new(b"hell".to_vec()), &dir.join("short"), &want).unwrap_err();
        assert!(e.to_string().contains("early"));
        let e = download(Cursor::new(b"jello".to_vec()), &dir.join("bad"), &want).unwrap_err();
        assert!(e.to_string().contains("checksum"));
        assert!(download(Cursor::new(b"hello".to_vec()), &dir.join("ok"), &want).is_err(), "never overwrites");
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    fn script(version: &str) -> Vec<u8> {
        format!("#!/bin/sh\necho \"parallaxd {version}\"\n").into_bytes()
    }

    #[cfg(unix)]
    fn serve(files: Vec<(String, Vec<u8>)>) -> impl FnMut(&str) -> Result<Box<dyn Read>> {
        move |path: &str| {
            let (_, body) = files.iter().find(|(p, _)| p == path).with_context(|| format!("404 {path}"))?;
            Ok(Box::new(Cursor::new(body.clone())) as Box<dyn Read>)
        }
    }

    #[cfg(unix)]
    #[test]
    fn install_swaps_both_binaries_and_cleans_up() {
        let dir = temp("swap");
        let bin = dir.join("bin");
        fs::write(bin.join("parallax"), b"old cli").unwrap();
        fs::write(bin.join("parallaxd"), b"old daemon").unwrap();
        let daemon = script("2.0.0");
        let r = release(&manifest("2.0.0", &[("parallax", b"new cli"), ("parallaxd", &daemon)]));
        let mut fetch = serve(vec![
            ("2.0.0/linux-x86_64/parallax".into(), b"new cli".to_vec()),
            ("2.0.0/linux-x86_64/parallaxd".into(), daemon.clone()),
        ]);
        install(&r, "linux-x86_64", &bin, &mut fetch).unwrap();
        assert_eq!(fs::read(bin.join("parallax")).unwrap(), b"new cli");
        assert_eq!(fs::read(bin.join("parallaxd")).unwrap(), daemon);
        assert_eq!(installed_version(&bin.join("parallaxd")).unwrap().to_string(), "2.0.0");
        assert!(!staging_dir(&bin).exists());
        let files = |bin: &Path| {
            let mut left: Vec<_> = fs::read_dir(bin).unwrap().map(|e| e.unwrap().file_name()).collect();
            left.sort();
            left
        };
        assert_eq!(files(&bin), ["parallax", "parallax.old", "parallax.old-trial.json", "parallaxd", "parallaxd.old"]);
        assert_eq!(previous_daemon(&bin, "linux-x86_64"), Some(bin.join("parallaxd.old")));
        cleanup(&bin);
        assert!(previous_daemon(&bin, "linux-x86_64").is_some());
        assert!(!confirm_trial(&bin, "1.0.0").unwrap());
        assert!(confirm_trial(&bin, "2.0.0").unwrap());
        assert_eq!(files(&bin), ["parallax", "parallaxd"]);
        assert_eq!(previous_daemon(&bin, "linux-x86_64"), None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn a_version_that_keeps_starting_without_staying_up_is_replaced_by_the_one_before() {
        let dir = temp("trial");
        let (bin, data) = (dir.join("bin"), dir.join("data"));
        fs::create_dir_all(&data).unwrap();
        let old = script("1.0.0");
        fs::write(bin.join("parallax"), b"old cli").unwrap();
        fs::write(bin.join("parallaxd"), &old).unwrap();
        let daemon = script("2.0.0");
        let r = release(&manifest("2.0.0", &[("parallax", b"new cli"), ("parallaxd", &daemon)]));
        let files = vec![("2.0.0/linux-x86_64/parallax".into(), b"new cli".to_vec()), ("2.0.0/linux-x86_64/parallaxd".into(), daemon.clone())];
        install(&r, "linux-x86_64", &bin, &mut serve(files.clone())).unwrap();

        for _ in 0..TRIAL_STARTS {
            assert!(!begin(&bin, &data, "2.0.0"));
        }
        assert_eq!(fs::read(bin.join("parallaxd")).unwrap(), daemon);
        assert_eq!(skipped(&data), None);
        assert!(begin(&bin, &data, "2.0.0"));
        assert_eq!(fs::read(bin.join("parallax")).unwrap(), b"old cli");
        assert_eq!(fs::read(bin.join("parallaxd")).unwrap(), old);
        assert_eq!(skipped(&data).unwrap().to_string(), "2.0.0");
        let mut left: Vec<_> = fs::read_dir(&bin).unwrap().map(|e| e.unwrap().file_name()).collect();
        left.sort();
        assert_eq!(left, ["parallax", "parallaxd"]);
        assert!(!begin(&bin, &data, "1.0.0"));

        install(&r, "linux-x86_64", &bin, &mut serve(files)).unwrap();
        assert!(!begin(&bin, &data, "2.0.0"));
        assert!(confirm_trial(&bin, "2.0.0").unwrap());
        for _ in 0..5 {
            assert!(!begin(&bin, &data, "2.0.0"));
        }
        assert_eq!(fs::read(bin.join("parallaxd")).unwrap(), daemon);
        assert!(!roll_back(&bin, &data));
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn a_trial_left_by_another_version_or_without_its_files_puts_nothing_back() {
        let dir = temp("stale");
        let (bin, data) = (dir.join("bin"), dir.join("data"));
        fs::create_dir_all(&data).unwrap();
        fs::write(bin.join("parallaxd"), b"now").unwrap();
        let write = |t: &Trial| fs::write(trial_path(&bin), serde_json::to_string(t).unwrap()).unwrap();
        write(&Trial { version: "2.0.0".into(), starts: 9, backups: vec![("parallaxd".into(), "parallaxd.old".into())] });
        assert!(!begin(&bin, &data, "3.0.0"));
        assert!(!trial_path(&bin).exists());
        write(&Trial { version: "2.0.0".into(), starts: 9, backups: vec![("parallaxd".into(), "parallaxd.old".into())] });
        assert!(!begin(&bin, &data, "2.0.0"));
        fs::write(dir.join("elsewhere"), b"x").unwrap();
        write(&Trial { version: "2.0.0".into(), starts: 9, backups: vec![("parallaxd".into(), "../elsewhere".into())] });
        assert!(!begin(&bin, &data, "2.0.0"));
        assert_eq!(fs::read(bin.join("parallaxd")).unwrap(), b"now");
        assert_eq!(skipped(&data), None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn failed_smoke_test_leaves_the_old_binaries() {
        let dir = temp("smoke");
        let bin = dir.join("bin");
        fs::write(bin.join("parallax"), b"old cli").unwrap();
        fs::write(bin.join("parallaxd"), b"old daemon").unwrap();
        for daemon in [script("1.9.9"), b"#!/bin/sh\nexit 3\n".to_vec(), b"\x7fELF garbage".to_vec()] {
            let r = release(&manifest("2.0.0", &[("parallax", b"new cli"), ("parallaxd", &daemon)]));
            let mut fetch = serve(vec![
                ("2.0.0/linux-x86_64/parallax".into(), b"new cli".to_vec()),
                ("2.0.0/linux-x86_64/parallaxd".into(), daemon.clone()),
            ]);
            let e = install(&r, "linux-x86_64", &bin, &mut fetch).unwrap_err();
            assert!(format!("{e:#}").contains("parallaxd"), "{e:#}");
            assert_eq!(fs::read(bin.join("parallax")).unwrap(), b"old cli");
            assert_eq!(fs::read(bin.join("parallaxd")).unwrap(), b"old daemon");
            assert!(!staging_dir(&bin).exists());
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn bad_download_or_missing_file_installs_nothing() {
        let dir = temp("baddl");
        let bin = dir.join("bin");
        fs::write(bin.join("parallax"), b"old cli").unwrap();
        fs::write(bin.join("parallaxd"), b"old daemon").unwrap();
        let daemon = script("2.0.0");
        let r = release(&manifest("2.0.0", &[("parallax", b"new cli"), ("parallaxd", &daemon)]));
        let mut fetch = serve(vec![
            ("2.0.0/linux-x86_64/parallax".into(), b"new cli".to_vec()),
            ("2.0.0/linux-x86_64/parallaxd".into(), script("6.6.6")),
        ]);
        let e = install(&r, "linux-x86_64", &bin, &mut fetch).unwrap_err();
        assert!(format!("{e:#}").contains("checksum"), "{e:#}");
        let r = release(&manifest("2.0.0", &[("parallax", b"new cli")]));
        let e = install(&r, "linux-x86_64", &bin, &mut fetch).unwrap_err();
        assert!(e.to_string().contains("missing parallaxd"), "{e:#}");
        let e = install(&r, "macos-aarch64", &bin, &mut fetch).unwrap_err();
        assert!(e.to_string().contains("no download for macos-aarch64"), "{e:#}");
        assert_eq!(fs::read(bin.join("parallax")).unwrap(), b"old cli");
        assert_eq!(fs::read(bin.join("parallaxd")).unwrap(), b"old daemon");
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn swap_rolls_back_when_a_later_file_fails() {
        let dir = temp("rollback");
        let bin = dir.join("bin");
        let staging = staging_dir(&bin);
        fs::create_dir_all(&staging).unwrap();
        fs::write(bin.join("parallax"), b"old cli").unwrap();
        fs::write(bin.join("parallaxd"), b"old daemon").unwrap();
        fs::write(staging.join("parallax"), b"new cli").unwrap();
        let names = binaries("linux-x86_64");
        assert!(swap(&staging, &bin, &names, "2.0.0").is_err());
        assert_eq!(fs::read(bin.join("parallax")).unwrap(), b"old cli");
        assert_eq!(fs::read(bin.join("parallaxd")).unwrap(), b"old daemon");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn cleanup_removes_leftovers_only() {
        let dir = temp("cleanup");
        let bin = dir.join("bin");
        for f in [
            "parallax",
            "parallaxd",
            "parallax.old",
            "parallaxd.old.exe",
            "parallaxd.old-12.exe",
            "parallax.old-bad-7.exe",
            "parallax.old-trial.json",
            "other.old",
            "parallax.old-notmine",
            "parallax.old-12",
        ] {
            fs::write(bin.join(f), b"x").unwrap();
        }
        fs::create_dir_all(staging_dir(&bin).join("x")).unwrap();
        cleanup(&bin);
        let mut left: Vec<_> = fs::read_dir(&bin)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        assert_eq!(left, ["other.old", "parallax", "parallax.old-12", "parallax.old-notmine", "parallaxd"]);
        assert!(!staging_dir(&bin).exists());
        assert_eq!(old_name(Path::new("a/parallaxd.exe")), Path::new("a/parallaxd.old.exe"));
        assert_eq!(old_name(Path::new("a/parallaxd")), Path::new("a/parallaxd.old"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn cleanup_keeps_trial_and_backups_while_pending() {
        let dir = temp("cleanup-pending");
        let bin = dir.join("bin");
        fs::create_dir_all(&bin).unwrap();
        let trial = serde_json::json!({ "version": "1.2.3", "starts": 1, "backups": [["parallax", "parallax.old"]] });
        fs::write(bin.join("parallax.old-trial.json"), trial.to_string()).unwrap();
        for f in ["parallax", "parallaxd", "parallax.old", "parallaxd.old"] {
            fs::write(bin.join(f), b"x").unwrap();
        }
        fs::create_dir_all(staging_dir(&bin).join("x")).unwrap();
        cleanup(&bin);
        let mut left: Vec<_> = fs::read_dir(&bin).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        left.sort();
        assert_eq!(left, ["parallax", "parallax.old", "parallax.old-trial.json", "parallaxd", "parallaxd.old"]);
        assert!(!staging_dir(&bin).exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn update_lock_is_exclusive() {
        let dir = temp("lock");
        let first = lock(&dir).unwrap();
        assert!(first.is_some());
        assert!(lock(&dir).unwrap().is_none());
        drop(first);
        // A program another test is starting holds a copy of every open file until it is running, the lock's too.
        let free = (0..100).any(|_| lock(&dir).unwrap().is_some() || {
            std::thread::sleep(std::time::Duration::from_millis(20));
            false
        });
        assert!(free);
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(feature = "client")]
    #[test]
    fn client_fetches_and_verifies_over_http() {
        use std::io::BufRead;
        use std::net::TcpListener;

        let m = manifest("3.0.0", &[("parallax", b"c"), ("parallaxd", b"d")]);
        let body = m.to_bytes();
        let sig = sign(&body, &key(1));
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        thread::spawn(move || {
            for stream in listener.incoming().take(4) {
                let mut stream = stream.unwrap();
                let mut line = String::new();
                io::BufReader::new(&stream).read_line(&mut line).unwrap();
                let path = line.split_whitespace().nth(1).unwrap_or("").to_string();
                let (status, bytes) = match path.as_str() {
                    "/download/latest/manifest.json" => ("200 OK", body.clone()),
                    "/download/latest/manifest.json.sig" => ("200 OK", sig.clone().into_bytes()),
                    _ => ("404 Not Found", Vec::new()),
                };
                let head = format!("HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", bytes.len());
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(&bytes);
            }
        });
        let server = format!("http://{addr}/");
        let r = Client::with_keys(&server, vec![key(1).verifying_key()]).unwrap().latest().unwrap();
        assert_eq!(r.version.to_string(), "3.0.0");
        let e = Client::with_keys(&server, vec![key(2).verifying_key()]).unwrap().latest().unwrap_err();
        assert!(e.to_string().contains("not signed"));
    }

    #[test]
    fn expired_manifests_are_rejected_when_present() {
        let mut m = manifest("1.2.3", &[]);
        m.expires_at = Some("2000-01-01T00:00:00Z".into());
        let bytes = m.to_bytes();
        let sig = sign(&bytes, &key(1));
        let e = Release::verify(&bytes, sig.as_bytes(), &[key(1).verifying_key()]).unwrap_err();
        assert!(e.to_string().contains("expired"), "{e:#}");
        let mut ok = manifest("1.2.3", &[]);
        ok.expires_at = Some("2099-01-01T00:00:00Z".into());
        let bytes = ok.to_bytes();
        let sig = sign(&bytes, &key(1));
        Release::verify(&bytes, sig.as_bytes(), &[key(1).verifying_key()]).unwrap();
        let legacy = manifest("1.2.3", &[]);
        let bytes = legacy.to_bytes();
        let sig = sign(&bytes, &key(1));
        Release::verify(&bytes, sig.as_bytes(), &[key(1).verifying_key()]).unwrap();
    }

    #[test]
    fn replay_guard_rejects_at_or_below_accepted() {
        let dir = temp("replay");
        let v1 = Version::parse("1.2.3").unwrap();
        let v2 = Version::parse("1.2.4").unwrap();
        check_replay(&dir, &v1).unwrap();
        record_accepted(&dir, &v2).unwrap();
        assert!(check_replay(&dir, &v2).is_err());
        assert!(check_replay(&dir, &v1).is_err());
        check_replay(&dir, &Version::parse("1.2.5").unwrap()).unwrap();
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn server_url_requires_https_except_loopback() {
        assert!(validate_server_url("https://example.com").is_ok());
        assert!(validate_server_url("http://127.0.0.1:8080").is_ok());
        assert!(validate_server_url("http://localhost:8080").is_ok());
        assert!(validate_server_url("http://[::1]:8080").is_ok());
        assert!(validate_server_url("http://example.com").is_err());
        assert!(validate_server_url("ftp://example.com").is_err());
    }

    #[cfg(unix)]
    #[test]
    fn swap_fails_closed_when_trial_cannot_be_written() {
        let dir = temp("swap-trial-fail");
        let bin = dir.join("bin");
        let staging = staging_dir(&bin);
        fs::create_dir_all(&staging).unwrap();
        fs::write(bin.join("parallax"), b"old cli").unwrap();
        fs::write(bin.join("parallaxd"), b"old daemon").unwrap();
        fs::write(staging.join("parallax"), b"new cli").unwrap();
        fs::write(staging.join("parallaxd"), b"new daemon").unwrap();
        fs::create_dir_all(bin.join("parallax.old-trial.json.tmp")).unwrap();
        let err = swap(&staging, &bin, &binaries("linux-x86_64"), "2.0.0").unwrap_err();
        assert!(format!("{err:#}").contains("trial") || format!("{err:#}").contains("writing") || format!("{err:#}").contains("saving"), "{err:#}");
        assert_eq!(fs::read(bin.join("parallax")).unwrap(), b"old cli");
        assert_eq!(fs::read(bin.join("parallaxd")).unwrap(), b"old daemon");
        let _ = fs::remove_dir_all(&dir);
    }
}
