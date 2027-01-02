use super::gen::*;
use super::{purge_folder, safe_to_purge};
use std::fs;
use std::path::Path;

#[test]
fn systemd_unit_restarts_on_failure_and_exit_75() {
    let u = systemd_unit(Path::new("/home/a b/.local/bin/parallaxd"));
    assert!(u.contains("ExecStart=\"/home/a b/.local/bin/parallaxd\"\n"));
    assert!(u.contains("\nRestart=on-failure\n"));
    assert!(u.contains("\nRestartSec=5\n"));
    assert!(u.contains("\nRestartForceExitStatus=75\n"));
    assert!(u.contains("\nWantedBy=default.target\n"));
    let odd = systemd_unit(Path::new("/home/x\"%$\\/parallaxd"));
    assert!(
        odd.contains(r#"ExecStart="/home/x\"%%$$\\/parallaxd""#),
        "{odd}"
    );
}

#[test]
fn desktop_entry_quotes_the_path() {
    let d = desktop_entry(Path::new("/home/a b/.local/bin/parallaxd"));
    assert!(d.starts_with("[Desktop Entry]\nType=Application\n"));
    assert!(d.contains("\nExec=\"/home/a b/.local/bin/parallaxd\"\n"));
    let odd = desktop_entry(Path::new("/home/$x%/parallaxd"));
    assert!(odd.contains(r#"Exec="/home/\\$x%%/parallaxd""#), "{odd}");
}

#[test]
fn launch_agent_stays_quit_but_restarts_after_crashes() {
    let p = launch_agent(
        Path::new("/Users/a&b/bin/parallaxd"),
        Path::new("/tmp/x.log"),
    );
    assert!(p.contains("<string>/Users/a&amp;b/bin/parallaxd</string>"));
    assert!(p.contains("<key>Label</key><string>dev.parallax.parallaxd</string>"));
    assert!(p.contains("<key>KeepAlive</key><dict><key>SuccessfulExit</key><false/></dict>"));
    assert!(p.contains("<key>StandardErrorPath</key><string>/tmp/x.log</string>"));
    assert!(p.contains("<key>StandardOutPath</key><string>/tmp/x.log</string>"));
}

#[test]
fn windows_task_restarts_parallaxd_without_limits() {
    let t = keep_running_task(Path::new(r"C:\Users\a&b\parallaxd.exe"), r"PC\a<b");
    assert!(t.contains(r"<Command>C:\Users\a&amp;b\parallaxd.exe</Command><Arguments>--keep-alive</Arguments>"));
    assert!(t.contains(r"<UserId>PC\a&lt;b</UserId>"));
    assert!(t.contains("<Interval>PT5M</Interval>"));
    // Task Scheduler would otherwise end parallaxd after 3 days, or not start it on battery.
    assert!(t.contains("<ExecutionTimeLimit>PT0S</ExecutionTimeLimit>"));
    assert!(t.contains("<DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>"));
    assert!(t.contains("<StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>"));
}

#[test]
fn windows_registry_values() {
    let dir = Path::new(r"C:\Users\a b\AppData\Local\Programs\Parallax");
    assert_eq!(
        run_value(&dir.join("parallaxd.exe")),
        format!("\"{}\"", dir.join("parallaxd.exe").display())
    );
    let v = uninstall_values(dir, "1.2.3", 9000);
    let get = |k: &str| v.iter().find(|(n, _)| *n == k).map(|(_, v)| v).unwrap();
    assert_eq!(get("DisplayName"), &RegValue::Str("Parallax".into()));
    assert_eq!(get("DisplayVersion"), &RegValue::Str("1.2.3".into()));
    assert_eq!(get("Publisher"), &RegValue::Str("Parallax".into()));
    assert_eq!(
        get("InstallLocation"),
        &RegValue::Str(dir.display().to_string())
    );
    assert_eq!(
        get("DisplayIcon"),
        &RegValue::Str(format!("\"{}\",0", dir.join("parallaxd.exe").display()))
    );
    assert_eq!(
        get("UninstallString"),
        &RegValue::Str(format!(
            "\"{}\" uninstall",
            dir.join("parallax.exe").display()
        ))
    );
    assert_eq!(get("NoModify"), &RegValue::Dword(1));
    assert_eq!(get("NoRepair"), &RegValue::Dword(1));
    assert_eq!(get("EstimatedSize"), &RegValue::Dword(9000));
    assert!(UNINSTALL_KEY.ends_with(r"\Uninstall\Parallax") && RUN_KEY.ends_with(r"\Run"));
}

fn expand(s: &str) -> String {
    s.replace("%LOCALAPPDATA%", r"C:\Users\a\AppData\Local")
}

const DIR: &str = r"C:\Users\a\AppData\Local\Programs\Parallax";

#[test]
fn windows_path_gets_the_install_folder_once() {
    assert_eq!(path_with("", DIR, expand), Some(DIR.to_string()));
    assert_eq!(
        path_with(r"C:\bin;D:\tools", DIR, expand),
        Some(format!(r"C:\bin;D:\tools;{DIR}"))
    );
    assert_eq!(
        path_with(r"C:\bin;", DIR, expand),
        Some(format!(r"C:\bin;{DIR};"))
    );
    assert_eq!(path_with(&format!(r"C:\bin;{DIR}"), DIR, expand), None);
    assert_eq!(
        path_with(&format!(r"C:\bin;{DIR}\"), DIR, expand),
        None,
        "trailing backslash"
    );
    assert_eq!(
        path_with(
            r"C:\bin;c:\users\A\appdata\local\programs\parallax",
            DIR,
            expand
        ),
        None,
        "case"
    );
    assert_eq!(
        path_with(r"C:\bin;%LOCALAPPDATA%\Programs\Parallax", DIR, expand),
        None,
        "variables"
    );
    assert_eq!(
        path_with(&format!(r#"C:\bin;"{DIR}""#), DIR, expand),
        None,
        "quoted"
    );
    assert!(
        path_with(&format!(r"C:\bin;{DIR}2"), DIR, expand).is_some(),
        "a longer name is another folder"
    );
}

#[test]
fn windows_path_loses_only_the_install_folder() {
    assert_eq!(
        path_without(&format!(r"C:\bin;{DIR};D:\tools"), DIR, expand),
        Some(r"C:\bin;D:\tools".to_string())
    );
    assert_eq!(
        path_without(&format!("{DIR};C:\\bin"), DIR, expand),
        Some(r"C:\bin".to_string())
    );
    assert_eq!(
        path_without(&format!(r"C:\bin;{DIR}"), DIR, expand),
        Some(r"C:\bin".to_string())
    );
    assert_eq!(path_without(DIR, DIR, expand), Some(String::new()));
    assert_eq!(
        path_without(r"%LOCALAPPDATA%\Programs\Parallax\;C:\bin;", DIR, expand),
        Some(r"C:\bin;".to_string())
    );
    assert_eq!(path_without(r"C:\bin;;D:\tools", DIR, expand), None);
    assert_eq!(path_without("", DIR, expand), None);
    let added = path_with(r"C:\bin;%SystemRoot%", DIR, expand).unwrap();
    assert_eq!(
        path_without(&added, DIR, expand),
        Some(r"C:\bin;%SystemRoot%".to_string())
    );
    let added = path_with(r"C:\bin;%SystemRoot%;", DIR, expand).unwrap();
    assert_eq!(
        path_without(&added, DIR, expand),
        Some(r"C:\bin;%SystemRoot%;".to_string()),
        "a closing semicolon stays"
    );
}

#[test]
fn path_line_is_quoted_and_relative_to_home() {
    let home = Path::new("/Users/a b");
    let mac = Path::new("/Users/a b/Library/Application Support/Parallax/bin");
    assert_eq!(
        path_line(mac, home, false),
        r#"export PATH="$HOME/Library/Application Support/Parallax/bin:$PATH" # parallax"#
    );
    assert_eq!(
        path_line(mac, home, true),
        r#"fish_add_path -g "$HOME/Library/Application Support/Parallax/bin" # parallax"#
    );
    assert_eq!(
        path_line(Path::new("/Users/a b/.local/bin"), home, false),
        r#"export PATH="$HOME/.local/bin:$PATH" # parallax"#
    );
    assert_eq!(
        path_line(Path::new("/opt/k$x"), home, false),
        r#"export PATH="/opt/k\$x:$PATH" # parallax"#
    );
}

#[test]
fn startup_files_follow_the_shell() {
    let home = Path::new("/h");
    let files = |shell, mac| startup_files(shell, home, mac);
    assert_eq!(
        files("/usr/bin/zsh", false),
        vec![(home.join(".zshrc"), false)]
    );
    assert_eq!(
        files("/bin/bash", false),
        vec![(home.join(".bashrc"), false)]
    );
    assert_eq!(
        files("/bin/bash", true),
        vec![
            (home.join(".bashrc"), false),
            (home.join(".bash_profile"), false)
        ]
    );
    assert_eq!(
        files("/opt/homebrew/bin/fish", true),
        vec![(home.join(".config/fish/conf.d/parallax.fish"), true)]
    );
    assert!(files("/usr/bin/nu", false).is_empty());
    assert!(files("", false).is_empty());
}

#[test]
fn rc_add_is_idempotent_and_keeps_the_rest() {
    let line = "export PATH=\"$HOME/.local/bin:$PATH\" # parallax";
    assert_eq!(rc_add("", line), Some(format!("{line}\n")));
    let once = rc_add("alias a=b\nexport X=1\n", line).unwrap();
    assert_eq!(once, format!("alias a=b\nexport X=1\n{line}\n"));
    assert_eq!(rc_add(&once, line), None);
    assert_eq!(
        rc_add("alias a=b", line),
        Some(format!("alias a=b\n{line}\n")),
        "no trailing newline"
    );
    assert_eq!(rc_add(&format!("{line}\r\n"), line), None, "a CRLF file");
}

#[test]
fn rc_remove_takes_only_our_line() {
    let line = "export PATH=\"$HOME/.local/bin:$PATH\" # parallax";
    let other = "export PATH=\"$HOME/.local/bin:$PATH\"";
    assert_eq!(rc_remove("", line), None);
    assert_eq!(rc_remove("alias a=b\n", line), None);
    assert_eq!(
        rc_remove(&format!("a\n{line}\nb\n"), line),
        Some("a\nb\n".to_string())
    );
    assert_eq!(rc_remove(&format!("{line}\n"), line), Some(String::new()));
    assert_eq!(
        rc_remove(&format!("a\n{line}"), line),
        Some("a\n".to_string()),
        "last line without newline"
    );
    assert_eq!(
        rc_remove(&format!("a\r\n{line}\r\nb"), line),
        Some("a\r\nb".to_string())
    );
    assert_eq!(
        rc_remove(&format!("{other}\n{line}\n"), line),
        Some(format!("{other}\n")),
        "a user's own line stays"
    );
    let base = "# mine\n\nexport A=1\n";
    assert_eq!(
        rc_remove(&rc_add(base, line).unwrap(), line),
        Some(base.to_string())
    );
}

#[cfg(not(windows))]
#[test]
fn shell_files_are_edited_on_disk() {
    use super::onpath::{add_in, remove_in};
    use std::ffi::OsString;

    let home = std::env::temp_dir().join(format!("parallax-onpath-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    let dir = home.join("Library/Application Support/Parallax/bin");
    let line = r#"export PATH="$HOME/Library/Application Support/Parallax/bin:$PATH" # parallax"#;
    let rc = home.join(".bashrc");
    let profile = home.join(".bash_profile");
    std::fs::write(&rc, "alias a=b").unwrap();

    let elsewhere = Some(OsString::from("/usr/bin:/bin"));
    let msg = add_in(&dir, &home, "/bin/bash", true, elsewhere.clone())
        .unwrap()
        .unwrap();
    assert!(
        msg.contains("~/.bashrc and ~/.bash_profile") && msg.contains("new terminal"),
        "{msg}"
    );
    assert_eq!(
        std::fs::read_to_string(&rc).unwrap(),
        format!("alias a=b\n{line}\n")
    );
    assert_eq!(
        std::fs::read_to_string(&profile).unwrap(),
        format!("{line}\n")
    );
    assert_eq!(
        add_in(&dir, &home, "/bin/bash", true, elsewhere.clone()).unwrap(),
        None,
        "second install"
    );

    let on_path = std::env::join_paths(["/usr/bin", dir.to_str().unwrap()]).unwrap();
    let fish = add_in(&dir, &home, "/usr/bin/fish", true, Some(on_path)).unwrap();
    assert_eq!(fish, None, "already on PATH");
    assert!(!home.join(".config").exists());

    let fish = add_in(&dir, &home, "/usr/bin/fish", true, elsewhere.clone())
        .unwrap()
        .unwrap();
    assert!(
        fish.contains("~/.config/fish/conf.d/parallax.fish"),
        "{fish}"
    );
    let unknown = add_in(&dir, &home, "/usr/bin/nu", true, elsewhere)
        .unwrap()
        .unwrap();
    assert!(unknown.ends_with(line), "{unknown}");

    remove_in(&dir, &home).unwrap();
    assert_eq!(std::fs::read_to_string(&rc).unwrap(), "alias a=b\n");
    assert!(!profile.exists() && !home.join(".config/fish/conf.d/parallax.fish").exists());
    remove_in(&dir, &home).unwrap();
    let _ = std::fs::remove_dir_all(&home);
}

#[cfg(unix)]
#[test]
fn a_macos_bash_user_keeps_their_profile_and_a_linked_file_stays_a_link() {
    use super::onpath::{add_in, remove_in};
    use std::os::unix::fs::PermissionsExt;

    let home = std::env::temp_dir().join(format!("parallax-onpath-profile-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(home.join("dotfiles")).unwrap();
    let dir = home.join("bin");
    let line = r#"export PATH="$HOME/bin:$PATH" # parallax"#;
    let real = home.join("dotfiles/profile");
    std::fs::write(&real, "export MINE=1\n").unwrap();
    std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o600)).unwrap();
    std::os::unix::fs::symlink(&real, home.join(".profile")).unwrap();

    let msg = add_in(&dir, &home, "/bin/bash", true, None)
        .unwrap()
        .unwrap();
    assert!(msg.contains("~/.bashrc and ~/.profile"), "{msg}");
    assert!(!home.join(".bash_profile").exists());
    assert_eq!(
        std::fs::read_to_string(&real).unwrap(),
        format!("export MINE=1\n{line}\n")
    );

    remove_in(&dir, &home).unwrap();
    assert_eq!(std::fs::read_to_string(&real).unwrap(), "export MINE=1\n");
    assert!(std::fs::symlink_metadata(home.join(".profile"))
        .unwrap()
        .file_type()
        .is_symlink());
    assert_eq!(
        std::fs::metadata(&real).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert!(!home.join(".bashrc").exists());
    let names: Vec<_> = std::fs::read_dir(home.join("dotfiles"))
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(names, ["profile"]);
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn a_failed_windows_style_replacement_restores_the_installed_file() {
    let dir = std::env::temp_dir().join(format!("parallax-place-retry-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (tmp, dest) = (dir.join("new.exe"), dir.join("parallax.exe"));
    std::fs::write(&tmp, b"new binary").unwrap();
    std::fs::write(&dest, b"old binary").unwrap();
    let attempts = std::cell::Cell::new(0);
    let result = super::replace_staged_with(&tmp, &dest, std::time::Duration::ZERO, |from, to| {
        if from == tmp && to == dest {
            attempts.set(attempts.get() + 1);
            return Err(std::io::Error::other("simulated sharing violation"));
        }
        std::fs::rename(from, to)
    });
    assert!(result.is_err());
    assert_eq!(attempts.get(), 10);
    assert_eq!(std::fs::read(&dest).unwrap(), b"old binary");
    assert!(!dest.with_extension("old").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn purging_deletes_that_folder_and_never_follows_a_link() {
    let root = std::env::temp_dir().join(format!("parallax-purge-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let app = root.join("app.parallax.desktop");
    let recordings = app.join("recordings");
    let elsewhere = root.join("elsewhere");
    fs::create_dir_all(recordings.join("footage")).unwrap();
    fs::create_dir_all(&elsewhere).unwrap();
    fs::write(recordings.join("footage").join("1.bin"), "x").unwrap();
    fs::write(app.join("window.json"), "x").unwrap();
    fs::write(elsewhere.join("keep.txt"), "x").unwrap();
    link(&elsewhere, &recordings.join("inside"));

    assert!(purge_folder(&recordings).unwrap());
    assert!(!recordings.exists());
    assert!(app.join("window.json").exists() && elsewhere.join("keep.txt").exists());
    assert!(!purge_folder(&recordings).unwrap());

    link(&elsewhere, &recordings);
    let refused = purge_folder(&recordings).unwrap_err().to_string();
    assert!(refused.contains("is a link"), "{refused}");
    assert!(elsewhere.join("keep.txt").exists());
    fs::remove_dir(&recordings).or_else(|_| fs::remove_file(&recordings)).unwrap();
    fs::remove_dir_all(root).unwrap();
}

/// A junction on Windows, which needs no special right, and a symlink elsewhere.
fn link(to: &Path, at: &Path) {
    #[cfg(windows)]
    {
        use std::process::{Command, Stdio};
        let made = Command::new("cmd").args(["/C", "mklink", "/J"]).arg(at).arg(to).stdout(Stdio::null()).status();
        assert!(made.unwrap().success());
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(to, at).unwrap();
}

#[test]
fn a_data_folder_that_holds_the_home_folder_is_never_purged() {
    let home = std::env::temp_dir().join("someone");
    let home = Some(home.as_path());
    let data = std::env::temp_dir().join("someone").join("data");
    assert!(safe_to_purge(&data, home));
    assert!(!safe_to_purge(&std::env::temp_dir().join("someone"), home));
    assert!(!safe_to_purge(&std::env::temp_dir(), home));
    assert!(!safe_to_purge(Path::new("."), home));
    assert!(!safe_to_purge(Path::new("data"), home));
}
