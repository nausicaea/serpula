//! The constants, the platform and the paths of serpula.

use std::env;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, bail};

/// The reverse domain name of serpula. Installed jobs and secrets files use it. Do not change it.
pub const RDN: &str = "net.nausicaea.serpula";

/// The names of the scheduled jobs.
pub const JOB_NAMES: [&str; 3] = ["backup", "forget", "check"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    MacOs,
    Windows,
    Linux,
}

impl Platform {
    pub fn current() -> Result<Self> {
        if cfg!(target_os = "macos") {
            Ok(Platform::MacOs)
        } else if cfg!(windows) {
            Ok(Platform::Windows)
        } else if cfg!(target_os = "linux") {
            Ok(Platform::Linux)
        } else {
            bail!("serpula operates only on macOS, Windows and Linux")
        }
    }

    pub fn exe_suffix(self) -> &'static str {
        match self {
            Platform::MacOs | Platform::Linux => "",
            Platform::Windows => ".exe",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Context {
    pub platform: Platform,
    pub home: PathBuf,
    /// `%LOCALAPPDATA%` on Windows, `~/Library` on macOS, `$XDG_CONFIG_HOME` (`~/.config`) on Linux.
    pub app_data: PathBuf,
    pub host_name: String,
    pub data_dir: PathBuf,
    pub bin_dir: PathBuf,
    /// The directory in the PATH of the user that contains the command `serpula` (ADR-0006).
    pub command_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub log_dir: PathBuf,
    pub lock_file: PathBuf,
    pub secrets_file: PathBuf,
    pub ntfy_server: String,
}

/// The XDG base directories of Linux.
#[derive(Debug, Clone)]
pub struct Xdg {
    pub config: PathBuf,
    pub data: PathBuf,
    pub cache: PathBuf,
    pub state: PathBuf,
}

impl Xdg {
    /// Use the variable if it is an absolute path, else the default of the XDG specification.
    pub fn new(home: &Path, var: impl Fn(&str) -> Option<PathBuf>) -> Self {
        let dir = |name: &str, default: &[&str]| {
            var(name)
                .filter(|p| p.is_absolute())
                .unwrap_or_else(|| default.iter().fold(home.to_path_buf(), |p, d| p.join(d)))
        };
        Xdg {
            config: dir("XDG_CONFIG_HOME", &[".config"]),
            data: dir("XDG_DATA_HOME", &[".local", "share"]),
            cache: dir("XDG_CACHE_HOME", &[".cache"]),
            state: dir("XDG_STATE_HOME", &[".local", "state"]),
        }
    }
}

impl Context {
    /// A context with the default XDG directories, for the tests.
    #[cfg(test)]
    pub fn new(platform: Platform, home: PathBuf, app_data: PathBuf, host_name: String) -> Self {
        let xdg = Xdg::new(&home, |_| None);
        Self::with_xdg(platform, home, app_data, host_name, &xdg)
    }

    /// On Linux, the directories come from `xdg`, and `app_data` is not used.
    fn with_xdg(
        platform: Platform,
        home: PathBuf,
        app_data: PathBuf,
        host_name: String,
        xdg: &Xdg,
    ) -> Self {
        let (app_data, data_dir, cache_dir, log_dir) = match platform {
            Platform::MacOs => (
                app_data.clone(),
                app_data.join("Application Support").join(RDN),
                app_data.join("Caches").join(RDN),
                app_data.join("Logs").join(RDN),
            ),
            Platform::Windows => {
                let base = app_data.join(RDN);
                (
                    app_data,
                    base.clone(),
                    base.join("cache"),
                    base.join("logs"),
                )
            }
            Platform::Linux => (
                xdg.config.clone(),
                xdg.data.join(RDN),
                xdg.cache.join(RDN),
                xdg.state.join(RDN).join("logs"),
            ),
        };
        let command_dir = match platform {
            Platform::MacOs | Platform::Linux => home.join(".local").join("bin"),
            Platform::Windows => data_dir.join("path"),
        };
        Context {
            platform,
            home,
            app_data,
            host_name,
            bin_dir: data_dir.join("bin"),
            command_dir,
            lock_file: data_dir.join("serpula.lock"),
            secrets_file: data_dir.join("secrets").join("env"),
            data_dir,
            cache_dir,
            log_dir,
            ntfy_server: "ntfy.sh".to_string(),
        }
    }

    pub fn load() -> Result<Self> {
        let platform = Platform::current()?;
        let home = env::home_dir().context("Cannot find the home directory")?;
        let xdg = Xdg::new(&home, |name| env::var_os(name).map(PathBuf::from));
        let app_data = match platform {
            Platform::MacOs => home.join("Library"),
            Platform::Windows => env::var_os("LOCALAPPDATA")
                .map(PathBuf::from)
                .context("The environment variable LOCALAPPDATA is not set")?,
            Platform::Linux => xdg.config.clone(),
        };
        Ok(Context::with_xdg(
            platform,
            home,
            app_data,
            host_name(),
            &xdg,
        ))
    }

    /// The location of the installed copy of serpula. The scheduled jobs start this copy.
    pub fn serpula_exe(&self) -> PathBuf {
        self.bin_dir
            .join(format!("serpula{}", self.platform.exe_suffix()))
    }

    /// The command `serpula` in the PATH. On macOS, a symbolic link to `serpula_exe`. On Windows, a
    /// command script that starts `serpula_exe`.
    pub fn command_file(&self) -> PathBuf {
        match self.platform {
            Platform::MacOs | Platform::Linux => self.command_dir.join("serpula"),
            Platform::Windows => self.command_dir.join("serpula.cmd"),
        }
    }

    /// The location of the restic binary that serpula manages.
    pub fn restic_exe(&self) -> PathBuf {
        self.bin_dir
            .join(format!("restic{}", self.platform.exe_suffix()))
    }

    pub fn log_file(&self, name: &str, stream: &str) -> PathBuf {
        self.log_dir.join(format!("{name}.{stream}.log"))
    }

    /// Make the directories that serpula and restic use. You can do this more than once.
    pub fn ensure_directories(&self) -> Result<()> {
        for dir in [
            &self.data_dir,
            &self.bin_dir,
            &self.cache_dir,
            &self.log_dir,
        ] {
            create_dir(dir)?;
        }
        Ok(())
    }
}

fn create_dir(dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir)
        .with_context(|| format!("Cannot make the directory {}", dir.display()))
}

#[cfg(unix)]
fn host_name() -> String {
    let mut buf = [0u8; 256];
    // SAFETY: The buffer is valid for its full length, and gethostname writes at most that many bytes.
    let rc = unsafe { libc::gethostname(buf.as_mut_ptr().cast(), buf.len()) };
    if rc != 0 {
        return "unknown".to_string();
    }
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    String::from_utf8_lossy(&buf[..end]).into_owned()
}

#[cfg(not(unix))]
fn host_name() -> String {
    env::var("COMPUTERNAME").unwrap_or_else(|_| "unknown".to_string())
}

#[cfg(test)]
pub fn test_macos() -> Context {
    Context::new(
        Platform::MacOs,
        PathBuf::from("/Users/u"),
        PathBuf::from("/Users/u/Library"),
        "host".into(),
    )
}

#[cfg(test)]
pub fn test_windows() -> Context {
    Context::new(
        Platform::Windows,
        PathBuf::from(r"C:\Users\u"),
        PathBuf::from(r"C:\Users\u\AppData\Local"),
        "host".into(),
    )
}

#[cfg(test)]
pub fn test_linux() -> Context {
    Context::new(
        Platform::Linux,
        PathBuf::from("/home/u"),
        PathBuf::new(),
        "host".into(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rdn_does_not_change() {
        assert_eq!(RDN, "net.nausicaea.serpula");
    }

    #[test]
    fn macos_paths_do_not_change() {
        let c = test_macos();
        let support = PathBuf::from("/Users/u/Library/Application Support").join(RDN);
        assert_eq!(c.data_dir, support);
        assert_eq!(
            c.cache_dir,
            PathBuf::from("/Users/u/Library/Caches").join(RDN)
        );
        assert_eq!(c.log_dir, PathBuf::from("/Users/u/Library/Logs").join(RDN));
        assert_eq!(c.lock_file, support.join("serpula.lock"));
        assert_eq!(c.secrets_file, support.join("secrets").join("env"));
        assert_eq!(c.restic_exe(), support.join("bin").join("restic"));
        assert_eq!(c.serpula_exe(), support.join("bin").join("serpula"));
        assert_eq!(
            c.command_file(),
            PathBuf::from("/Users/u/.local/bin/serpula")
        );
    }

    #[test]
    fn windows_paths_are_in_local_app_data() {
        let c = test_windows();
        let base = PathBuf::from(r"C:\Users\u\AppData\Local").join(RDN);
        assert_eq!(c.data_dir, base);
        assert_eq!(c.cache_dir, base.join("cache"));
        assert_eq!(c.log_dir, base.join("logs"));
        assert_eq!(c.restic_exe(), base.join("bin").join("restic.exe"));
        assert_eq!(c.serpula_exe(), base.join("bin").join("serpula.exe"));
        assert_eq!(c.command_file(), base.join("path").join("serpula.cmd"));
    }

    #[test]
    fn linux_paths_use_the_xdg_defaults() {
        let c = test_linux();
        let data = PathBuf::from("/home/u/.local/share").join(RDN);
        assert_eq!(c.app_data, PathBuf::from("/home/u/.config"));
        assert_eq!(c.data_dir, data);
        assert_eq!(c.cache_dir, PathBuf::from("/home/u/.cache").join(RDN));
        assert_eq!(
            c.log_dir,
            PathBuf::from("/home/u/.local/state").join(RDN).join("logs")
        );
        assert_eq!(c.secrets_file, data.join("secrets").join("env"));
        assert_eq!(c.restic_exe(), data.join("bin").join("restic"));
        assert_eq!(c.serpula_exe(), data.join("bin").join("serpula"));
        assert_eq!(
            c.command_file(),
            PathBuf::from("/home/u/.local/bin/serpula")
        );
    }

    #[test]
    fn xdg_uses_only_absolute_variables() {
        // Absolute on each host platform.
        let home = env::temp_dir().join("u");
        let cfg = env::temp_dir().join("cfg");
        let xdg = Xdg::new(&home, |name| match name {
            "XDG_CONFIG_HOME" => Some(cfg.clone()),
            "XDG_DATA_HOME" => Some(PathBuf::from("relative")),
            "XDG_CACHE_HOME" => Some(PathBuf::new()),
            _ => None,
        });
        assert_eq!(xdg.config, cfg);
        assert_eq!(xdg.data, home.join(".local").join("share"));
        assert_eq!(xdg.cache, home.join(".cache"));
        assert_eq!(xdg.state, home.join(".local").join("state"));
    }

    #[test]
    fn ensure_directories_makes_all_directories() {
        let tmp = tempfile::tempdir().unwrap();
        let c = Context::new(
            Platform::MacOs,
            tmp.path().into(),
            tmp.path().join("Library"),
            "h".into(),
        );
        c.ensure_directories().unwrap();
        c.ensure_directories().unwrap();
        for d in [&c.data_dir, &c.bin_dir, &c.cache_dir, &c.log_dir] {
            assert!(d.is_dir());
        }
    }
}
