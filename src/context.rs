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
}

impl Platform {
    pub fn current() -> Result<Self> {
        if cfg!(target_os = "macos") {
            Ok(Platform::MacOs)
        } else if cfg!(windows) {
            Ok(Platform::Windows)
        } else {
            bail!("serpula operates only on macOS and Windows")
        }
    }

    pub fn exe_suffix(self) -> &'static str {
        match self {
            Platform::MacOs => "",
            Platform::Windows => ".exe",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Context {
    pub platform: Platform,
    pub home: PathBuf,
    /// `%LOCALAPPDATA%` on Windows, `~/Library` on macOS.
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

impl Context {
    pub fn new(platform: Platform, home: PathBuf, app_data: PathBuf, host_name: String) -> Self {
        let (data_dir, cache_dir, log_dir) = match platform {
            Platform::MacOs => (
                app_data.join("Application Support").join(RDN),
                app_data.join("Caches").join(RDN),
                app_data.join("Logs").join(RDN),
            ),
            Platform::Windows => {
                let base = app_data.join(RDN);
                (base.clone(), base.join("cache"), base.join("logs"))
            }
        };
        let command_dir = match platform {
            Platform::MacOs => home.join(".local").join("bin"),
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
        let app_data = match platform {
            Platform::MacOs => home.join("Library"),
            Platform::Windows => env::var_os("LOCALAPPDATA")
                .map(PathBuf::from)
                .context("The environment variable LOCALAPPDATA is not set")?,
        };
        Ok(Context::new(platform, home, app_data, host_name()))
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
            Platform::MacOs => self.command_dir.join("serpula"),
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
