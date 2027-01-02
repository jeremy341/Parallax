use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

pub const SYSTEMD_UNIT: &str = "parallaxd.service";
pub const LAUNCHD_LABEL: &str = "dev.parallax.parallaxd";
pub const API_PORT: u16 = 24826;

/// Local on Windows, so roaming profiles never sync it.
pub fn data_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("PARALLAX_DIR") {
        return PathBuf::from(d);
    }
    let base = dirs::data_local_dir().unwrap_or_else(|| PathBuf::from("."));
    if cfg!(target_os = "linux") {
        base.join("parallax")
    } else {
        base.join("Parallax")
    }
}

/// Validates and creates the data directory with owner-only permissions.
/// Refuses relative paths, symlinks/junctions, wrong ownership, or world-writable dirs.
pub fn ensure_data_dir() -> Result<PathBuf> {
    let dir = if let Some(d) = std::env::var_os("PARALLAX_DIR") {
        let p = PathBuf::from(&d);
        if p.is_relative() {
            bail!("PARALLAX_DIR must be an absolute path, got {}", p.display());
        }
        p
    } else {
        data_dir()
    };
    ensure_data_dir_at(&dir)?;
    Ok(dir)
}

pub fn ensure_data_dir_at(dir: &Path) -> Result<()> {
    if dir.is_relative() {
        bail!("data directory must be an absolute path: {}", dir.display());
    }
    reject_symlink_or_junction(dir)?;
    std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    reject_symlink_or_junction(dir)?;
    enforce_private_dir(dir)?;
    Ok(())
}

fn reject_symlink_or_junction(path: &Path) -> Result<()> {
    let meta = match std::fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e).with_context(|| format!("inspecting {}", path.display())),
    };
    if meta.file_type().is_symlink() {
        bail!("data directory must not be a symlink: {}", path.display());
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            bail!("data directory must not be a junction or reparse point: {}", path.display());
        }
    }
    Ok(())
}

fn enforce_private_dir(dir: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        let meta = std::fs::metadata(dir).with_context(|| format!("reading {}", dir.display()))?;
        let mode = meta.permissions().mode() & 0o777;
        if mode & 0o077 != 0 {
            std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))
                .with_context(|| format!("setting owner-only permissions on {}", dir.display()))?;
        }
        let meta = std::fs::metadata(dir).with_context(|| format!("reading {}", dir.display()))?;
        let mode = meta.permissions().mode() & 0o777;
        if mode & 0o077 != 0 {
            bail!("data directory permissions are not owner-only: {} ({mode:o})", dir.display());
        }
        let uid = meta.uid();
        let euid = unsafe { geteuid() };
        if uid != euid {
            bail!(
                "data directory is not owned by current user: {} (owner {uid}, current {euid})",
                dir.display()
            );
        }
    }
    #[cfg(not(unix))]
    {
        let _ = dir;
    }
    Ok(())
}

#[cfg(unix)]
unsafe extern "C" {
    fn geteuid() -> u32;
}

/// Events name projects and files, so other accounts on a shared computer must not read them.
/// Windows keeps `%LOCALAPPDATA%` to its owner already. On Unix, chmod failure is fatal.
pub fn make_private(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(dir)?.permissions().mode() & 0o777;
        if mode != 0o700 {
            std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
            let mode = std::fs::metadata(dir)?.permissions().mode() & 0o777;
            if mode != 0o700 {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    format!("{} is not owner-only ({mode:o})", dir.display()),
                ));
            }
        }
    }
    Ok(())
}

pub fn install_dir() -> Option<PathBuf> {
    if cfg!(windows) {
        dirs::data_local_dir().map(|d| d.join("Programs").join("Parallax"))
    } else if cfg!(target_os = "macos") {
        dirs::data_dir().map(|d| d.join("Parallax").join("bin"))
    } else {
        dirs::home_dir().map(|h| h.join(".local").join("bin"))
    }
}

/// Left by Quit, so the task that restarts a parallaxd which stopped by itself leaves this one closed.
pub fn quit_marker(data: &Path) -> PathBuf {
    data.join("quit")
}

pub fn socket_path() -> PathBuf {
    if let Some(s) = std::env::var_os("PARALLAX_SOCK") {
        return PathBuf::from(s);
    }
    dirs::runtime_dir().unwrap_or_else(data_dir).join("parallax.sock")
}

pub fn spool_path() -> PathBuf {
    data_dir().join("spool.jsonl")
}

pub fn log_path(date: &str) -> PathBuf {
    data_dir().join(format!("events-{date}.jsonl"))
}

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn the_data_folder_is_made_owner_only() {
        let dir = std::env::temp_dir().join(format!("parallax-private-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mode = |d: &std::path::Path| std::fs::metadata(d).unwrap().permissions().mode() & 0o777;
        super::make_private(&dir.join("new")).unwrap();
        assert_eq!(mode(&dir.join("new")), 0o700);
        std::fs::set_permissions(&dir.join("new"), std::fs::Permissions::from_mode(0o755)).unwrap();
        super::make_private(&dir.join("new")).unwrap();
        assert_eq!(mode(&dir.join("new")), 0o700, "an open folder from an earlier version");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
