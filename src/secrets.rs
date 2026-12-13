//! The secrets file and the environment of restic.
//!
//! The secrets file contains `NAME=VALUE` lines. On macOS and Linux, the file has mode 0600. On Windows,
//! DPAPI encrypts the file with the key of the user.

use std::fs;
use std::path::Path;

use anyhow::{Context as _, Result, bail};

use crate::context::Context;

pub const NTFY_TOPIC: &str = "NTFY_TOPIC";
pub const REQUIRED: [&str; 2] = ["RESTIC_REPOSITORY", "RESTIC_PASSWORD"];
/// serpula gives restic only these variables of the secrets file.
pub const ALLOWED: [&str; 6] = [
    "RESTIC_REPOSITORY",
    "RESTIC_PASSWORD",
    "AWS_ACCESS_KEY_ID",
    "AWS_SECRET_ACCESS_KEY",
    "AWS_DEFAULT_REGION",
    "AWS_SESSION_TOKEN",
];

pub type Secrets = Vec<(String, String)>;

pub fn is_known_name(name: &str) -> bool {
    name == NTFY_TOPIC || ALLOWED.contains(&name)
}

pub fn parse(content: &str) -> Result<Secrets> {
    let mut out = Vec::new();
    for (i, line) in content.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            bail!(
                "Line {} of the secrets file is not a variable assignment",
                i + 1
            );
        };
        out.push((k.trim().to_string(), v.trim().to_string()));
    }
    Ok(out)
}

pub fn serialize(data: &Secrets) -> String {
    data.iter().map(|(k, v)| format!("{k}={v}\n")).collect()
}

pub fn get<'a>(data: &'a Secrets, name: &str) -> Option<&'a str> {
    data.iter()
        .rev()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.as_str())
        .filter(|v| !v.is_empty())
}

pub fn set(data: &mut Secrets, name: &str, value: &str) {
    data.retain(|(k, _)| k != name);
    data.push((name.to_string(), value.to_string()));
}

/// Read the secrets file. A file that does not exist gives no secrets.
pub fn load(ctx: &Context) -> Result<Secrets> {
    let path = &ctx.secrets_file;
    if !path.exists() {
        return Ok(Vec::new());
    }
    let bytes = fs::read(path).with_context(|| format!("Cannot read {}", path.display()))?;
    let plain = unprotect(&bytes).context("Cannot decrypt the secrets file")?;
    parse(&String::from_utf8(plain).context("The secrets file is not UTF-8")?)
}

pub fn save(ctx: &Context, data: &Secrets) -> Result<()> {
    let path = &ctx.secrets_file;
    let dir = path.parent().expect("the secrets file has a parent");
    create_private_dir(dir)?;
    let bytes = protect(serialize(data).as_bytes())?;
    write_private_file(path, &bytes).with_context(|| format!("Cannot write {}", path.display()))
}

/// Add the empty required variables to a new secrets file. Do not change a file that exists.
pub fn ensure_scaffold(ctx: &Context) -> Result<()> {
    if ctx.secrets_file.exists() {
        return Ok(());
    }
    let data = REQUIRED
        .iter()
        .chain(["AWS_ACCESS_KEY_ID", "AWS_SECRET_ACCESS_KEY"].iter())
        .map(|k| (k.to_string(), String::new()))
        .collect();
    save(ctx, &data)
}

pub fn missing_required(data: &Secrets) -> Vec<&'static str> {
    REQUIRED
        .into_iter()
        .filter(|r| get(data, r).is_none())
        .collect()
}

/// The variables that serpula adds to the environment of restic.
pub fn restic_env(ctx: &Context, data: &Secrets) -> Result<Vec<(String, String)>> {
    if let Some(r) = missing_required(data).first() {
        bail!("Set the secret {r} with `serpula secret set {r}`");
    }
    let mut env: Vec<(String, String)> = data
        .iter()
        .filter(|(k, _)| ALLOWED.contains(&k.as_str()))
        .cloned()
        .collect();
    env.push((
        "RESTIC_CACHE_DIR".to_string(),
        ctx.cache_dir.display().to_string(),
    ));
    Ok(env)
}

/// The ntfy topic: the environment variable NTFY_TOPIC, then the secrets file. If there is no topic,
/// make a random topic and keep it in the secrets file.
pub fn ntfy_topic(ctx: &Context) -> Result<String> {
    if let Ok(t) = std::env::var(NTFY_TOPIC) {
        let t = t.trim();
        if !t.is_empty() {
            return Ok(t.to_string());
        }
    }
    let mut data = load(ctx)?;
    if let Some(t) = get(&data, NTFY_TOPIC) {
        return Ok(t.to_string());
    }
    let topic = generate_topic()?;
    set(&mut data, NTFY_TOPIC, &topic);
    save(ctx, &data)?;
    Ok(topic)
}

/// 48 random hexadecimal characters.
pub fn generate_topic() -> Result<String> {
    let mut bytes = [0u8; 24];
    getrandom::fill(&mut bytes).map_err(|e| anyhow::anyhow!("Cannot get random data: {e}"))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

#[cfg(unix)]
fn create_private_dir(dir: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::create_dir_all(dir).with_context(|| format!("Cannot make {}", dir.display()))?;
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
    Ok(())
}

#[cfg(unix)]
fn write_private_file(path: &Path, bytes: &[u8]) -> Result<()> {
    use std::io::Write;
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)?;
    // The mode of `open` applies only to a new file.
    f.set_permissions(fs::Permissions::from_mode(0o600))?;
    f.write_all(bytes)?;
    Ok(())
}

#[cfg(not(unix))]
fn create_private_dir(dir: &Path) -> Result<()> {
    // %LOCALAPPDATA% is private to the user. DPAPI encrypts the contents.
    fs::create_dir_all(dir).with_context(|| format!("Cannot make {}", dir.display()))
}

#[cfg(not(unix))]
fn write_private_file(path: &Path, bytes: &[u8]) -> Result<()> {
    fs::write(path, bytes)?;
    Ok(())
}

#[cfg(not(windows))]
fn protect(plain: &[u8]) -> Result<Vec<u8>> {
    Ok(plain.to_vec())
}

#[cfg(not(windows))]
fn unprotect(data: &[u8]) -> Result<Vec<u8>> {
    Ok(data.to_vec())
}

#[cfg(windows)]
fn protect(plain: &[u8]) -> Result<Vec<u8>> {
    dpapi::protect(plain)
}

#[cfg(windows)]
fn unprotect(data: &[u8]) -> Result<Vec<u8>> {
    dpapi::unprotect(data)
}

#[cfg(windows)]
mod dpapi {
    use anyhow::{Result, bail};
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
    };

    fn blob(data: &[u8]) -> CRYPT_INTEGER_BLOB {
        CRYPT_INTEGER_BLOB {
            cbData: data.len() as u32,
            pbData: data.as_ptr() as *mut u8,
        }
    }

    /// Copy the output of DPAPI and release its memory.
    unsafe fn take(out: CRYPT_INTEGER_BLOB) -> Vec<u8> {
        // SAFETY: DPAPI allocated `cbData` bytes at `pbData` with LocalAlloc.
        unsafe {
            let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
            LocalFree(out.pbData.cast());
            v
        }
    }

    pub fn protect(plain: &[u8]) -> Result<Vec<u8>> {
        let input = blob(plain);
        let mut out = CRYPT_INTEGER_BLOB::default();
        // SAFETY: All pointers are valid or null, as the API permits.
        let ok = unsafe {
            CryptProtectData(
                &input,
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        };
        if ok == 0 {
            bail!(
                "CryptProtectData failed: {}",
                std::io::Error::last_os_error()
            );
        }
        // SAFETY: The call was successful, so `out` holds memory from DPAPI.
        Ok(unsafe { take(out) })
    }

    pub fn unprotect(data: &[u8]) -> Result<Vec<u8>> {
        let input = blob(data);
        let mut out = CRYPT_INTEGER_BLOB::default();
        // SAFETY: All pointers are valid or null, as the API permits.
        let ok = unsafe {
            CryptUnprotectData(
                &input,
                std::ptr::null_mut(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        };
        if ok == 0 {
            bail!(
                "CryptUnprotectData failed: {}",
                std::io::Error::last_os_error()
            );
        }
        // SAFETY: The call was successful, so `out` holds memory from DPAPI.
        Ok(unsafe { take(out) })
    }

    #[cfg(test)]
    mod tests {
        #[test]
        fn round_trip() {
            let secret = b"RESTIC_PASSWORD=hunter2";
            let enc = super::protect(secret).unwrap();
            assert_ne!(enc, secret);
            assert_eq!(super::unprotect(&enc).unwrap(), secret);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::Platform;

    fn ctx(dir: &Path) -> Context {
        Context::new(Platform::MacOs, dir.into(), dir.join("Library"), "h".into())
    }

    fn pairs(v: &[(&str, &str)]) -> Secrets {
        v.iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect()
    }

    #[test]
    fn parse_ignores_comments_and_blank_lines_and_trims() {
        let d = parse("# c\n\n A = b=c \n").unwrap();
        assert_eq!(d, pairs(&[("A", "b=c")]));
        assert!(parse("x\n").is_err());
    }

    #[test]
    fn serialize_round_trip() {
        let d = pairs(&[("A", "1"), ("B", "")]);
        assert_eq!(parse(&serialize(&d)).unwrap(), d);
    }

    #[test]
    fn set_replaces_and_get_ignores_empty() {
        let mut d = pairs(&[("A", "1"), ("B", "")]);
        set(&mut d, "A", "2");
        assert_eq!(get(&d, "A"), Some("2"));
        assert_eq!(get(&d, "B"), None);
        assert_eq!(d.iter().filter(|(k, _)| k == "A").count(), 1);
    }

    #[test]
    fn scaffold_does_not_overwrite() {
        let tmp = tempfile::tempdir().unwrap();
        let c = ctx(tmp.path());
        ensure_scaffold(&c).unwrap();
        assert_eq!(missing_required(&load(&c).unwrap()), REQUIRED);
        save(&c, &pairs(&[("RESTIC_REPOSITORY", "s3:bucket")])).unwrap();
        ensure_scaffold(&c).unwrap();
        assert_eq!(
            get(&load(&c).unwrap(), "RESTIC_REPOSITORY"),
            Some("s3:bucket")
        );
    }

    #[test]
    fn load_of_a_missing_file_is_empty() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(load(&ctx(tmp.path())).unwrap().is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn secrets_file_is_private() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let c = ctx(tmp.path());
        save(&c, &pairs(&[("A", "1")])).unwrap();
        let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&c.secrets_file), 0o600);
        assert_eq!(mode(c.secrets_file.parent().unwrap()), 0o700);
    }

    #[test]
    fn restic_env_requires_the_required_values() {
        let tmp = tempfile::tempdir().unwrap();
        let c = ctx(tmp.path());
        let d = pairs(&[("RESTIC_REPOSITORY", ""), ("RESTIC_PASSWORD", "x")]);
        assert!(restic_env(&c, &d).is_err());
    }

    #[test]
    fn restic_env_gives_only_the_allow_list() {
        let tmp = tempfile::tempdir().unwrap();
        let c = ctx(tmp.path());
        let d = pairs(&[
            ("RESTIC_REPOSITORY", "s3:bucket"),
            ("RESTIC_PASSWORD", "hunter2"),
            ("NTFY_TOPIC", "t"),
            ("OTHER", "o"),
        ]);
        let env = restic_env(&c, &d).unwrap();
        let names: Vec<&str> = env.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(
            names,
            ["RESTIC_REPOSITORY", "RESTIC_PASSWORD", "RESTIC_CACHE_DIR"]
        );
        assert_eq!(env[2].1, c.cache_dir.display().to_string());
    }

    #[test]
    fn generated_topic_is_48_hex_characters() {
        let t = generate_topic().unwrap();
        assert_eq!(t.len(), 48);
        assert!(t.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(t, generate_topic().unwrap());
    }

    #[test]
    fn topic_is_kept_in_the_secrets_file() {
        // The test does not set NTFY_TOPIC. A value from the environment of the test run wins.
        if std::env::var(NTFY_TOPIC).is_ok() {
            return;
        }
        let tmp = tempfile::tempdir().unwrap();
        let c = ctx(tmp.path());
        save(&c, &pairs(&[("RESTIC_REPOSITORY", "s3:bucket")])).unwrap();
        let t = ntfy_topic(&c).unwrap();
        assert_eq!(ntfy_topic(&c).unwrap(), t);
        let d = load(&c).unwrap();
        assert_eq!(get(&d, NTFY_TOPIC), Some(t.as_str()));
        assert_eq!(get(&d, "RESTIC_REPOSITORY"), Some("s3:bucket"));
    }
}
