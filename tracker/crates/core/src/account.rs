use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

pub const SERVER_PLACEHOLDER: &str = "https://parallax.example";
pub const DEFAULT_SERVER: &str = match option_env!("PARALLAX_PUBLIC_URL") {
    Some(url) if !url.is_empty() => url,
    _ => SERVER_PLACEHOLDER,
};

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Account {
    pub server: String,
    pub token: String,
    pub username: String,
}

impl std::fmt::Debug for Account {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Account")
            .field("server", &self.server)
            .field("token", &"<redacted>")
            .field("username", &self.username)
            .finish()
    }
}

pub fn path(dir: &Path) -> PathBuf {
    dir.join("account.json")
}

pub fn load(dir: &Path) -> Option<Account> {
    load_checked(dir).ok().flatten()
}

pub fn load_checked(dir: &Path) -> Result<Option<Account>> {
    let p = path(dir);
    let text = match fs::read_to_string(&p) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e).with_context(|| format!("reading {}", p.display())),
    };
    let acct: Account = serde_json::from_str(&text)
        .with_context(|| format!("parsing {} (file may be corrupt)", p.display()))?;
    Ok(Some(acct))
}

pub fn save(dir: &Path, account: &Account) -> Result<()> {
    crate::paths::ensure_data_dir_at(dir)?;
    let target = path(dir);
    let bytes = serde_json::to_string_pretty(account)?.into_bytes();
    atomic_write_private(&target, &bytes).with_context(|| format!("writing {}", target.display()))
}

pub fn remove(dir: &Path) -> Result<bool> {
    match fs::remove_file(path(dir)) {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}

pub fn atomic_write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let dir = path.parent().ok_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::InvalidInput, "path has no parent")
    })?;
    fs::create_dir_all(dir)?;
    let tmp = temp_path(path)?;
    reject_symlink_or_junction(&tmp)?;
    let write_result = (|| -> std::io::Result<()> {
        write_private_new(&tmp, bytes)?;
        enforce_owner_only(&tmp)?;
        fs::rename(&tmp, path)?;
        sync_parent_dir(dir)?;
        Ok(())
    })();
    if write_result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    write_result
}

pub fn atomic_write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let dir = path.parent().ok_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::InvalidInput, "path has no parent")
    })?;
    fs::create_dir_all(dir)?;
    let tmp = temp_path(path)?;
    reject_symlink_or_junction(&tmp)?;
    let write_result = (|| -> std::io::Result<()> {
        let mut f = fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, path)?;
        sync_parent_dir(dir)?;
        Ok(())
    })();
    if write_result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    write_result
}

fn temp_path(path: &Path) -> std::io::Result<PathBuf> {
    let name = path
        .file_name()
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidInput, "path has no file name"))?
        .to_string_lossy();
    let mut rand = [0u8; 8];
    getrandom::fill(&mut rand).map_err(|e| std::io::Error::other(format!("random: {e}")))?;
    let suffix: String = rand.iter().map(|b| format!("{b:02x}")).collect();
    Ok(path.with_file_name(format!(".{name}.{suffix}.tmp")))
}

fn reject_symlink_or_junction(path: &Path) -> std::io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(m) => {
            if m.file_type().is_symlink() {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    format!("refusing to write through symlink: {}", path.display()),
                ));
            }
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
                if m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::PermissionDenied,
                        format!("refusing to write through junction/reparse point: {}", path.display()),
                    ));
                }
            }
            Err(std::io::Error::new(
                std::io::ErrorKind::AlreadyExists,
                format!("temp path already exists: {}", path.display()),
            ))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

#[cfg(unix)]
fn write_private_new(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::os::unix::fs::OpenOptionsExt;
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    Ok(())
}

#[cfg(not(unix))]
fn write_private_new(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut f = fs::OpenOptions::new().write(true).create_new(true).open(path)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    Ok(())
}

pub fn enforce_owner_only(path: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
        let mode = fs::metadata(path)?.permissions().mode() & 0o777;
        if mode != 0o600 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                format!("{} is not owner-only ({mode:o})", path.display()),
            ));
        }
        Ok(())
    }
    #[cfg(windows)]
    {
        enforce_owner_only_windows(path)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = path;
        Ok(())
    }
}

#[cfg(windows)]
fn enforce_owner_only_windows(path: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{CloseHandle, LocalFree, HANDLE, HLOCAL};
    use windows_sys::Win32::Security::Authorization::{
        ConvertStringSecurityDescriptorToSecurityDescriptorW, SetNamedSecurityInfoW,
        SDDL_REVISION_1, SE_FILE_OBJECT,
    };
    use windows_sys::Win32::Security::{
        GetTokenInformation, TokenUser, ACL, DACL_SECURITY_INFORMATION,
        PROTECTED_DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, TOKEN_QUERY, TOKEN_USER,
    };
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    unsafe {
        let mut token: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return Err(std::io::Error::last_os_error());
        }
        let mut len: u32 = 0;
        GetTokenInformation(token, TokenUser, std::ptr::null_mut(), 0, &mut len);
        let mut buf = vec![0u8; len as usize];
        let ok = GetTokenInformation(
            token,
            TokenUser,
            buf.as_mut_ptr() as *mut _,
            len,
            &mut len,
        );
        CloseHandle(token);
        if ok == 0 {
            return Err(std::io::Error::last_os_error());
        }
        let user = &*(buf.as_ptr() as *const TOKEN_USER);
        let sid = user.User.Sid;

        // Convert SID to string
        use windows_sys::Win32::Security::Authorization::ConvertSidToStringSidW;
        let mut sid_str: *mut u16 = std::ptr::null_mut();
        if ConvertSidToStringSidW(sid, &mut sid_str) == 0 {
            return Err(std::io::Error::last_os_error());
        }
        let mut sid_len = 0usize;
        while *sid_str.add(sid_len) != 0 {
            sid_len += 1;
        }
        let sid_string = String::from_utf16_lossy(std::slice::from_raw_parts(sid_str, sid_len));
        LocalFree(sid_str as HLOCAL);

        // SDDL: protected DACL, owner full access only
        let sddl = format!("D:P(A;;FA;;;{sid_string})");
        let sddl_w: Vec<u16> = std::ffi::OsStr::new(&sddl)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let mut sd: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
        let mut sd_size: u32 = 0;
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(
            sddl_w.as_ptr(),
            SDDL_REVISION_1,
            &mut sd,
            &mut sd_size,
        ) == 0
        {
            return Err(std::io::Error::last_os_error());
        }

        // Extract DACL from SD
        use windows_sys::Win32::Security::GetSecurityDescriptorDacl;
        let mut dacl_present: i32 = 0;
        let mut dacl: *mut ACL = std::ptr::null_mut();
        let mut dacl_defaulted: i32 = 0;
        let ok = GetSecurityDescriptorDacl(sd, &mut dacl_present, &mut dacl, &mut dacl_defaulted);
        if ok == 0 {
            LocalFree(sd as HLOCAL);
            return Err(std::io::Error::last_os_error());
        }

        let path_w: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
        let status = SetNamedSecurityInfoW(
            path_w.as_ptr() as *mut u16,
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            dacl,
            std::ptr::null_mut(),
        );
        LocalFree(sd as HLOCAL);
        if status != 0 {
            return Err(std::io::Error::from_raw_os_error(status as i32));
        }
    }
    Ok(())
}

pub fn sync_parent_dir(dir: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        let f = fs::File::open(dir)?;
        f.sync_all()?;
    }
    #[cfg(not(unix))]
    {
        let _ = dir;
    }
    Ok(())
}

/// Legacy name: writes bytes with owner-only perms. Prefer atomic_write_private for secrets.
pub(crate) fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    atomic_write_private(path, bytes)
}

pub fn remove_stale_tmp(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let p = entry.path();
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if name.ends_with(".tmp") {
            let _ = fs::remove_file(&p);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_load_remove() {
        let dir = std::env::temp_dir().join(format!("parallax-account-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(load(&dir), None);
        let a = Account { server: "http://x".into(), token: "kd_1".into(), username: "u".into() };
        save(&dir, &a).unwrap();
        assert_eq!(load(&dir), Some(a));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(fs::metadata(path(&dir)).unwrap().permissions().mode() & 0o777, 0o600);
        }
        assert!(remove(&dir).unwrap());
        assert!(!remove(&dir).unwrap());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn debug_redacts_token() {
        let a = Account { server: "http://x".into(), token: "supersecret_kd_1".into(), username: "u".into() };
        let dbg = format!("{a:?}");
        assert!(!dbg.contains("supersecret_kd_1"), "{dbg}");
        assert!(dbg.contains("<redacted>"));
    }

    #[test]
    fn corrupt_account_is_reported() {
        let dir = std::env::temp_dir().join(format!("parallax-account-corrupt-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(path(&dir), "not json").unwrap();
        assert!(load_checked(&dir).is_err());
        assert_eq!(load(&dir), None);
        let _ = fs::remove_dir_all(&dir);
    }
}
