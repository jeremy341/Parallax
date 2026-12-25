use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{bail, ensure, Context, Result};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use parallax_core::update::{self, FileInfo, Manifest, Release, Target, MANIFEST, SIGNATURE, SIGNATURE_P256, SUMS};
use ring::rand::SystemRandom;
use ring::signature::{EcdsaKeyPair, KeyPair, UnparsedPublicKey, ECDSA_P256_SHA256_ASN1, ECDSA_P256_SHA256_ASN1_SIGNING};

const USAGE: &str = "usage: parallax-release sign --dist DIR --version X.Y.Z   (seed from PARALLAX_SIGNING_KEY; also signs for the installers when PARALLAX_P256_SIGNING_KEY is set)\n       parallax-release verify --dist DIR [--pubkey BASE64]... [--p256-pubkey BASE64] [--version X.Y.Z]\n       parallax-release pubkey   (public key for PARALLAX_SIGNING_KEY)\n       parallax-release p256-pubkey   (public key for PARALLAX_P256_SIGNING_KEY)";

// A P-256 SubjectPublicKeyInfo up to the point itself. It and the point are what `openssl pkey -pubout -outform DER`
// writes, and base64 of that is what the installers pin.
const P256_SPKI: [u8; 26] = [
    0x30, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x08, 0x2a, 0x86, 0x48, 0xce,
    0x3d, 0x03, 0x01, 0x07, 0x03, 0x42, 0x00,
];

fn is_metadata(name: &str) -> bool {
    matches!(name, MANIFEST | SIGNATURE | SIGNATURE_P256)
}

/// The private key as `openssl genpkey` writes it (PKCS#8, PEM), or just the base64 inside.
fn p256_key(text: &str) -> Result<EcdsaKeyPair> {
    ensure!(
        !text.contains("BEGIN EC PRIVATE KEY"),
        "the P-256 key must be PKCS#8 (BEGIN PRIVATE KEY), as openssl genpkey writes it"
    );
    let body: String = text
        .lines()
        .filter(|l| !l.trim_start().starts_with("-----"))
        .flat_map(|l| l.chars().filter(|c| !c.is_whitespace()))
        .collect();
    let der = B64.decode(body).context("the P-256 signing key is not base64")?;
    EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &der, &SystemRandom::new())
        .map_err(|e| anyhow::anyhow!("not a usable P-256 private key: {e}"))
}

fn p256_public(key: &EcdsaKeyPair) -> String {
    B64.encode([&P256_SPKI[..], key.public_key().as_ref()].concat())
}

/// The point inside a pinned public key.
fn p256_point(b64: &str) -> Result<Vec<u8>> {
    let der = B64.decode(b64.trim()).context("the P-256 public key is not base64")?;
    match der.strip_prefix(&P256_SPKI) {
        Some(point) if point.len() == 65 && point[0] == 4 => Ok(point.to_vec()),
        _ => bail!("not a P-256 public key"),
    }
}

fn entries(dir: &Path) -> Result<BTreeMap<String, fs::Metadata>> {
    let mut out = BTreeMap::new();
    for e in fs::read_dir(dir).with_context(|| format!("reading {}", dir.display()))? {
        let e = e?;
        let name = e
            .file_name()
            .into_string()
            .map_err(|n| anyhow::anyhow!("{n:?} is not a UTF-8 name"))?;
        out.insert(name, fs::symlink_metadata(e.path())?);
    }
    Ok(out)
}

fn file_info(path: &Path) -> Result<FileInfo> {
    let bytes = fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    Ok(FileInfo {
        sha256: update::sha256_hex(&bytes),
        size: bytes.len() as u64,
    })
}

fn write_generated(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path.parent().context("bad generated-file path")?;
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let tmp = parent.join(format!(
        ".{name}.parallax-{}-{stamp}.tmp",
        std::process::id()
    ));
    let result = (|| -> Result<()> {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)
            .with_context(|| format!("creating {}", tmp.display()))?;
        file.write_all(bytes)
            .with_context(|| format!("writing {}", tmp.display()))?;
        file.sync_all()
            .with_context(|| format!("syncing {}", tmp.display()))?;
        drop(file);
        match fs::rename(&tmp, path) {
            Ok(()) => Ok(()),
            Err(_) if fs::symlink_metadata(path).is_ok() => {
                // Removing the destination unlinks a symlink instead of following it.
                fs::remove_file(path).with_context(|| format!("replacing {}", path.display()))?;
                fs::rename(&tmp, path).with_context(|| format!("writing {}", path.display()))
            }
            Err(e) => Err(e).with_context(|| format!("writing {}", path.display())),
        }
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

fn sign(
    dist: &Path,
    version: &str,
    key: &update::SigningKey,
    p256: Option<&EcdsaKeyPair>,
    published_at: String,
) -> Result<Manifest> {
    update::release_version(version)?;
    let mut targets = BTreeMap::new();
    for (name, meta) in entries(dist)? {
        if is_metadata(&name) {
            continue;
        }
        ensure!(
            meta.is_dir(),
            "unexpected file {name} in {}",
            dist.display()
        );
        ensure!(
            update::TARGETS.contains(&name.as_str()),
            "{name} is not a release target ({})",
            update::TARGETS.join(", ")
        );
        let dir = dist.join(&name);
        let mut files = BTreeMap::new();
        for (file, meta) in entries(&dir)? {
            if file == SUMS {
                continue;
            }
            ensure!(meta.is_file(), "{name}/{file} is not a regular file");
            ensure!(
                update::plain_name(&file),
                "{name}/{file} has a name that cannot be served"
            );
            files.insert(file.clone(), file_info(&dir.join(&file))?);
        }
        for bin in update::binaries(&name) {
            ensure!(files.contains_key(&bin), "{name} is missing {bin}");
        }
        write_generated(&dir.join(SUMS), update::sums_file(&files).as_bytes())?;
        targets.insert(name, Target { files });
    }
    ensure!(
        !targets.is_empty(),
        "{} has no target folders",
        dist.display()
    );
    let manifest = Manifest {
        version: version.to_string(),
        published_at,
        expires_at: None,
        targets,
    };
    let bytes = manifest.to_bytes();
    write_generated(&dist.join(MANIFEST), &bytes)?;
    write_generated(&dist.join(SIGNATURE), update::sign(&bytes, key).as_bytes())?;
    let p256_file = dist.join(SIGNATURE_P256);
    if let Some(key) = p256 {
        let signature = key
            .sign(&SystemRandom::new(), &bytes)
            .map_err(|_| anyhow::anyhow!("could not make the P-256 signature"))?;
        write_generated(&p256_file, format!("{}\n", B64.encode(signature.as_ref())).as_bytes())?;
    } else if fs::symlink_metadata(&p256_file).is_ok() {
        // One left from an earlier signing would be over a different manifest.
        fs::remove_file(&p256_file).with_context(|| format!("removing {}", p256_file.display()))?;
    }
    Ok(manifest)
}

fn verify(
    dist: &Path,
    keys: &[update::VerifyingKey],
    p256: Option<&[u8]>,
    version: Option<&str>,
) -> Result<Manifest> {
    let bytes = fs::read(dist.join(MANIFEST)).with_context(|| format!("reading {MANIFEST}"))?;
    let sig = fs::read(dist.join(SIGNATURE)).with_context(|| format!("reading {SIGNATURE}"))?;
    let m = Release::verify(&bytes, &sig, keys)?.manifest;
    if let Some(point) = p256 {
        let text = fs::read_to_string(dist.join(SIGNATURE_P256)).with_context(|| format!("reading {SIGNATURE_P256}"))?;
        let signature = B64.decode(text.trim()).context("the P-256 signature is not base64")?;
        UnparsedPublicKey::new(&ECDSA_P256_SHA256_ASN1, point)
            .verify(&bytes, &signature)
            .map_err(|_| anyhow::anyhow!("the release manifest is not signed by the pinned P-256 key"))?;
    }
    if let Some(v) = version {
        ensure!(
            m.version == v,
            "the manifest is for version {}, not {v}",
            m.version
        );
    }
    let mut dirs = BTreeSet::new();
    for (name, meta) in entries(dist)? {
        if is_metadata(&name) {
            continue;
        }
        ensure!(meta.is_dir(), "unexpected file {name}");
        dirs.insert(name);
    }
    let listed: BTreeSet<String> = m.targets.keys().cloned().collect();
    if let Some(extra) = dirs.difference(&listed).next() {
        bail!("{extra} is not in the manifest");
    }
    if let Some(missing) = listed.difference(&dirs).next() {
        bail!("{missing} is in the manifest but missing");
    }
    for (target, t) in &m.targets {
        let dir = dist.join(target);
        for bin in update::binaries(target) {
            ensure!(
                t.files.contains_key(&bin),
                "the manifest has no {target}/{bin}"
            );
        }
        let mut found = BTreeSet::new();
        for (file, meta) in entries(&dir)? {
            if file == SUMS {
                continue;
            }
            ensure!(meta.is_file(), "{target}/{file} is not a regular file");
            ensure!(
                t.files.contains_key(&file),
                "{target}/{file} is not in the manifest"
            );
            found.insert(file);
        }
        for (file, want) in &t.files {
            ensure!(found.contains(file), "{target}/{file} is missing");
            let got = file_info(&dir.join(file))?;
            ensure!(
                got.size == want.size,
                "{target}/{file} is {} bytes, the manifest says {}",
                got.size,
                want.size
            );
            ensure!(
                got.sha256 == want.sha256,
                "{target}/{file} does not match its checksum"
            );
        }
        let sums = fs::read_to_string(dir.join(SUMS))
            .with_context(|| format!("reading {target}/{SUMS}"))?;
        ensure!(
            sums == update::sums_file(&t.files),
            "{target}/{SUMS} does not match the manifest"
        );
    }
    Ok(m)
}

fn seed() -> Result<update::SigningKey> {
    let seed = std::env::var("PARALLAX_SIGNING_KEY")
        .ok()
        .filter(|s| !s.trim().is_empty());
    update::signing_key(&seed.context("PARALLAX_SIGNING_KEY is not set")?)
}

fn p256_seed() -> Result<Option<EcdsaKeyPair>> {
    std::env::var("PARALLAX_P256_SIGNING_KEY")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(|s| p256_key(&s))
        .transpose()
}

fn run(args: Vec<String>) -> Result<()> {
    let mut it = args.into_iter();
    let cmd = it.next().unwrap_or_default();
    let mut dist: Option<PathBuf> = None;
    let mut version = None;
    let mut keys = Vec::new();
    let mut p256_pubkey = None;
    while let Some(a) = it.next() {
        let mut value = || it.next().with_context(|| format!("{a} needs a value"));
        match a.as_str() {
            "--dist" => dist = Some(value()?.into()),
            "--version" => version = Some(value()?),
            "--pubkey" => keys.push(update::parse_key(&value()?)?),
            "--p256-pubkey" => p256_pubkey = Some(p256_point(&value()?)?),
            _ => bail!("unknown option {a:?}\n{USAGE}"),
        }
    }
    match cmd.as_str() {
        "sign" => {
            let (Some(dist), Some(version)) = (dist, version) else {
                bail!("{USAGE}")
            };
            let published_at = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();
            let p256 = p256_seed()?;
            let m = sign(&dist, &version, &seed()?, p256.as_ref(), published_at)?;
            println!(
                "signed parallax {} for {}{}",
                m.version,
                m.targets.keys().cloned().collect::<Vec<_>>().join(", "),
                if p256.is_some() { ", with a P-256 signature for the installers" } else { "" }
            );
        }
        "verify" => {
            let dist = dist.with_context(|| USAGE.to_string())?;
            if keys.is_empty() {
                keys = update::trusted_keys()?;
            }
            let m = verify(&dist, &keys, p256_pubkey.as_deref(), version.as_deref())?;
            if p256_pubkey.is_none() && dist.join(SIGNATURE_P256).exists() {
                println!("note: {SIGNATURE_P256} is present and was not checked (pass --p256-pubkey)");
            }
            println!(
                "ok parallax {} for {}",
                m.version,
                m.targets.keys().cloned().collect::<Vec<_>>().join(", ")
            );
        }
        "pubkey" => println!("{}", update::encode_key(&seed()?.verifying_key())),
        "p256-pubkey" => println!("{}", p256_public(&p256_seed()?.context("PARALLAX_P256_SIGNING_KEY is not set")?)),
        _ => bail!("{USAGE}"),
    }
    Ok(())
}

fn main() -> ExitCode {
    match run(std::env::args().skip(1).collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("parallax-release: {e:#}");
            ExitCode::from(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(n: u8) -> update::SigningKey {
        update::SigningKey::from_bytes(&[n; 32])
    }

    fn dist(name: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("parallax-release-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        for (t, files) in [
            ("linux-x86_64", ["parallax", "parallaxd"]),
            ("windows-x86_64", ["parallax.exe", "parallaxd.exe"]),
        ] {
            fs::create_dir_all(d.join(t)).unwrap();
            for f in files {
                fs::write(d.join(t).join(f), format!("{t}/{f} bytes")).unwrap();
            }
        }
        d
    }

    fn signed(name: &str) -> PathBuf {
        let d = dist(name);
        sign(&d, "1.4.0", &key(1), None, "2026-11-19T00:00:00Z".into()).unwrap();
        d
    }

    fn p256_pkcs8() -> String {
        let der = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &SystemRandom::new()).unwrap();
        format!("-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----\n", B64.encode(der.as_ref()))
    }

    #[test]
    fn a_p256_signature_is_added_checked_and_dropped() {
        let d = dist("p256");
        let (key_one, key_two) = (p256_key(&p256_pkcs8()).unwrap(), p256_key(&p256_pkcs8()).unwrap());
        let point = |k: &EcdsaKeyPair| p256_point(&p256_public(k)).unwrap();
        let sign_with = |p256: Option<&EcdsaKeyPair>| {
            sign(&d, "1.4.0", &key(1), p256, "2026-11-19T00:00:00Z".into()).unwrap()
        };
        let checked = |p256: Option<&[u8]>| verify(&d, &[key(1).verifying_key()], p256, Some("1.4.0"));

        let m = sign_with(Some(&key_one));
        assert!(d.join(SIGNATURE_P256).is_file());
        assert_eq!(checked(Some(&point(&key_one))).unwrap(), m);
        assert_eq!(checked(None).unwrap(), m, "the Ed25519 check is as it was");
        let e = checked(Some(&point(&key_two))).unwrap_err();
        assert!(e.to_string().contains("pinned P-256 key"), "{e}");
        assert_eq!(sign_with(Some(&key_one)), m, "a signed tree can be signed again");

        // The Ed25519 signature still passes: it is the P-256 one that no longer fits.
        let good = fs::read(d.join(SIGNATURE_P256)).unwrap();
        fs::write(d.join(SIGNATURE_P256), "AAAA\n").unwrap();
        assert!(checked(Some(&point(&key_one))).is_err());
        fs::write(d.join(SIGNATURE_P256), good).unwrap();

        sign_with(None);
        assert!(!d.join(SIGNATURE_P256).exists(), "no stale signature is left");
        assert!(checked(Some(&point(&key_one))).is_err(), "a pinned key needs a signature");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn unusable_p256_keys_are_refused() {
        assert!(p256_key("-----BEGIN EC PRIVATE KEY-----\nAAAA\n-----END EC PRIVATE KEY-----").is_err());
        assert!(p256_key("not a key").is_err());
        assert!(p256_point("").is_err());
        assert!(p256_point(&B64.encode([0u8; 91])).is_err());
    }

    #[test]
    fn the_pinned_p256_key_is_empty_or_usable() {
        let pinned: Vec<&str> = include_str!("../../../packaging/release-p256.pub")
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .collect();
        assert!(pinned.len() <= 1, "one key, on one line");
        for key in pinned {
            p256_point(key).unwrap();
        }
    }

    fn check(d: &Path) -> Result<Manifest> {
        verify(d, &[key(1).verifying_key()], None, Some("1.4.0"))
    }

    fn fails(d: &Path, needle: &str) {
        let e = format!("{:#}", check(d).unwrap_err());
        assert!(e.contains(needle), "{e}");
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn round_trip() {
        let d = signed("ok");
        let m = check(&d).unwrap();
        assert_eq!(m.version, "1.4.0");
        assert_eq!(m.targets.len(), 2);
        let sums = fs::read_to_string(d.join("linux-x86_64/SHA256SUMS")).unwrap();
        assert_eq!(sums.lines().count(), 2);
        assert!(sums.ends_with("  parallaxd\n"));
        assert!(verify(&d, &[key(1).verifying_key()], None, Some("1.5.0")).is_err());
        let again = sign(&d, "1.4.0", &key(1), None, "2026-11-19T00:00:00Z".into()).unwrap();
        assert_eq!(again, m, "re-signing a signed tree is stable");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn bad_signature() {
        let d = signed("sig");
        let sig = fs::read_to_string(d.join(SIGNATURE)).unwrap();
        let flipped = if sig.starts_with('A') {
            sig.replacen('A', "B", 1)
        } else {
            format!("A{}", &sig[1..])
        };
        fs::write(d.join(SIGNATURE), flipped).unwrap();
        fails(&d, "not signed");
    }

    #[test]
    fn edited_manifest() {
        let d = signed("manifest");
        let text = fs::read_to_string(d.join(MANIFEST))
            .unwrap()
            .replace("1.4.0", "1.4.1");
        fs::write(d.join(MANIFEST), text).unwrap();
        fails(&d, "not signed");
    }

    #[test]
    fn unknown_key() {
        let d = signed("key");
        let e = verify(&d, &[key(2).verifying_key()], None, None).unwrap_err();
        assert!(e.to_string().contains("not signed"));
        let e = verify(&d, &update::trusted_keys().unwrap(), None, None).unwrap_err();
        assert!(e.to_string().contains("not signed"));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn wrong_hash() {
        let d = signed("hash");
        fs::write(
            d.join("linux-x86_64/parallaxd"),
            "linux-x86_64/parallaxd BYTES",
        )
        .unwrap();
        fails(&d, "checksum");
    }

    #[test]
    fn wrong_size() {
        let d = signed("size");
        fs::write(
            d.join("windows-x86_64/parallax.exe"),
            "longer than it was before",
        )
        .unwrap();
        fails(&d, "bytes, the manifest says");
    }

    #[test]
    fn extra_file() {
        let d = signed("extra");
        fs::write(d.join("linux-x86_64/evil"), "x").unwrap();
        fails(&d, "not in the manifest");
    }

    #[test]
    fn missing_file() {
        let d = signed("missing");
        fs::remove_file(d.join("linux-x86_64/parallax")).unwrap();
        fails(&d, "parallax is missing");
    }

    #[test]
    fn extra_and_missing_target() {
        let d = signed("extra-target");
        fs::create_dir_all(d.join("macos-aarch64")).unwrap();
        fails(&d, "macos-aarch64 is not in the manifest");
        let d = signed("missing-target");
        fs::remove_dir_all(d.join("windows-x86_64")).unwrap();
        fails(&d, "windows-x86_64 is in the manifest but missing");
    }

    #[test]
    fn edited_sums() {
        let d = signed("sums");
        fs::write(d.join("linux-x86_64/SHA256SUMS"), "").unwrap();
        fails(&d, "SHA256SUMS does not match");
    }

    #[test]
    fn sign_refuses_bad_trees() {
        let d = dist("bad-version");
        assert!(sign(&d, "1.4", &key(1), None, String::new()).is_err());
        assert!(sign(&d, "1.4.0+meta", &key(1), None, String::new()).is_err());
        fs::create_dir_all(d.join("linux-riscv64")).unwrap();
        assert!(sign(&d, "1.4.0", &key(1), None, String::new())
            .unwrap_err()
            .to_string()
            .contains("not a release target"));
        fs::remove_dir_all(d.join("linux-riscv64")).unwrap();
        fs::remove_file(d.join("windows-x86_64/parallaxd.exe")).unwrap();
        assert!(sign(&d, "1.4.0", &key(1), None, String::new())
            .unwrap_err()
            .to_string()
            .contains("missing parallaxd.exe"));
        let _ = fs::remove_dir_all(&d);
    }

    #[cfg(unix)]
    #[test]
    fn signing_replaces_generated_symlinks_without_writing_through_them() {
        use std::os::unix::fs::symlink;

        let d = dist("symlink");
        let external =
            std::env::temp_dir().join(format!("parallax-release-target-{}", std::process::id()));
        fs::write(&external, "keep this file").unwrap();
        for path in [
            d.join(MANIFEST),
            d.join(SIGNATURE),
            d.join("linux-x86_64").join(SUMS),
        ] {
            let link = path.with_extension(format!(
                "{}link",
                path.extension().and_then(|e| e.to_str()).unwrap_or("")
            ));
            symlink(&external, &link).unwrap();
            fs::rename(&link, &path).unwrap();
        }

        sign(&d, "1.4.0", &key(1), None, "2026-11-19T00:00:00Z".into()).unwrap();
        assert_eq!(fs::read_to_string(&external).unwrap(), "keep this file");
        assert!(check(&d).is_ok());
        let _ = fs::remove_file(external);
        let _ = fs::remove_dir_all(&d);
    }

    #[cfg(windows)]
    #[test]
    fn signing_replaces_generated_symlinks_without_writing_through_them() {
        use std::os::windows::fs::symlink_file;

        let d = dist("symlink");
        let external =
            std::env::temp_dir().join(format!("parallax-release-target-{}", std::process::id()));
        fs::write(&external, "keep this file").unwrap();
        for path in [
            d.join(MANIFEST),
            d.join(SIGNATURE),
            d.join("linux-x86_64").join(SUMS),
        ] {
            let link = path.with_extension(format!(
                "{}link",
                path.extension().and_then(|e| e.to_str()).unwrap_or("")
            ));
            if let Err(e) = symlink_file(&external, &link) {
                eprintln!("skipped symlink check: {e}");
                let _ = fs::remove_file(external);
                let _ = fs::remove_dir_all(&d);
                return;
            }
            fs::rename(&link, &path).unwrap();
        }

        sign(&d, "1.4.0", &key(1), None, "2026-11-19T00:00:00Z".into()).unwrap();
        assert_eq!(fs::read_to_string(&external).unwrap(), "keep this file");
        assert!(check(&d).is_ok());
        let _ = fs::remove_file(external);
        let _ = fs::remove_dir_all(&d);
    }
}
