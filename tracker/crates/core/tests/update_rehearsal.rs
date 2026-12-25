#![cfg(all(windows, feature = "client"))]

use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

use parallax_core::update::{self, Client};

fn required(name: &str) -> String {
    env::var(name).unwrap_or_else(|_| panic!("{name} must be set by tests/update-rehearsal.ps1"))
}

fn paths() -> (String, String, PathBuf) {
    let server = required("PARALLAX_REHEARSAL_SERVER");
    let pubkey = required("PARALLAX_REHEARSAL_PUBKEY");
    let install_dir = PathBuf::from(required("PARALLAX_REHEARSAL_INSTALL_DIR"));
    assert!(
        install_dir.starts_with(env::temp_dir()),
        "rehearsal install must stay in the OS temp directory"
    );
    (server, pubkey, install_dir)
}

fn client(server: &str, pubkey: &str) -> Client {
    Client::with_keys(server, vec![update::parse_key(pubkey).unwrap()]).unwrap()
}

fn assert_version(dir: &Path, version: &str) {
    assert_eq!(
        update::installed_version(&dir.join("parallaxd.exe"))
            .unwrap()
            .to_string(),
        version
    );
    for (name, expected) in [
        ("parallax.exe", format!("parallax {version}")),
        ("parallaxd.exe", format!("parallaxd {version}")),
    ] {
        let output = Command::new(dir.join(name))
            .arg("--version")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{name} --version exited with {}",
            output.status
        );
        assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), expected);
    }
}

#[test]
#[ignore = "run by tracker/tests/update-rehearsal.ps1 with isolated fake releases"]
fn signed_local_release_rehearsal_scenario() {
    let (server, pubkey, install_dir) = paths();
    let current = env::var("PARALLAX_REHEARSAL_SCENARIO").expect("scenario must be set");
    let client = client(&server, &pubkey);
    let data = client.latest();
    match current.as_str() {
        "check" => {
            let release = data.unwrap();
            assert_eq!(release.version.to_string(), "9.9.2");
            assert_eq!(
                release
                    .newer_than("9.9.1")
                    .unwrap()
                    .map(ToString::to_string)
                    .as_deref(),
                Some("9.9.2")
            );
            assert_version(&install_dir, "9.9.1");
            println!("PASS signed manifest reports 9.9.2 newer than sandbox install 9.9.1");
        }
        "bad-signature" => {
            let error = data.unwrap_err();
            assert!(format!("{error:#}").contains("not signed"), "{error:#}");
            assert_version(&install_dir, "9.9.1");
            println!("PASS invalid signature rejected; sandbox install remains runnable");
        }
        "tampered-binary" => {
            let release = data.unwrap();
            let error = client
                .install(&release, "windows-x86_64", &install_dir)
                .unwrap_err();
            assert!(format!("{error:#}").contains("checksum"), "{error:#}");
            assert_version(&install_dir, "9.9.1");
            assert!(!update::staging_dir(&install_dir).exists());
            println!("PASS tampered binary rejected before swap; prior binaries still run");
        }
        "interrupted" => {
            let release = data.unwrap();
            let error = client
                .install(&release, "windows-x86_64", &install_dir)
                .unwrap_err();
            assert!(format!("{error:#}").contains("stopped early"), "{error:#}");
            assert_version(&install_dir, "9.9.1");
            assert!(!update::staging_dir(&install_dir).exists());
            println!(
                "PASS short download rejected; prior binaries still run and staging is removed"
            );
        }
        "install" => {
            let release = data.unwrap();
            assert_eq!(release.version.to_string(), "9.9.2");
            client
                .install(&release, "windows-x86_64", &install_dir)
                .unwrap();
            assert_version(&install_dir, "9.9.2");
            println!("PASS signed update installed; both sandbox binaries report 9.9.2");
        }
        "rollback" => {
            let release = data.unwrap();
            assert_eq!(release.version.to_string(), "9.9.1");
            assert_eq!(release.newer_than("9.9.2").unwrap(), None);
            assert_version(&install_dir, "9.9.2");
            println!(
                "PASS replayed older signed manifest is not an update; 9.9.2 remains installed"
            );
        }
        other => panic!("unknown rehearsal scenario {other:?}"),
    }
}
