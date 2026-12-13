//! The restic binary that serpula manages, and the restic commands.

use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};

use anyhow::{Context as _, Result, bail};
use sha2::{Digest, Sha256};
use ureq::Agent;

use crate::context::{Context, Platform};
use crate::{log, secrets};

/// The restic version that serpula installs. Renovate updates it. The workflow
/// `.github/workflows/renovate-hashes.yml` then updates the SHA-256 values below (CONTRIBUTING.md).
// renovate: datasource=github-releases depName=restic/restic
pub const VERSION: &str = "0.20.0";

/// The SHA-256 values of the release files of `VERSION`.
const SHA256_DARWIN_ARM64: &str =
    "0962c515acd9fb6937a658e9d8505200f72a6a0c6a2d334c0290b8002377dfb7";
const SHA256_DARWIN_AMD64: &str =
    "21f0070ef2bc6f3da2e33c070628e3e026e5237ba5fcddb1f9e0e8cabdd809d5";
const SHA256_WINDOWS_AMD64: &str =
    "bba9061c3dce081701ab353ec8cb73a78be73b71a538aad560f2d1067602b7fe";
const SHA256_LINUX_AMD64: &str = "0ccd9fa7885074a24603b051e01bf9bd8b5e45d6a1791e9d9887e9e9372107f7";
const SHA256_LINUX_ARM64: &str = "1188daded239bccb5952a01d2ad33e77a0d3dc34f9d9fc1e7fdda618d44938ef";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Archive {
    Bzip2,
    Zip,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    pub file: String,
    pub sha256: &'static str,
    pub archive: Archive,
}

/// The release asset for a platform and a CPU architecture. restic has no Windows ARM release. Windows
/// on ARM runs the x86-64 release with emulation.
pub fn asset(platform: Platform, arch: &str) -> Result<Asset> {
    let (target, sha256, archive) = match (platform, arch) {
        (Platform::MacOs, "aarch64") => ("darwin_arm64.bz2", SHA256_DARWIN_ARM64, Archive::Bzip2),
        (Platform::MacOs, "x86_64") => ("darwin_amd64.bz2", SHA256_DARWIN_AMD64, Archive::Bzip2),
        (Platform::Windows, "x86_64" | "aarch64") => {
            ("windows_amd64.zip", SHA256_WINDOWS_AMD64, Archive::Zip)
        }
        (Platform::Linux, "x86_64") => ("linux_amd64.bz2", SHA256_LINUX_AMD64, Archive::Bzip2),
        (Platform::Linux, "aarch64") => ("linux_arm64.bz2", SHA256_LINUX_ARM64, Archive::Bzip2),
        _ => bail!("restic has no release for {platform:?} on {arch}"),
    };
    Ok(Asset {
        file: format!("restic_{VERSION}_{target}"),
        sha256,
        archive,
    })
}

pub fn url(asset: &Asset) -> String {
    format!(
        "https://github.com/restic/restic/releases/download/v{VERSION}/{}",
        asset.file
    )
}

pub fn verify(bytes: &[u8], sha256: &str) -> Result<()> {
    let digest: String = Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if digest != sha256 {
        bail!("The SHA-256 of the restic download is not correct. Do not use the file.");
    }
    Ok(())
}

pub fn extract(archive: Archive, bytes: &[u8]) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    match archive {
        Archive::Bzip2 => {
            bzip2::read::BzDecoder::new(bytes).read_to_end(&mut out)?;
        }
        Archive::Zip => {
            let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes))?;
            let name = zip
                .file_names()
                .filter_map(Result::ok)
                .find(|n| n.ends_with(".exe"))
                .context("The restic archive contains no .exe file")?
                .into_owned();
            zip.by_name(&name)?.read_to_end(&mut out)?;
        }
    }
    Ok(out)
}

fn installed_version(exe: &Path) -> Option<String> {
    let out = Command::new(exe).arg("version").output().ok()?;
    // Example: "restic 0.20.0 compiled with go1.25 on darwin/arm64"
    String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .nth(1)
        .map(str::to_string)
}

/// Make sure that the managed restic binary exists. With `check_version`, also replace a binary of a
/// different version.
pub fn ensure(ctx: &Context, agent: &Agent, check_version: bool) -> Result<PathBuf> {
    let exe = ctx.restic_exe();
    if exe.exists() && (!check_version || installed_version(&exe).as_deref() == Some(VERSION)) {
        return Ok(exe);
    }
    let asset = asset(ctx.platform, std::env::consts::ARCH)?;
    eprintln!("Downloading restic {VERSION}");
    let bytes = agent
        .get(&url(&asset))
        .call()
        .context("Cannot download restic")?
        .body_mut()
        .with_config()
        .limit(200 * 1024 * 1024)
        .read_to_vec()
        .context("Cannot download restic")?;
    verify(&bytes, asset.sha256)?;
    let binary = extract(asset.archive, &bytes)?;
    fs::create_dir_all(&ctx.bin_dir)?;
    let tmp = exe.with_extension("download");
    fs::write(&tmp, binary).with_context(|| format!("Cannot write {}", tmp.display()))?;
    make_executable(&tmp)?;
    fs::rename(&tmp, &exe).with_context(|| format!("Cannot write {}", exe.display()))?;
    Ok(exe)
}

#[cfg(unix)]
fn make_executable(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))?;
    Ok(())
}

#[cfg(not(unix))]
fn make_executable(_path: &Path) -> Result<()> {
    Ok(())
}

/// Where the output of restic goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Output {
    /// The terminal of the user.
    Inherit,
    /// The log files of the job. The scheduler uses this.
    Log,
}

/// Start restic with the secrets. Only one restic command of serpula runs at a time.
pub fn run(ctx: &Context, agent: &Agent, args: &[String], output: Output) -> Result<ExitStatus> {
    ctx.ensure_directories()?;
    let lock = File::create(&ctx.lock_file)
        .with_context(|| format!("Cannot open {}", ctx.lock_file.display()))?;
    lock.lock().context("Cannot lock the lock file")?;

    let exe = ensure(ctx, agent, false)?;
    let env = secrets::restic_env(ctx, &secrets::load(ctx)?)?;
    let mut cmd = Command::new(exe);
    cmd.args(args).envs(env);
    if output == Output::Log {
        let name = args.first().map(String::as_str).unwrap_or("restic");
        cmd.stdin(Stdio::null())
            .stdout(log::rotate_and_open(ctx, name, "stdout")?)
            .stderr(log::rotate_and_open(ctx, name, "stderr")?);
    }
    let status = cmd.status().context("Cannot start restic")?;
    Ok(status)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn assets_exist_for_the_supported_platforms() {
        let mac = asset(Platform::MacOs, "aarch64").unwrap();
        assert_eq!(mac.file, format!("restic_{VERSION}_darwin_arm64.bz2"));
        assert_eq!(mac.archive, Archive::Bzip2);
        assert_eq!(
            asset(Platform::Windows, "aarch64").unwrap(),
            asset(Platform::Windows, "x86_64").unwrap()
        );
        assert!(asset(Platform::Windows, "x86").is_err());
        let linux = asset(Platform::Linux, "aarch64").unwrap();
        assert_eq!(linux.file, format!("restic_{VERSION}_linux_arm64.bz2"));
        assert_eq!(linux.archive, Archive::Bzip2);
        assert!(asset(Platform::Linux, "x86_64").is_ok());
        assert!(url(&mac).starts_with("https://github.com/restic/restic/releases/download/v"));
    }

    #[test]
    fn verify_rejects_a_wrong_hash() {
        // SHA-256 of "abc".
        let abc = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert!(verify(b"abc", abc).is_ok());
        assert!(verify(b"abd", abc).is_err());
    }

    #[test]
    fn extract_bzip2() {
        let mut enc = bzip2::write::BzEncoder::new(Vec::new(), bzip2::Compression::fast());
        enc.write_all(b"binary").unwrap();
        let bytes = enc.finish().unwrap();
        assert_eq!(extract(Archive::Bzip2, &bytes).unwrap(), b"binary");
    }

    #[test]
    fn extract_zip_takes_the_exe() {
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut w = zip::ZipWriter::new(&mut buf);
            let opts = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            w.start_file("README.txt", opts).unwrap();
            w.write_all(b"text").unwrap();
            w.start_file("restic_0_windows_amd64.exe", opts).unwrap();
            w.write_all(b"binary").unwrap();
            w.finish().unwrap();
        }
        assert_eq!(extract(Archive::Zip, buf.get_ref()).unwrap(), b"binary");
    }
}
