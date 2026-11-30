use std::env;
use std::path::PathBuf;

use super::update;

#[test]
#[ignore = "run by tracker/tests/update-rehearsal.ps1 with an isolated server and install folder"]
fn automatic_worker_check_installs_without_interactive_input() {
    assert!(
        update::RELEASE_PUBKEY.is_some(),
        "the rehearsal build must pin its throwaway public key"
    );
    let install_dir =
        PathBuf::from(env::var("PARALLAX_REHEARSAL_INSTALL_DIR").expect("install dir"));
    let data_dir = PathBuf::from(env::var("PARALLAX_REHEARSAL_DATA_DIR").expect("data dir"));
    assert!(
        install_dir.starts_with(env::temp_dir()),
        "install must stay in the OS temp directory"
    );
    assert!(
        data_dir.starts_with(env::temp_dir()),
        "data must stay in the OS temp directory"
    );
    assert!(
        env::var("PARALLAX_SERVER").is_ok(),
        "the local rehearsal server must be configured"
    );
    assert!(
        !data_dir.join("account.json").exists(),
        "saved account server would override PARALLAX_SERVER"
    );
    std::fs::create_dir_all(&data_dir).unwrap();

    let status = super::status::shared();
    let installed = super::check(&data_dir, &install_dir, "windows-x86_64", &status, false).unwrap();
    assert_eq!(installed.as_deref(), Some("9.9.2"));
    assert_eq!(
        update::installed_version(&install_dir.join("parallaxd.exe"))
            .unwrap()
            .to_string(),
        "9.9.2"
    );
    assert!(!update::staging_dir(&install_dir).exists());
    println!("PASS daemon automatic worker check/install path updated the sandbox to 9.9.2 without prompting");
}
