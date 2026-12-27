use std::env;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

pub(super) trait Environment: Send + Sync {
    fn value(&self, key: &str) -> Option<OsString>;
}

pub(super) struct ProcessEnvironment;

impl Environment for ProcessEnvironment {
    fn value(&self, key: &str) -> Option<OsString> {
        env::var_os(key)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum OperatingSystem {
    Windows,
    MacOS,
    Linux,
}

impl OperatingSystem {
    pub fn current() -> Self {
        if cfg!(target_os = "windows") {
            Self::Windows
        } else if cfg!(target_os = "macos") {
            Self::MacOS
        } else {
            Self::Linux
        }
    }
}

pub(super) fn data_dir_for(os: OperatingSystem, environment: &dyn Environment) -> PathBuf {
    if let Some(path) = environment.value("PARALLAX_DIR") {
        return PathBuf::from(path);
    }

    let base = data_local_dir_for(os, environment).unwrap_or_else(|| PathBuf::from("."));
    base.join(if os == OperatingSystem::Linux {
        "parallax"
    } else {
        "Parallax"
    })
}

pub(super) fn install_dir_for(
    os: OperatingSystem,
    environment: &dyn Environment,
) -> Option<PathBuf> {
    match os {
        OperatingSystem::Windows => environment
            .value("LOCALAPPDATA")
            .map(PathBuf::from)
            .map(|path| path.join("Programs").join("Parallax")),
        OperatingSystem::MacOS => {
            data_local_dir_for(os, environment).map(|path| path.join("Parallax").join("bin"))
        }
        OperatingSystem::Linux => environment
            .value("HOME")
            .map(PathBuf::from)
            .map(|path| path.join(".local").join("bin")),
    }
}

pub(super) fn daemon_path(os: OperatingSystem, environment: &dyn Environment) -> Option<PathBuf> {
    program_path(os, environment, "parallaxd")
}

pub(super) fn cli_path(os: OperatingSystem, environment: &dyn Environment) -> Option<PathBuf> {
    program_path(os, environment, "parallax")
}

fn program_path(os: OperatingSystem, environment: &dyn Environment, name: &str) -> Option<PathBuf> {
    let suffix = if os == OperatingSystem::Windows {
        ".exe"
    } else {
        ""
    };
    install_dir_for(os, environment).map(|path| path.join(format!("{name}{suffix}")))
}

fn data_local_dir_for(os: OperatingSystem, environment: &dyn Environment) -> Option<PathBuf> {
    match os {
        OperatingSystem::Windows => environment.value("LOCALAPPDATA").map(PathBuf::from),
        OperatingSystem::MacOS => environment
            .value("HOME")
            .map(PathBuf::from)
            .map(|path| path.join("Library").join("Application Support")),
        OperatingSystem::Linux => environment
            .value("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|path| is_absolute_for_os(OperatingSystem::Linux, path))
            .or_else(|| {
                environment
                    .value("HOME")
                    .map(PathBuf::from)
                    .map(|path| path.join(".local").join("share"))
            }),
    }
}

fn is_absolute_for_os(os: OperatingSystem, path: &Path) -> bool {
    match os {
        OperatingSystem::Windows => path.is_absolute(),
        OperatingSystem::MacOS | OperatingSystem::Linux => path.to_string_lossy().starts_with('/'),
    }
}
