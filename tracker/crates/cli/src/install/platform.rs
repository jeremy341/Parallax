use super::*;

#[allow(dead_code)]
pub(super) mod gen {
    use std::path::{Path, PathBuf};

    use parallax_core::paths;

    pub fn systemd_unit(daemon: &Path) -> String {
        let path = daemon
            .display()
            .to_string()
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('%', "%%")
            .replace('$', "$$");
        format!(
            "[Unit]\nDescription=Parallax focus time tracker\n\n\
             [Service]\nExecStart=\"{path}\"\nRestart=on-failure\nRestartSec=5\nRestartForceExitStatus=75\n\n\
             [Install]\nWantedBy=default.target\n"
        )
    }

    pub fn desktop_entry(daemon: &Path) -> String {
        let mut quoted = String::new();
        for c in daemon.display().to_string().chars() {
            if matches!(c, '"' | '`' | '$' | '\\') {
                quoted.push('\\');
            }
            quoted.push(c);
        }
        let exec = quoted.replace('\\', "\\\\").replace('%', "%%");
        format!(
            "[Desktop Entry]\nType=Application\nName=Parallax\nComment=Parallax focus time tracker\n\
             Exec=\"{exec}\"\nTerminal=false\nNoDisplay=true\nX-GNOME-Autostart-enabled=true\n"
        )
    }

    fn xml(s: &str) -> String {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    }

    pub fn launch_agent(daemon: &Path, log: &Path) -> String {
        let log = xml(&log.display().to_string());
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
             <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
             <plist version=\"1.0\">\n<dict>\n\
             \t<key>Label</key><string>{}</string>\n\
             \t<key>ProgramArguments</key><array><string>{}</string></array>\n\
             \t<key>RunAtLoad</key><true/>\n\
             \t<key>KeepAlive</key><dict><key>SuccessfulExit</key><false/></dict>\n\
             \t<key>ProcessType</key><string>Background</string>\n\
             \t<key>StandardOutPath</key><string>{log}</string>\n\
             \t<key>StandardErrorPath</key><string>{log}</string>\n\
             </dict>\n</plist>\n",
            paths::LAUNCHD_LABEL,
            xml(&daemon.display().to_string()),
        )
    }

    #[derive(Debug, PartialEq)]
    pub enum RegValue {
        Str(String),
        Expand(String),
        Dword(u32),
    }

    pub const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    pub const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Parallax";
    pub const ENV_KEY: &str = "Environment";
    pub const PATH_MARK: &str = "# parallax";

    pub fn run_value(daemon: &Path) -> String {
        format!("\"{}\"", daemon.display())
    }

    /// A task that looks every 5 minutes and starts a parallaxd which stopped without being quit. Windows' Run key
    /// only starts it at sign-in. No time limit and no battery rules: the task's process is parallaxd itself.
    pub fn keep_running_task(daemon: &Path, user: &str) -> String {
        format!(
            r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo><Description>Starts Parallax again if it stopped without being quit.</Description></RegistrationInfo>
  <Triggers>
    <TimeTrigger>
      <Repetition><Interval>PT5M</Interval><StopAtDurationEnd>false</StopAtDurationEnd></Repetition>
      <StartBoundary>2020-01-01T00:00:00</StartBoundary>
    </TimeTrigger>
  </Triggers>
  <Principals>
    <Principal id="Author"><UserId>{user}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
  </Settings>
  <Actions Context="Author"><Exec><Command>{daemon}</Command><Arguments>--keep-alive</Arguments></Exec></Actions>
</Task>
"#,
            user = xml(user),
            daemon = xml(&daemon.display().to_string()),
        )
    }

    pub fn uninstall_values(
        dir: &Path,
        version: &str,
        size_kb: u32,
    ) -> Vec<(&'static str, RegValue)> {
        use RegValue::{Dword, Str};
        vec![
            ("DisplayName", Str("Parallax".into())),
            ("DisplayVersion", Str(version.into())),
            ("Publisher", Str("Parallax".into())),
            ("InstallLocation", Str(dir.display().to_string())),
            (
                "DisplayIcon",
                Str(format!("\"{}\",0", dir.join("parallaxd.exe").display())),
            ),
            (
                "UninstallString",
                Str(format!(
                    "\"{}\" uninstall",
                    dir.join("parallax.exe").display()
                )),
            ),
            ("NoModify", Dword(1)),
            ("NoRepair", Dword(1)),
            ("EstimatedSize", Dword(size_kb)),
        ]
    }

    fn same_entry(entry: &str, dir: &str, expand: &impl Fn(&str) -> String) -> bool {
        let entry = entry.trim();
        if entry.is_empty() {
            return false;
        }
        let norm = |s: &str| {
            s.trim()
                .trim_matches('"')
                .trim_end_matches(['\\', '/'])
                .to_lowercase()
        };
        let entry = if entry.contains('%') {
            expand(entry)
        } else {
            entry.to_string()
        };
        norm(&entry) == norm(dir)
    }

    /// The Windows PATH value with `dir` added, or None when it is already there.
    pub fn path_with(existing: &str, dir: &str, expand: impl Fn(&str) -> String) -> Option<String> {
        if existing.split(';').any(|e| same_entry(e, dir, &expand)) {
            return None;
        }
        if existing.trim().is_empty() {
            return Some(dir.to_string());
        }
        Some(if existing.ends_with(';') {
            format!("{existing}{dir};")
        } else {
            format!("{existing};{dir}")
        })
    }

    /// The Windows PATH value without `dir`, or None when it was not there.
    pub fn path_without(
        existing: &str,
        dir: &str,
        expand: impl Fn(&str) -> String,
    ) -> Option<String> {
        let parts: Vec<&str> = existing.split(';').collect();
        let kept: Vec<&str> = parts
            .iter()
            .copied()
            .filter(|e| !same_entry(e, dir, &expand))
            .collect();
        (kept.len() != parts.len()).then(|| kept.join(";"))
    }

    /// Relative to `$HOME` when `dir` is under it, and quoted because the macOS folder has a space.
    pub fn path_line(dir: &Path, home: &Path, fish: bool) -> String {
        let escape = |s: &str| {
            let mut out = String::new();
            for c in s.chars() {
                if matches!(c, '"' | '\\' | '$') || (c == '`' && !fish) {
                    out.push('\\');
                }
                out.push(c);
            }
            out
        };
        let target = match dir.strip_prefix(home) {
            Ok(rel) => format!("$HOME/{}", escape(&rel.display().to_string())),
            Err(_) => escape(&dir.display().to_string()),
        };
        if fish {
            format!("fish_add_path -g \"{target}\" {PATH_MARK}")
        } else {
            format!("export PATH=\"{target}:$PATH\" {PATH_MARK}")
        }
    }

    // A login bash (every macOS terminal) reads only the first of these that exists, so a new ~/.bash_profile beside
    // someone's ~/.profile would switch that one off.
    const BASH_LOGIN: [&str; 3] = [".bash_profile", ".bash_login", ".profile"];

    /// Every file `startup_files` can name.
    pub fn all_startup_files(home: &Path) -> Vec<(PathBuf, bool)> {
        let mut files: Vec<(PathBuf, bool)> = [".zshrc", ".bashrc"]
            .iter()
            .chain(&BASH_LOGIN)
            .map(|f| (home.join(f), false))
            .collect();
        files.push((home.join(".config/fish/conf.d/parallax.fish"), true));
        files
    }

    /// The startup files for `shell` (a name or a $SHELL path) and whether each one takes fish syntax.
    /// Empty for a shell Parallax doesn't know.
    pub fn startup_files(shell: &str, home: &Path, macos: bool) -> Vec<(PathBuf, bool)> {
        match Path::new(shell.trim()).file_name().and_then(|n| n.to_str()) {
            Some("zsh") => vec![(home.join(".zshrc"), false)],
            Some("bash") if macos => {
                let login = BASH_LOGIN.iter().map(|f| home.join(f)).find(|f| f.exists());
                vec![
                    (home.join(".bashrc"), false),
                    (login.unwrap_or_else(|| home.join(BASH_LOGIN[0])), false),
                ]
            }
            Some("bash") => vec![(home.join(".bashrc"), false)],
            Some("fish") => vec![(home.join(".config/fish/conf.d/parallax.fish"), true)],
            _ => Vec::new(),
        }
    }

    /// The file with `line` appended, or None when it already has it.
    pub fn rc_add(content: &str, line: &str) -> Option<String> {
        if content.lines().any(|l| l == line) {
            return None;
        }
        let gap = if content.is_empty() || content.ends_with('\n') {
            ""
        } else {
            "\n"
        };
        Some(format!("{content}{gap}{line}\n"))
    }

    /// The file without the lines equal to `line`, or None when it has none.
    pub fn rc_remove(content: &str, line: &str) -> Option<String> {
        let is_ours = |l: &&str| l.trim_end_matches(['\n', '\r']) == line;
        let lines: Vec<&str> = content.split_inclusive('\n').collect();
        let kept: String = lines.iter().filter(|l| !is_ours(l)).copied().collect();
        (kept.len() != content.len()).then_some(kept)
    }
}

#[cfg(windows)]
mod reg {
    use std::io;
    use std::ptr::{null, null_mut};

    use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
    use windows_sys::Win32::System::Environment::ExpandEnvironmentStringsW;
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegDeleteKeyValueW, RegDeleteKeyW, RegDeleteTreeW,
        RegGetValueW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_WRITE, REG_DWORD, REG_EXPAND_SZ,
        REG_OPTION_NON_VOLATILE, REG_SZ, RRF_NOEXPAND, RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_SZ,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE,
    };

    use super::gen::RegValue;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    fn check(rc: u32) -> io::Result<()> {
        if rc == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(io::Error::from_raw_os_error(rc as i32))
        }
    }

    pub fn set(key: &str, values: &[(&str, RegValue)]) -> io::Result<()> {
        let mut h: HKEY = null_mut();
        let key = wide(key);
        check(unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                0,
                null(),
                REG_OPTION_NON_VOLATILE,
                KEY_WRITE,
                null(),
                &mut h,
                null_mut(),
            )
        })?;
        let result = values.iter().try_for_each(|(name, value)| {
            let name = wide(name);
            check(match value {
                RegValue::Str(s) => {
                    let data = wide(s);
                    unsafe {
                        RegSetValueExW(
                            h,
                            name.as_ptr(),
                            0,
                            REG_SZ,
                            data.as_ptr().cast(),
                            (data.len() * 2) as u32,
                        )
                    }
                }
                RegValue::Expand(s) => {
                    let data = wide(s);
                    unsafe {
                        RegSetValueExW(
                            h,
                            name.as_ptr(),
                            0,
                            REG_EXPAND_SZ,
                            data.as_ptr().cast(),
                            (data.len() * 2) as u32,
                        )
                    }
                }
                RegValue::Dword(d) => unsafe {
                    RegSetValueExW(h, name.as_ptr(), 0, REG_DWORD, (d as *const u32).cast(), 4)
                },
            })
        });
        unsafe { RegCloseKey(h) };
        result
    }

    pub fn get(key: &str, name: &str) -> Option<String> {
        let (key, name) = (wide(key), wide(name));
        let mut len = 0u32;
        let rc = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                RRF_RT_REG_SZ,
                null_mut(),
                null_mut(),
                &mut len,
            )
        };
        if rc != ERROR_SUCCESS {
            return None;
        }
        let mut buf = vec![0u16; (len as usize).div_ceil(2)];
        let mut len = (buf.len() * 2) as u32;
        let rc = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                RRF_RT_REG_SZ,
                null_mut(),
                buf.as_mut_ptr().cast(),
                &mut len,
            )
        };
        if rc != ERROR_SUCCESS {
            return None;
        }
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Some(String::from_utf16_lossy(&buf[..end]))
    }

    /// The value as stored, with `%VARS%` left alone, and whether it is a REG_EXPAND_SZ. None when it isn't set.
    pub fn get_unexpanded(key: &str, name: &str) -> io::Result<Option<(String, bool)>> {
        let (key, name) = (wide(key), wide(name));
        let flags = RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ | RRF_NOEXPAND;
        let (mut len, mut kind) = (0u32, 0u32);
        match unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                flags,
                &mut kind,
                null_mut(),
                &mut len,
            )
        } {
            ERROR_FILE_NOT_FOUND => return Ok(None),
            rc => check(rc)?,
        }
        let mut buf = vec![0u16; (len as usize).div_ceil(2)];
        let mut len = (buf.len() * 2) as u32;
        check(unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                flags,
                &mut kind,
                buf.as_mut_ptr().cast(),
                &mut len,
            )
        })?;
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Ok(Some((
            String::from_utf16_lossy(&buf[..end]),
            kind == REG_EXPAND_SZ,
        )))
    }

    pub fn expand(s: &str) -> String {
        let src = wide(s);
        let need = unsafe { ExpandEnvironmentStringsW(src.as_ptr(), null_mut(), 0) };
        if need == 0 {
            return s.to_string();
        }
        let mut buf = vec![0u16; need as usize];
        let got = unsafe { ExpandEnvironmentStringsW(src.as_ptr(), buf.as_mut_ptr(), need) };
        if got == 0 || got > need {
            return s.to_string();
        }
        String::from_utf16_lossy(&buf[..got as usize - 1])
    }

    /// Tells open programs (Explorer, so new terminals) to reread the environment.
    pub fn broadcast_environment() {
        let env = wide("Environment");
        let mut result = 0usize;
        unsafe {
            SendMessageTimeoutW(
                HWND_BROADCAST,
                WM_SETTINGCHANGE,
                0,
                env.as_ptr() as isize,
                SMTO_ABORTIFHUNG,
                2000,
                &mut result,
            )
        };
    }

    pub fn delete_value(key: &str, name: &str) -> io::Result<()> {
        match unsafe {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), wide(name).as_ptr())
        } {
            ERROR_FILE_NOT_FOUND => Ok(()),
            rc => check(rc),
        }
    }

    pub fn delete_key(key: &str) -> io::Result<()> {
        let key = wide(key);
        match unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, key.as_ptr()) } {
            ERROR_SUCCESS | ERROR_FILE_NOT_FOUND => {}
            rc => check(rc)?,
        }
        match unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, key.as_ptr()) } {
            ERROR_FILE_NOT_FOUND => Ok(()),
            rc => check(rc),
        }
    }
}

#[cfg(windows)]
pub(super) mod os {
    use super::gen::{self, RegValue};
    use super::*;

    pub fn stop() {
        run("taskkill", &["/IM", "parallaxd.exe", "/F"]);
        thread::sleep(Duration::from_millis(500));
    }

    pub fn enable(daemon: &Path) -> Result<()> {
        reg::set(
            gen::RUN_KEY,
            &[("Parallax", RegValue::Str(gen::run_value(daemon)))],
        )
        .context("could not register Parallax to start when you log in")?;
        keep_running(daemon);
        write_entry(
            daemon.parent().context("bad install folder")?,
            env!("CARGO_PKG_VERSION"),
        )?;
        start(daemon, &[])
    }

    fn task_name() -> String {
        format!("Parallax keep running ({})", std::env::var("USERNAME").unwrap_or_default())
    }

    /// Without this task Parallax still works, it just stays closed until the next sign-in, so a refusal is only said.
    fn keep_running(daemon: &Path) {
        if let Err(e) = register_task(daemon) {
            println!("Could not set Parallax to start again if it stops ({e:#}).");
        }
    }

    fn register_task(daemon: &Path) -> Result<()> {
        let user = format!(
            "{}\\{}",
            std::env::var("USERDOMAIN").context("no USERDOMAIN")?,
            std::env::var("USERNAME").context("no USERNAME")?
        );
        // schtasks reads the file as UTF-16.
        let bytes: Vec<u8> = std::iter::once(0xfeffu16)
            .chain(gen::keep_running_task(daemon, &user).encode_utf16())
            .flat_map(u16::to_le_bytes)
            .collect();
        let file = daemon.with_file_name("keep-running.xml");
        fs::write(&file, bytes).with_context(|| format!("writing {}", file.display()))?;
        let ok = run("schtasks", &["/Create", "/F", "/TN", &task_name(), "/XML", &file.to_string_lossy()]);
        let _ = fs::remove_file(&file);
        anyhow::ensure!(ok, "Task Scheduler refused the task");
        Ok(())
    }

    fn write_entry(dir: &Path, version: &str) -> Result<()> {
        let size: u64 = ["parallax.exe", "parallaxd.exe"]
            .iter()
            .filter_map(|n| fs::metadata(dir.join(n)).ok())
            .map(|m| m.len())
            .sum();
        let size_kb = u32::try_from(size / 1024).unwrap_or(u32::MAX);
        reg::set(
            gen::UNINSTALL_KEY,
            &gen::uninstall_values(dir, version, size_kb),
        )
        .context("could not add Parallax to Apps & features")
    }

    pub fn refresh_entry(version: &str) -> Result<()> {
        if reg::get(gen::UNINSTALL_KEY, "DisplayName").is_some() {
            let dir = install_dir()?;
            write_entry(&dir, version)?;
            // The updater runs this, so installs from before the task get it.
            keep_running(&dir.join("parallaxd.exe"));
        }
        Ok(())
    }

    pub fn disable() -> Result<()> {
        // Fails when there is no task, which is fine.
        run("schtasks", &["/Delete", "/F", "/TN", &task_name()]);
        reg::delete_value(gen::RUN_KEY, "Parallax")
            .context("could not remove Parallax from the apps that start at login")?;
        reg::delete_key(gen::UNINSTALL_KEY)
            .context("could not remove Parallax from Apps & features")?;
        Ok(())
    }

    pub fn autostart() -> String {
        let expected = install_dir()
            .map(|d| gen::run_value(&d.join("parallaxd.exe")))
            .unwrap_or_default();
        let run = match reg::get(gen::RUN_KEY, "Parallax") {
            Some(v) if v == expected => "registered (HKCU Run value Parallax)".to_string(),
            Some(v) => format!("HKCU Run value Parallax points elsewhere: {v}"),
            None => "not registered".to_string(),
        };
        let entry = match reg::get(gen::UNINSTALL_KEY, "DisplayVersion") {
            Some(v) => format!("Apps & features entry {v}"),
            None => "no Apps & features entry".to_string(),
        };
        let task = if super::run("schtasks", &["/Query", "/TN", &task_name()]) {
            "restart task"
        } else {
            "no restart task"
        };
        format!("{run}, {task}, {entry}")
    }

    pub fn restart(daemon: &Path, pid: u32) -> Result<&'static str> {
        replace(daemon, pid)
    }

    pub fn remove_later(files: &[PathBuf], dir: &Path) -> Result<()> {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let mut targets: Vec<PathBuf> = Vec::new();
        for f in files {
            let old = f.with_extension("old");
            let left = if fs::rename(f, &old).is_ok() {
                old
            } else {
                f.clone()
            };
            targets.push(left);
        }
        let script = "$dir=$args[0]; $files=@($args | Select-Object -Skip 1); \
            for($i=0;$i -lt 20;$i++){Start-Sleep -Milliseconds 250; \
            foreach($f in $files){if($f){Remove-Item -LiteralPath $f -Force -ErrorAction SilentlyContinue}}}; \
            Remove-Item -LiteralPath $dir -Force -ErrorAction SilentlyContinue";
        let ps = std::env::var_os("SystemRoot")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
            .join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
        let mut cmd = Command::new(ps);
        cmd.args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            script,
        ])
        .arg(dir.as_os_str());
        for t in &targets {
            cmd.arg(t.as_os_str());
        }
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(DETACHED_PROCESS | CREATE_NO_WINDOW)
            .spawn()?;
        Ok(())
    }
}

#[cfg(target_os = "macos")]
pub(super) mod os {
    use super::*;

    fn plist_path() -> Result<PathBuf> {
        Ok(dirs::home_dir()
            .context("cannot find your home folder")?
            .join("Library/LaunchAgents")
            .join(format!("{}.plist", paths::LAUNCHD_LABEL)))
    }

    fn service() -> String {
        let uid = output("id", &["-u"])
            .filter(|u| !u.is_empty())
            .unwrap_or_else(|| "501".into());
        format!("gui/{uid}/{}", paths::LAUNCHD_LABEL)
    }

    pub fn stop() {
        run("launchctl", &["bootout", &service()]);
        thread::sleep(Duration::from_millis(500));
        stop_running();
    }

    pub fn enable(daemon: &Path) -> Result<()> {
        let path = plist_path()?;
        fs::create_dir_all(path.parent().unwrap())?;
        fs::create_dir_all(paths::data_dir())?;
        fs::write(
            &path,
            gen::launch_agent(daemon, &paths::data_dir().join("parallaxd.log")),
        )
        .with_context(|| format!("writing {}", path.display()))?;
        let file = path.display().to_string();
        let service = service();
        let domain = service.rsplit_once('/').map_or("", |(d, _)| d);
        for _ in 0..3 {
            if run("launchctl", &["bootstrap", domain, &file]) {
                return Ok(());
            }
            thread::sleep(Duration::from_secs(1));
        }
        println!("Could not register Parallax to start at login, starting it for now only.");
        start(daemon, &[])
    }

    pub fn refresh_entry(_: &str) -> Result<()> {
        Ok(())
    }

    pub fn disable() -> Result<()> {
        stop();
        match fs::remove_file(plist_path()?) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                Err(e).context("removing the login item")
            }
            _ => Ok(()),
        }
    }

    pub fn autostart() -> String {
        let Ok(path) = plist_path() else {
            return "unknown".into();
        };
        match (path.is_file(), run("launchctl", &["print", &service()])) {
            (true, true) => format!("LaunchAgent {} (loaded)", paths::LAUNCHD_LABEL),
            (true, false) => format!(
                "LaunchAgent {} (file present, not loaded)",
                paths::LAUNCHD_LABEL
            ),
            (false, _) => "not registered".into(),
        }
    }

    pub fn restart(daemon: &Path, pid: u32) -> Result<&'static str> {
        if run("launchctl", &["print", &service()])
            && run("launchctl", &["kickstart", "-k", &service()])
        {
            return Ok("launchd restarted it");
        }
        replace(daemon, pid)
    }

    pub fn remove_later(_: &[PathBuf], _: &Path) -> Result<()> {
        bail!("could not remove the installed files")
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
pub(super) mod os {
    use super::*;

    const UNIT: &str = paths::SYSTEMD_UNIT;

    fn unit_path() -> Result<PathBuf> {
        Ok(dirs::config_dir()
            .context("cannot find your config folder")?
            .join("systemd/user")
            .join(UNIT))
    }

    fn desktop_path() -> Result<PathBuf> {
        Ok(dirs::config_dir()
            .context("cannot find your config folder")?
            .join("autostart/parallax.desktop"))
    }

    fn systemd_user() -> bool {
        run("systemctl", &["--user", "show-environment"])
    }

    pub fn stop() {
        if systemd_user() {
            run("systemctl", &["--user", "stop", UNIT]);
        }
        stop_running();
    }

    fn remove_unit() -> Result<()> {
        let path = unit_path()?;
        if path.exists() {
            run("systemctl", &["--user", "disable", "--now", UNIT]);
            fs::remove_file(&path).with_context(|| format!("removing {}", path.display()))?;
            run("systemctl", &["--user", "daemon-reload"]);
        }
        Ok(())
    }

    fn write(path: &Path, text: String) -> Result<()> {
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(path, text).with_context(|| format!("writing {}", path.display()))
    }

    pub fn enable(daemon: &Path) -> Result<()> {
        let desktop = desktop_path()?;
        if systemd_user() {
            write(&unit_path()?, gen::systemd_unit(daemon))?;
            if run("systemctl", &["--user", "daemon-reload"])
                && run("systemctl", &["--user", "enable", "--now", UNIT])
            {
                let _ = fs::remove_file(&desktop);
                return Ok(());
            }
            remove_unit()?;
            println!("Could not register Parallax with systemd, using an autostart entry instead.");
        } else {
            let _ = fs::remove_file(unit_path()?);
        }
        write(&desktop, gen::desktop_entry(daemon))?;
        start(daemon, &[])
    }

    pub fn refresh_entry(_: &str) -> Result<()> {
        Ok(())
    }

    pub fn disable() -> Result<()> {
        remove_unit()?;
        match fs::remove_file(desktop_path()?) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                return Err(e).context("removing the autostart entry")
            }
            _ => {}
        }
        stop_running();
        Ok(())
    }

    pub fn autostart() -> String {
        if unit_path().is_ok_and(|p| p.is_file()) {
            let state =
                output("systemctl", &["--user", "is-enabled", UNIT]).filter(|s| !s.is_empty());
            return format!(
                "systemd user unit {UNIT} ({})",
                state.as_deref().unwrap_or("systemd not reachable")
            );
        }
        match desktop_path() {
            Ok(p) if p.is_file() => format!("XDG autostart entry {}", p.display()),
            _ => "not registered".into(),
        }
    }

    pub fn restart(daemon: &Path, pid: u32) -> Result<&'static str> {
        if run("systemctl", &["--user", "is-active", "--quiet", UNIT])
            && run("systemctl", &["--user", "restart", UNIT])
        {
            return Ok("systemd restarted it");
        }
        replace(daemon, pid)
    }

    pub fn remove_later(_: &[PathBuf], _: &Path) -> Result<()> {
        bail!("could not remove the installed files")
    }
}

#[cfg(windows)]
pub(super) mod onpath {
    use super::gen::{self, RegValue};
    use super::*;

    fn edit(change: impl Fn(&str) -> Option<String>) -> Result<bool> {
        let (current, expandable) = reg::get_unexpanded(gen::ENV_KEY, "Path")
            .context("reading your PATH")?
            .unwrap_or((String::new(), true));
        let Some(new) = change(&current) else {
            return Ok(false);
        };
        let value = if expandable {
            RegValue::Expand(new)
        } else {
            RegValue::Str(new)
        };
        reg::set(gen::ENV_KEY, &[("Path", value)]).context("writing your PATH")?;
        reg::broadcast_environment();
        Ok(true)
    }

    pub fn add(dir: &Path) -> Result<Option<String>> {
        let dir = dir.display().to_string();
        let changed = edit(|cur| gen::path_with(cur, &dir, reg::expand))?;
        Ok(changed
            .then(|| "Added parallax to your PATH. Open a new terminal to use it.".to_string()))
    }

    pub fn remove(dir: &Path) -> Result<()> {
        let dir = dir.display().to_string();
        edit(|cur| gen::path_without(cur, &dir, reg::expand))?;
        Ok(())
    }
}

#[cfg(not(windows))]
pub(super) mod onpath {
    use std::io::Write;

    use super::gen;
    use super::*;

    fn read(file: &Path) -> Result<String> {
        match fs::read_to_string(file) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
            r => r.with_context(|| format!("reading {}", file.display())),
        }
    }

    pub(in crate::install) fn add_in(
        dir: &Path,
        home: &Path,
        shell: &str,
        macos: bool,
        path: Option<std::ffi::OsString>,
    ) -> Result<Option<String>> {
        if path.is_some_and(|p| std::env::split_paths(&p).any(|d| d == dir)) {
            return Ok(None);
        }
        let files = gen::startup_files(shell, home, macos);
        if files.is_empty() {
            let line = gen::path_line(dir, home, false);
            return Ok(Some(format!(
                "Add this line to your shell's startup file to use the parallax command:\n{line}"
            )));
        }
        let mut changed = Vec::new();
        for (file, fish) in files {
            let content = read(&file)?;
            let Some(text) = gen::rc_add(&content, &gen::path_line(dir, home, fish)) else {
                continue;
            };
            fs::create_dir_all(file.parent().context("bad startup file")?)?;
            // Appended, so nothing that goes wrong here can cost the file what it already had.
            let mut out = fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&file)
                .with_context(|| format!("opening {}", file.display()))?;
            out.write_all(text[content.len()..].as_bytes())
                .with_context(|| format!("writing {}", file.display()))?;
            changed.push(file);
        }
        if changed.is_empty() {
            return Ok(None);
        }
        let names: Vec<String> = changed
            .iter()
            .map(|f| {
                f.strip_prefix(home)
                    .map_or(f.display().to_string(), |r| format!("~/{}", r.display()))
            })
            .collect();
        Ok(Some(format!(
            "Added parallax to your PATH in {}. Open a new terminal to use it.",
            names.join(" and ")
        )))
    }

    // Written beside the real file (a dotfile is often a link into a dotfiles folder) and renamed over it, so the
    // file is never left half written.
    fn replace(file: &Path, text: &str) -> std::io::Result<()> {
        let real = fs::canonicalize(file)?;
        let name = real.file_name().unwrap_or_default().to_string_lossy();
        let tmp = real.with_file_name(format!(".{}.parallax-tmp", name.trim_start_matches('.')));
        let done = fs::write(&tmp, text)
            .and_then(|()| fs::set_permissions(&tmp, fs::metadata(&real)?.permissions()))
            .and_then(|()| fs::rename(&tmp, &real));
        if done.is_err() {
            let _ = fs::remove_file(&tmp);
        }
        done
    }

    pub(in crate::install) fn remove_in(dir: &Path, home: &Path) -> Result<()> {
        for (file, fish) in gen::all_startup_files(home) {
            let Some(text) = gen::rc_remove(&read(&file)?, &gen::path_line(dir, home, fish)) else {
                continue;
            };
            let done = if text.is_empty() {
                fs::remove_file(&file)
            } else {
                replace(&file, &text)
            };
            done.with_context(|| format!("updating {}", file.display()))?;
        }
        Ok(())
    }

    pub fn add(dir: &Path) -> Result<Option<String>> {
        let home = dirs::home_dir().context("cannot find your home folder")?;
        let shell = std::env::var("SHELL").unwrap_or_default();
        add_in(
            dir,
            &home,
            &shell,
            cfg!(target_os = "macos"),
            std::env::var_os("PATH"),
        )
    }

    pub fn remove(dir: &Path) -> Result<()> {
        let home = dirs::home_dir().context("cannot find your home folder")?;
        remove_in(dir, &home)
    }
}

pub use os::{autostart, restart};

pub fn refresh_entry(version: &str) -> Result<()> {
    os::refresh_entry(version)
}

/// GNOME Shell gives other programs no way to see the focused window on Wayland, so a small extension reports it.
#[cfg(target_os = "linux")]
pub(super) fn desktop_integration() {
    use parallax_core::gnome_extension::{
        install_gnome_extension, is_gnome_session, InstallOutcome,
    };

    if !is_gnome_session() {
        return;
    }
    match install_gnome_extension() {
        Ok(InstallOutcome::Active) => println!("Turned on the Parallax GNOME extension."),
        Ok(InstallOutcome::ActiveAfterLogin) => {
            println!(
                "Added the Parallax GNOME extension. Log out and back in once so GNOME loads it."
            )
        }
        Err(e) => println!(
            "Could not add the Parallax GNOME extension ({e:#}), so app focus won't be tracked."
        ),
    }
}

#[cfg(not(target_os = "linux"))]
pub(super) fn desktop_integration() {}

#[cfg(target_os = "linux")]
pub(super) fn remove_desktop_integration() {
    if let Err(e) = parallax_core::gnome_extension::uninstall_gnome_extension() {
        println!("Could not remove the Parallax GNOME extension: {e:#}");
    }
}

#[cfg(windows)]
pub(super) fn remove_desktop_integration() {
    crate::pwsh::remove_all();
}

#[cfg(target_os = "macos")]
pub(super) fn remove_desktop_integration() {}
