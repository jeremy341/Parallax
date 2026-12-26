//! PARALLAX_DOWNLOADS holds one folder per release version plus a `latest` symlink to one of them, or a `LATEST` file naming it.

use std::path::{Path as FsPath, PathBuf};

use axum::body::Body;
use axum::extract::{Path, Request, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use parallax_core::account::SERVER_PLACEHOLDER;
use parallax_core::update::{
    binaries, plain_name, trusted_keys, Release, VerifyingKey, MANIFEST, SIGNATURE, SIGNATURE_P256, SUMS, TARGETS,
};
use tower_http::services::ServeFile;

use crate::util::{err, AppError, Res};
use crate::St;

const TEXT: &str = "text/plain; charset=utf-8";
const SHORT: &str = "public, max-age=60";
const IMMUTABLE: &str = "public, max-age=31536000, immutable";

const RELEASE_PUBKEY_PLACEHOLDER: &str = "__PARALLAX_RELEASE_PUBKEY__";
const P256_PUBKEY_PLACEHOLDER: &str = "__PARALLAX_RELEASE_P256_PUBKEY__";
const P256_PUBKEY_FILE: &str = include_str!("../../../packaging/release-p256.pub");

/// The key in a pinned key file: its first line that is not a comment, or nothing.
fn pinned_key(file: &str) -> &str {
    file.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with('#')).unwrap_or("")
}

fn script(text: &str, public_url: &str) -> String {
    let key = parallax_core::update::RELEASE_PUBKEY.unwrap_or("");
    text.replace(SERVER_PLACEHOLDER, public_url)
        .replace(RELEASE_PUBKEY_PLACEHOLDER, key)
        .replace(P256_PUBKEY_PLACEHOLDER, pinned_key(P256_PUBKEY_FILE))
}

pub async fn install_ps1(State(app): State<St>) -> impl IntoResponse {
    let body = script(include_str!("../../../packaging/install.ps1"), &app.config.public_url);
    ([(header::CONTENT_TYPE, TEXT), (header::CACHE_CONTROL, SHORT)], body)
}

pub async fn install_sh(State(app): State<St>) -> impl IntoResponse {
    let body = script(include_str!("../../../packaging/install.sh"), &app.config.public_url);
    ([(header::CONTENT_TYPE, TEXT), (header::CACHE_CONTROL, SHORT)], body)
}

fn content_type(file: &str) -> &'static str {
    match file {
        MANIFEST => "application/json",
        SIGNATURE | SIGNATURE_P256 | SUMS => TEXT,
        f if f.ends_with(".exe") => "application/vnd.microsoft.portable-executable",
        _ => "application/octet-stream",
    }
}

fn version_dir(name: &str) -> bool {
    plain_name(name) && name != "latest"
}

fn latest_version(root: &FsPath) -> Option<String> {
    let name = match std::fs::read_link(root.join("latest")) {
        Ok(target) => target.to_str()?.trim_end_matches('/').to_string(),
        Err(_) => std::fs::read_to_string(root.join("LATEST")).ok()?.trim().to_string(),
    };
    version_dir(&name).then_some(name)
}

fn release_file(root: &FsPath, version: &str, target: &str, file: &str) -> Option<PathBuf> {
    (version_dir(version) && plain_name(target) && plain_name(file)).then(|| root.join(version).join(target).join(file))
}

fn latest_file(root: &FsPath, file: &str) -> Option<PathBuf> {
    if !matches!(file, MANIFEST | SIGNATURE | SIGNATURE_P256) {
        return None;
    }
    Some(root.join(latest_version(root)?).join(file))
}

#[derive(serde::Serialize)]
struct InstallRelease {
    pub version: String,
    pub windows: bool,
    pub macos: bool,
    pub linux: bool,
}

fn checked_read(path: &FsPath, limit: u64) -> Option<Vec<u8>> {
    let metadata = std::fs::metadata(path).ok()?;
    if !metadata.is_file() || metadata.len() > limit {
        return None;
    }
    std::fs::read(path).ok()
}

fn install_release(root: &FsPath, keys: &[VerifyingKey]) -> Option<InstallRelease> {
    let version = latest_version(root)?;
    let folder = root.join(&version);
    let manifest = checked_read(&folder.join(MANIFEST), 256 * 1024)?;
    let signature = checked_read(&folder.join(SIGNATURE), 1024)?;
    let release = Release::verify(&manifest, &signature, keys).ok()?;
    if release.manifest.version != version {
        return None;
    }
    let mut ready = InstallRelease { version, windows: false, macos: false, linux: false };
    for &target in TARGETS {
        let Some(entry) = release.manifest.targets.get(target) else { continue };
        let complete = binaries(target).iter().all(|name| {
            entry.files.get(name).is_some_and(|info| {
                info.size > 0 && std::fs::metadata(folder.join(target).join(name))
                    .is_ok_and(|metadata| metadata.is_file() && metadata.len() == info.size)
            })
        });
        if complete {
            ready.windows |= target.starts_with("windows-");
            ready.macos |= target.starts_with("macos-");
            ready.linux |= target.starts_with("linux-");
        }
    }
    (ready.windows || ready.macos || ready.linux).then_some(ready)
}

async fn available_installers(app: &St) -> Option<InstallRelease> {
    let dir = app.config.downloads.clone()?;
    let keys = match trusted_keys() {
        Ok(keys) if !keys.is_empty() => keys,
        Ok(_) => return None,
        Err(e) => {
            tracing::warn!("downloads: {e:#}");
            return None;
        }
    };
    tokio::task::spawn_blocking(move || install_release(&dir, &keys)).await.ok().flatten()
}

pub async fn install_status(State(app): State<St>) -> impl IntoResponse {
    ([(header::CACHE_CONTROL, "no-store")], axum::Json(available_installers(&app).await))
}

fn not_found() -> AppError {
    err(StatusCode::NOT_FOUND, "not found")
}

fn root(app: &St) -> Res<PathBuf> {
    app.config.downloads.clone().ok_or_else(not_found)
}

/// Streamed from disk: these files are tens of megabytes and the route is open to anyone.
async fn serve(path: PathBuf, file: &str, cache: &'static str, request: Request) -> Res<Response> {
    // ServeFile would answer a folder with a redirect.
    let found = tokio::task::spawn_blocking({
        let path = path.clone();
        move || std::fs::metadata(path).is_ok_and(|m| m.is_file())
    })
    .await
    .map_err(|e| anyhow::anyhow!(e))?;
    if !found {
        return Err(not_found());
    }
    let mut response = ServeFile::new(path).try_call(request).await.map_err(|e| anyhow::anyhow!(e))?;
    if response.status().is_success() || response.status() == StatusCode::NOT_MODIFIED {
        let headers = response.headers_mut();
        headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type(file)));
        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
    }
    Ok(response.map(Body::new))
}

pub async fn latest(State(app): State<St>, Path(file): Path<String>, request: Request) -> Res<Response> {
    let root = root(&app)?;
    let path = tokio::task::spawn_blocking({
        let file = file.clone();
        move || latest_file(&root, &file)
    })
    .await
    .map_err(|e| anyhow::anyhow!(e))?
    .ok_or_else(not_found)?;
    serve(path, &file, SHORT, request).await
}

pub async fn file(State(app): State<St>, Path((version, target, file)): Path<(String, String, String)>, request: Request) -> Res<Response> {
    let path = release_file(&root(&app)?, &version, &target, &file).ok_or_else(not_found)?;
    serve(path, &file, IMMUTABLE, request).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("parallax-downloads-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("1.2.0/linux-x86_64")).unwrap();
        d
    }

    #[test]
    fn versioned_paths_reject_traversal() {
        let root = FsPath::new("/srv/downloads");
        assert_eq!(
            release_file(root, "1.2.0", "linux-x86_64", "parallaxd"),
            Some(PathBuf::from("/srv/downloads/1.2.0/linux-x86_64/parallaxd"))
        );
        for (v, t, f) in [
            ("..", "linux-x86_64", "parallaxd"),
            ("latest", "linux-x86_64", "parallaxd"),
            ("1.2.0", "..", "parallaxd"),
            ("1.2.0", "linux-x86_64", ".."),
            ("1.2.0", "linux-x86_64", "a/b"),
            ("1.2.0", "linux-x86_64", "..\\x"),
            ("1.2.0", "linux-x86_64", ".env"),
            ("1.2.0", "linux-x86_64", "%2e%2e"),
            ("", "linux-x86_64", "parallaxd"),
            ("1.2.0+x", "linux-x86_64", "parallaxd"),
        ] {
            assert_eq!(release_file(root, v, t, f), None, "{v}/{t}/{f}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn latest_follows_the_symlink() {
        let root = temp("link");
        std::os::unix::fs::symlink("1.2.0", root.join("latest")).unwrap();
        assert_eq!(latest_version(&root).as_deref(), Some("1.2.0"));
        assert_eq!(latest_file(&root, "manifest.json"), Some(root.join("1.2.0/manifest.json")));
        assert_eq!(latest_file(&root, "manifest.json.sig"), Some(root.join("1.2.0/manifest.json.sig")));
        assert_eq!(latest_file(&root, "manifest.json.p256.sig"), Some(root.join("1.2.0/manifest.json.p256.sig")));
        assert_eq!(latest_file(&root, "parallaxd"), None);
        std::fs::remove_file(root.join("latest")).unwrap();
        std::os::unix::fs::symlink("/etc", root.join("latest")).unwrap();
        assert_eq!(latest_version(&root), None);
        std::fs::remove_file(root.join("latest")).unwrap();
        std::os::unix::fs::symlink("../x", root.join("latest")).unwrap();
        assert_eq!(latest_version(&root), None);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn latest_from_a_file() {
        let root = temp("file");
        assert_eq!(latest_version(&root), None);
        std::fs::write(root.join("LATEST"), "1.2.0\n").unwrap();
        assert_eq!(latest_version(&root).as_deref(), Some("1.2.0"));
        std::fs::write(root.join("LATEST"), "../../etc\n").unwrap();
        assert_eq!(latest_version(&root), None);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn content_types() {
        assert_eq!(content_type("parallaxd.exe"), "application/vnd.microsoft.portable-executable");
        assert_eq!(content_type("manifest.json"), "application/json");
        assert_eq!(content_type("manifest.json.sig"), TEXT);
        assert_eq!(content_type("manifest.json.p256.sig"), TEXT);
        assert_eq!(content_type("SHA256SUMS"), TEXT);
        assert_eq!(content_type("parallax"), "application/octet-stream");
    }

    #[test]
    fn a_pinned_key_file_holds_one_key_or_none() {
        assert_eq!(pinned_key("# about\n# more\n"), "");
        assert_eq!(pinned_key("# about\r\n\r\nMFkw==\r\n"), "MFkw==");
    }

    #[test]
    fn scripts_point_at_this_server() {
        for text in [include_str!("../../../packaging/install.sh"), include_str!("../../../packaging/install.ps1")] {
            assert!(text.contains(SERVER_PLACEHOLDER));
            let s = script(text, "https://example.test");
            assert!(!s.contains(SERVER_PLACEHOLDER));
            assert!(!s.contains(RELEASE_PUBKEY_PLACEHOLDER));
            assert!(text.contains(P256_PUBKEY_PLACEHOLDER));
            assert!(!s.contains(P256_PUBKEY_PLACEHOLDER));
            assert!(s.contains("https://example.test"));
        }
    }

    #[test]
    fn install_page_requires_a_trusted_manifest_and_complete_artifacts() {
        use std::collections::BTreeMap;
        use parallax_core::update::{FileInfo, Manifest, SigningKey, Target, sha256_hex, sign};

        let dir = temp("install-ready");
        let key = SigningKey::from_bytes(&[9; 32]);
        let files = binaries("linux-x86_64").into_iter().map(|name| {
            std::fs::write(dir.join("1.2.0/linux-x86_64").join(&name), b"fixture").unwrap();
            (name, FileInfo { sha256: sha256_hex(b"fixture"), size: 7 })
        }).collect();
        let manifest = Manifest {
            version: "1.2.0".into(),
            published_at: "2026-11-28T00:00:00Z".into(),
            expires_at: None,
            targets: BTreeMap::from([("linux-x86_64".into(), Target { files })]),
        }.to_bytes();
        std::fs::write(dir.join("LATEST"), "1.2.0\n").unwrap();
        std::fs::write(dir.join("1.2.0").join(MANIFEST), &manifest).unwrap();
        std::fs::write(dir.join("1.2.0").join(SIGNATURE), sign(&manifest, &key)).unwrap();

        assert!(install_release(&dir, &[]).is_none());
        let ready = install_release(&dir, &[key.verifying_key()]).unwrap();
        assert_eq!(ready.version, "1.2.0");
        assert!(ready.linux);
        assert!(!ready.windows && !ready.macos);
        std::fs::remove_file(dir.join("1.2.0/linux-x86_64/parallaxd")).unwrap();
        assert!(install_release(&dir, &[key.verifying_key()]).is_none());
        let _ = std::fs::remove_dir_all(dir);
    }
}
