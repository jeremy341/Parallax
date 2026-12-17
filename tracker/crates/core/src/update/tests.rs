use super::*;
use std::io::Cursor;

pub fn key(n: u8) -> SigningKey {
    SigningKey::from_bytes(&[n; 32])
}

fn info(bytes: &[u8]) -> FileInfo {
    FileInfo {
        sha256: sha256_hex(bytes),
        size: bytes.len() as u64,
    }
}

fn manifest(version: &str, files: &[(&str, &[u8])]) -> Manifest {
    let files = files
        .iter()
        .map(|(n, b)| (n.to_string(), info(b)))
        .collect();
    Manifest {
        version: version.into(),
        published_at: "2026-11-19T00:00:00Z".into(),
        expires_at: None,
        targets: BTreeMap::from([("linux-x86_64".to_string(), Target { files })]),
    }
}

fn release(m: &Manifest) -> Release {
    let bytes = m.to_bytes();
    Release::verify(
        &bytes,
        sign(&bytes, &key(1)).as_bytes(),
        &[key(1).verifying_key()],
    )
    .unwrap()
}

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("parallax-update-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("bin")).unwrap();
    dir
}

#[test]
fn compiled_keys_parse() {
    assert_eq!(
        trusted_keys().unwrap().len(),
        usize::from(RELEASE_PUBKEY.is_some())
    );
}

#[test]
fn target_mapping() {
    assert_eq!(
        target_for_triple("x86_64-pc-windows-msvc"),
        Some("windows-x86_64")
    );
    assert_eq!(
        target_for_triple("x86_64-pc-windows-gnu"),
        Some("windows-x86_64")
    );
    assert_eq!(
        target_for_triple("aarch64-apple-darwin"),
        Some("macos-aarch64")
    );
    assert_eq!(
        target_for_triple("x86_64-apple-darwin"),
        Some("macos-x86_64")
    );
    assert_eq!(
        target_for_triple("x86_64-unknown-linux-musl"),
        Some("linux-x86_64")
    );
    assert_eq!(
        target_for_triple("aarch64-unknown-linux-musl"),
        Some("linux-aarch64")
    );
    assert_eq!(
        target_for_triple("aarch64-unknown-linux-gnu"),
        Some("linux-aarch64")
    );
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
    assert_eq!(
        binaries("windows-x86_64"),
        ["parallax.exe", "parallaxd.exe"]
    );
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
    assert_eq!(
        Release::verify(&bytes, sig.as_bytes(), &keys)
            .unwrap()
            .manifest,
        m
    );

    let err =
        |b: &[u8], s: &[u8], k: &[VerifyingKey]| Release::verify(b, s, k).unwrap_err().to_string();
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
    m.targets
        .get_mut("linux-x86_64")
        .unwrap()
        .files
        .get_mut("parallax")
        .unwrap()
        .sha256 = "AB".repeat(32);
    assert!(signed(&m).is_err());
    let mut m = manifest("1.2.3", &[]);
    m.targets.insert(
        "../x".into(),
        Target {
            files: BTreeMap::new(),
        },
    );
    assert!(signed(&m).is_err());
}

#[test]
fn only_strictly_newer_versions() {
    let r = release(&manifest("1.2.3", &[]));
    assert_eq!(
        r.newer_than("1.2.2").unwrap().map(|v| v.to_string()),
        Some("1.2.3".into())
    );
    assert_eq!(r.newer_than("1.2.3").unwrap(), None);
    assert_eq!(r.newer_than("1.10.0").unwrap(), None);
    assert_eq!(
        r.newer_than("1.2.3-rc.1").unwrap().map(|v| v.to_string()),
        Some("1.2.3".into())
    );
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
    assert!(
        download(Cursor::new(b"hello".to_vec()), &dir.join("ok"), &want).is_err(),
        "never overwrites"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[cfg(unix)]
fn script(version: &str) -> Vec<u8> {
    format!("#!/bin/sh\necho \"parallaxd {version}\"\n").into_bytes()
}

#[cfg(unix)]
fn serve(files: Vec<(String, Vec<u8>)>) -> impl FnMut(&str) -> Result<Box<dyn Read>> {
    move |path: &str| {
        let (_, body) = files
            .iter()
            .find(|(p, _)| p == path)
            .with_context(|| format!("404 {path}"))?;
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
    let r = release(&manifest(
        "2.0.0",
        &[("parallax", b"new cli"), ("parallaxd", &daemon)],
    ));
    let mut fetch = serve(vec![
        ("2.0.0/linux-x86_64/parallax".into(), b"new cli".to_vec()),
        ("2.0.0/linux-x86_64/parallaxd".into(), daemon.clone()),
    ]);
    install(&r, "linux-x86_64", &bin, &mut fetch).unwrap();
    assert_eq!(fs::read(bin.join("parallax")).unwrap(), b"new cli");
    assert_eq!(fs::read(bin.join("parallaxd")).unwrap(), daemon);
    assert_eq!(
        installed_version(&bin.join("parallaxd"))
            .unwrap()
            .to_string(),
        "2.0.0"
    );
    assert!(!staging_dir(&bin).exists());
    let files = |bin: &Path| {
        let mut left: Vec<_> = fs::read_dir(bin)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        left.sort();
        left
    };
    assert_eq!(
        files(&bin),
        [
            "parallax",
            "parallax.old",
            "parallax.old-trial.json",
            "parallaxd",
            "parallaxd.old"
        ]
    );
    assert_eq!(
        previous_daemon(&bin, "linux-x86_64"),
        Some(bin.join("parallaxd.old"))
    );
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
    let r = release(&manifest(
        "2.0.0",
        &[("parallax", b"new cli"), ("parallaxd", &daemon)],
    ));
    let files = vec![
        ("2.0.0/linux-x86_64/parallax".into(), b"new cli".to_vec()),
        ("2.0.0/linux-x86_64/parallaxd".into(), daemon.clone()),
    ];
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
    let mut left: Vec<_> = fs::read_dir(&bin)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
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
    write(&Trial {
        version: "2.0.0".into(),
        starts: 9,
        backups: vec![("parallaxd".into(), "parallaxd.old".into())],
    });
    assert!(!begin(&bin, &data, "3.0.0"));
    assert!(!trial_path(&bin).exists());
    write(&Trial {
        version: "2.0.0".into(),
        starts: 9,
        backups: vec![("parallaxd".into(), "parallaxd.old".into())],
    });
    assert!(!begin(&bin, &data, "2.0.0"));
    fs::write(dir.join("elsewhere"), b"x").unwrap();
    write(&Trial {
        version: "2.0.0".into(),
        starts: 9,
        backups: vec![("parallaxd".into(), "../elsewhere".into())],
    });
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
    for daemon in [
        script("1.9.9"),
        b"#!/bin/sh\nexit 3\n".to_vec(),
        b"\x7fELF garbage".to_vec(),
    ] {
        let r = release(&manifest(
            "2.0.0",
            &[("parallax", b"new cli"), ("parallaxd", &daemon)],
        ));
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
    let r = release(&manifest(
        "2.0.0",
        &[("parallax", b"new cli"), ("parallaxd", &daemon)],
    ));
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
    assert!(
        e.to_string().contains("no download for macos-aarch64"),
        "{e:#}"
    );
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
    assert_eq!(
        left,
        [
            "other.old",
            "parallax",
            "parallax.old-12",
            "parallax.old-notmine",
            "parallaxd"
        ]
    );
    assert!(!staging_dir(&bin).exists());
    assert_eq!(
        old_name(Path::new("a/parallaxd.exe")),
        Path::new("a/parallaxd.old.exe")
    );
    assert_eq!(
        old_name(Path::new("a/parallaxd")),
        Path::new("a/parallaxd.old")
    );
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
    let mut left: Vec<_> = fs::read_dir(&bin)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    left.sort();
    assert_eq!(
        left,
        [
            "parallax",
            "parallax.old",
            "parallax.old-trial.json",
            "parallaxd",
            "parallaxd.old"
        ]
    );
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
    let free = (0..100).any(|_| {
        lock(&dir).unwrap().is_some() || {
            std::thread::sleep(std::time::Duration::from_millis(20));
            false
        }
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
            let head = format!(
                "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                bytes.len()
            );
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(&bytes);
        }
    });
    let server = format!("http://{addr}/");
    let r = Client::with_keys(&server, vec![key(1).verifying_key()])
        .unwrap()
        .latest()
        .unwrap();
    assert_eq!(r.version.to_string(), "3.0.0");
    let e = Client::with_keys(&server, vec![key(2).verifying_key()])
        .unwrap()
        .latest()
        .unwrap_err();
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

#[cfg(any(unix, windows))]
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
    assert!(
        format!("{err:#}").contains("trial")
            || format!("{err:#}").contains("writing")
            || format!("{err:#}").contains("saving"),
        "{err:#}"
    );
    assert_eq!(fs::read(bin.join("parallax")).unwrap(), b"old cli");
    assert_eq!(fs::read(bin.join("parallaxd")).unwrap(), b"old daemon");
    let _ = fs::remove_dir_all(bin.join("parallax.old-trial.json.tmp"));
    let _ = fs::remove_dir_all(&dir);
}
