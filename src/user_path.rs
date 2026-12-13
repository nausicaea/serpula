//! The command `serpula` in the PATH of the user (ADR-0006).
//!
//! - macOS and Linux: `~/.local/bin/serpula` is a symbolic link to the installed copy. If `~/.local/bin`
//!   is not in the PATH, serpula adds a block of lines to the login profile of the shell.
//! - Windows: `DATA\path\serpula.cmd` starts the installed copy. serpula adds `DATA\path` to the PATH
//!   of the user in the registry.
//!
//! The functions do not replace or remove files that serpula did not write.

use std::ffi::OsStr;
use std::path::Path;

use anyhow::Result;

use crate::context::Context;

/// Add the command `serpula` to the PATH. Return `true` if the user must open a new terminal before
/// the command `serpula` operates.
pub fn install(ctx: &Context) -> Result<bool> {
    let path = std::env::var_os("PATH");
    let shell = std::env::var_os("SHELL");
    imp::install(ctx, shell.as_deref(), path.as_deref())?;
    Ok(!in_path(path.as_deref(), &ctx.command_dir))
}

/// Remove the command `serpula` and the changes of `install`.
pub fn uninstall(ctx: &Context) -> Result<()> {
    imp::uninstall(ctx)
}

fn in_path(path: Option<&OsStr>, dir: &Path) -> bool {
    path.is_some_and(|p| std::env::split_paths(p).any(|d| d == dir))
}

/// The first line of the block in a login profile.
#[cfg_attr(windows, allow(dead_code))]
const BLOCK_BEGIN: &str = "# serpula: begin. `serpula uninstall` removes these lines.";
/// The last line of the block in a login profile.
#[cfg_attr(windows, allow(dead_code))]
const BLOCK_END: &str = "# serpula: end";
#[cfg_attr(windows, allow(dead_code))]
const BLOCK_EXPORT: &str = r#"export PATH="$HOME/.local/bin:$PATH""#;

/// Add the block to the content of a login profile. Return `None` if the block exists.
#[cfg_attr(windows, allow(dead_code))]
fn add_block(content: &str) -> Option<String> {
    if content.lines().any(|l| l == BLOCK_BEGIN) {
        return None;
    }
    let mut out = content.to_string();
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(&format!("{BLOCK_BEGIN}\n{BLOCK_EXPORT}\n{BLOCK_END}\n"));
    Some(out)
}

/// Remove the block from the content of a login profile. Return `None` if there is no block.
#[cfg_attr(windows, allow(dead_code))]
fn remove_block(content: &str) -> Option<String> {
    let lines: Vec<&str> = content.split_inclusive('\n').collect();
    let trim = |l: &str| l.trim_end_matches(['\r', '\n']).to_string();
    let begin = lines.iter().position(|l| trim(l) == BLOCK_BEGIN)?;
    let end = begin + lines[begin..].iter().position(|l| trim(l) == BLOCK_END)?;
    Some([&lines[..begin], &lines[end + 1..]].concat().concat())
}

/// The login profile of a shell, from the value of `SHELL`. bash reads only the first file that exists
/// of `.bash_profile`, `.bash_login` and `.profile`. Thus serpula changes that file.
#[cfg_attr(windows, allow(dead_code))]
fn login_profile(home: &Path, shell: Option<&OsStr>) -> Option<std::path::PathBuf> {
    let name = Path::new(shell?).file_name()?.to_str()?;
    match name {
        "zsh" => Some(home.join(".zprofile")),
        "bash" => {
            let files = [".bash_profile", ".bash_login", ".profile"].map(|f| home.join(f));
            Some(
                files
                    .iter()
                    .find(|f| f.exists())
                    .unwrap_or(&files[0])
                    .clone(),
            )
        }
        _ => None,
    }
}

/// The files that can contain the block. `uninstall` examines all of them.
#[cfg_attr(windows, allow(dead_code))]
const PROFILES: [&str; 4] = [".zprofile", ".bash_profile", ".bash_login", ".profile"];

/// Windows: the command script. It is one line, so that cmd.exe does not read the file again after
/// serpula stops. `serpula uninstall` removes the file while it runs.
#[cfg_attr(not(windows), allow(dead_code))]
const COMMAND_SCRIPT: &str = "@\"%~dp0..\\bin\\serpula.exe\" %* & exit /b\r\n";

#[cfg_attr(not(windows), allow(dead_code))]
fn same_dir(a: &str, b: &str) -> bool {
    let norm = |s: &str| s.trim_end_matches(['\\', '/']).to_lowercase();
    norm(a) == norm(b)
}

/// Windows: add a directory to the end of a PATH value. Return `None` if the value contains it.
#[cfg_attr(not(windows), allow(dead_code))]
fn add_to_path_list(list: &str, dir: &str) -> Option<String> {
    if list.split(';').any(|e| same_dir(e, dir)) {
        return None;
    }
    let base = list.trim_end_matches(';');
    Some(if base.is_empty() {
        dir.to_string()
    } else {
        format!("{base};{dir}")
    })
}

/// Windows: remove a directory from a PATH value. Return `None` if the value does not contain it.
#[cfg_attr(not(windows), allow(dead_code))]
fn remove_from_path_list(list: &str, dir: &str) -> Option<String> {
    if !list.split(';').any(|e| same_dir(e, dir)) {
        return None;
    }
    Some(
        list.split(';')
            .filter(|e| !same_dir(e, dir))
            .collect::<Vec<_>>()
            .join(";"),
    )
}

#[cfg(unix)]
mod imp {
    use std::ffi::OsStr;
    use std::fs;
    use std::io::ErrorKind;

    use anyhow::{Context as _, Result, bail};

    use super::{PROFILES, add_block, in_path, login_profile, remove_block};
    use crate::context::Context;

    pub fn install(ctx: &Context, shell: Option<&OsStr>, path: Option<&OsStr>) -> Result<()> {
        let link = ctx.command_file();
        let target = ctx.serpula_exe();
        match fs::symlink_metadata(&link) {
            Ok(m) if m.is_symlink() && fs::read_link(&link)? == target => {}
            Ok(_) => bail!(
                "{} exists. serpula does not replace it. Remove it and do the installation again",
                link.display()
            ),
            Err(e) if e.kind() == ErrorKind::NotFound => {
                fs::create_dir_all(&ctx.command_dir).with_context(|| {
                    format!("Cannot make the directory {}", ctx.command_dir.display())
                })?;
                std::os::unix::fs::symlink(&target, &link)
                    .with_context(|| format!("Cannot make the link {}", link.display()))?;
            }
            Err(e) => return Err(e).with_context(|| format!("Cannot read {}", link.display())),
        }
        if in_path(path, &ctx.command_dir) {
            return Ok(());
        }
        let Some(profile) = login_profile(&ctx.home, shell) else {
            bail!(
                "serpula cannot change the PATH of your shell. Add {} to the PATH",
                ctx.command_dir.display()
            );
        };
        let content = match fs::read_to_string(&profile) {
            Ok(c) => c,
            Err(e) if e.kind() == ErrorKind::NotFound => String::new(),
            Err(e) => return Err(e).with_context(|| format!("Cannot read {}", profile.display())),
        };
        if let Some(new) = add_block(&content) {
            fs::write(&profile, new)
                .with_context(|| format!("Cannot write {}", profile.display()))?;
        }
        Ok(())
    }

    pub fn uninstall(ctx: &Context) -> Result<()> {
        let link = ctx.command_file();
        if fs::symlink_metadata(&link).is_ok_and(|m| m.is_symlink())
            && fs::read_link(&link)? == ctx.serpula_exe()
        {
            fs::remove_file(&link).with_context(|| format!("Cannot remove {}", link.display()))?;
        }
        // Other programs can use the directory. Keep it in the PATH if it is not empty.
        let empty = match fs::read_dir(&ctx.command_dir) {
            Ok(mut entries) => entries.next().is_none(),
            Err(_) => true,
        };
        if !empty {
            return Ok(());
        }
        for name in PROFILES {
            let profile = ctx.home.join(name);
            let Ok(content) = fs::read_to_string(&profile) else {
                continue;
            };
            if let Some(new) = remove_block(&content) {
                fs::write(&profile, new)
                    .with_context(|| format!("Cannot write {}", profile.display()))?;
            }
        }
        Ok(())
    }
}

#[cfg(windows)]
mod imp {
    use std::ffi::OsStr;
    use std::fs;

    use anyhow::{Context as _, Result};

    use super::{COMMAND_SCRIPT, add_to_path_list, remove_from_path_list};
    use crate::context::Context;

    pub fn install(ctx: &Context, _shell: Option<&OsStr>, _path: Option<&OsStr>) -> Result<()> {
        let file = ctx.command_file();
        fs::create_dir_all(&ctx.command_dir)
            .with_context(|| format!("Cannot make the directory {}", ctx.command_dir.display()))?;
        if fs::read_to_string(&file).ok().as_deref() != Some(COMMAND_SCRIPT) {
            fs::write(&file, COMMAND_SCRIPT)
                .with_context(|| format!("Cannot write {}", file.display()))?;
        }
        let dir = ctx.command_dir.display().to_string();
        let (kind, value) = registry::read_user_path()?;
        if let Some(new) = add_to_path_list(&value, &dir) {
            registry::write_user_path(kind, &new)?;
        }
        Ok(())
    }

    pub fn uninstall(ctx: &Context) -> Result<()> {
        let dir = ctx.command_dir.display().to_string();
        let (kind, value) = registry::read_user_path()?;
        if let Some(new) = remove_from_path_list(&value, &dir) {
            registry::write_user_path(kind, &new)?;
        }
        let file = ctx.command_file();
        match fs::remove_file(&file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                return Err(e).with_context(|| format!("Cannot remove {}", file.display()));
            }
            _ => {}
        }
        let _ = fs::remove_dir(&ctx.command_dir);
        Ok(())
    }

    /// The value `Path` of the key `HKEY_CURRENT_USER\Environment`.
    mod registry {
        use std::ptr::null_mut;

        use anyhow::{Result, bail};
        use windows_sys::Win32::Foundation::{
            ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, ERROR_SUCCESS,
        };
        use windows_sys::Win32::System::Registry::{
            HKEY_CURRENT_USER, REG_EXPAND_SZ, REG_VALUE_TYPE, RRF_NOEXPAND, RRF_RT_REG_EXPAND_SZ,
            RRF_RT_REG_SZ, RegGetValueW, RegSetKeyValueW,
        };
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            HWND_BROADCAST, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_SETTINGCHANGE,
        };

        fn wide(s: &str) -> Vec<u16> {
            s.encode_utf16().chain(std::iter::once(0)).collect()
        }

        /// Read the value without expansion. Return its type and its text. A missing value is empty.
        pub fn read_user_path() -> Result<(REG_VALUE_TYPE, String)> {
            let (key, name) = (wide("Environment"), wide("Path"));
            let flags = RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ | RRF_NOEXPAND;
            let mut buf: Vec<u16> = vec![0; 1024];
            loop {
                let mut kind: REG_VALUE_TYPE = 0;
                let mut bytes = (buf.len() * 2) as u32;
                // SAFETY: The strings end with NUL. `bytes` is the size of `buf` in bytes.
                let rc = unsafe {
                    RegGetValueW(
                        HKEY_CURRENT_USER,
                        key.as_ptr(),
                        name.as_ptr(),
                        flags,
                        &mut kind,
                        buf.as_mut_ptr().cast(),
                        &mut bytes,
                    )
                };
                match rc {
                    ERROR_SUCCESS => {
                        buf.truncate(bytes as usize / 2);
                        while buf.last() == Some(&0) {
                            buf.pop();
                        }
                        return Ok((kind, String::from_utf16(&buf)?));
                    }
                    ERROR_FILE_NOT_FOUND => return Ok((REG_EXPAND_SZ, String::new())),
                    ERROR_MORE_DATA => buf.resize(bytes as usize / 2 + 1, 0),
                    rc => bail!("Cannot read the PATH of the user from the registry (error {rc})"),
                }
            }
        }

        /// Write the value and tell the other programs about the change. Programs that start after
        /// the change, for example a new terminal, get the new PATH.
        pub fn write_user_path(kind: REG_VALUE_TYPE, value: &str) -> Result<()> {
            let (key, name, data) = (wide("Environment"), wide("Path"), wide(value));
            // SAFETY: The strings end with NUL. The size is the size of `data` in bytes.
            let rc = unsafe {
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    key.as_ptr(),
                    name.as_ptr(),
                    kind,
                    data.as_ptr().cast(),
                    (data.len() * 2) as u32,
                )
            };
            if rc != ERROR_SUCCESS {
                bail!("Cannot write the PATH of the user to the registry (error {rc})");
            }
            let area = wide("Environment");
            // SAFETY: `area` ends with NUL and is valid during the call.
            unsafe {
                SendMessageTimeoutW(
                    HWND_BROADCAST,
                    WM_SETTINGCHANGE,
                    0,
                    area.as_ptr() as isize,
                    SMTO_ABORTIFHUNG,
                    5000,
                    null_mut(),
                );
            }
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_block_adds_the_block_once() {
        let once = add_block("export A=1").unwrap();
        assert_eq!(
            once,
            format!("export A=1\n{BLOCK_BEGIN}\n{BLOCK_EXPORT}\n{BLOCK_END}\n")
        );
        assert_eq!(add_block(&once), None);
        assert!(add_block("").unwrap().starts_with(BLOCK_BEGIN));
    }

    #[test]
    fn remove_block_keeps_the_other_lines() {
        let content = format!("a\n{}b\n", add_block("").unwrap());
        assert_eq!(remove_block(&content).unwrap(), "a\nb\n");
        assert_eq!(remove_block(&add_block("x\n").unwrap()).unwrap(), "x\n");
        assert_eq!(remove_block("a\nb\n"), None);
        let crlf = format!("a\r\n{BLOCK_BEGIN}\r\n{BLOCK_EXPORT}\r\n{BLOCK_END}\r\nb\r\n");
        assert_eq!(remove_block(&crlf).unwrap(), "a\r\nb\r\n");
    }

    #[test]
    fn login_profile_follows_the_shell() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let zsh = login_profile(home, Some(OsStr::new("/bin/zsh")));
        assert_eq!(zsh, Some(home.join(".zprofile")));
        let bash = || login_profile(home, Some(OsStr::new("/bin/bash")));
        assert_eq!(bash(), Some(home.join(".bash_profile")));
        std::fs::write(home.join(".profile"), "").unwrap();
        assert_eq!(bash(), Some(home.join(".profile")));
        assert_eq!(login_profile(home, Some(OsStr::new("/usr/bin/fish"))), None);
        assert_eq!(login_profile(home, None), None);
    }

    #[test]
    fn path_list_add_and_remove() {
        let dir = r"C:\Users\u\AppData\Local\net.nausicaea.serpula\path";
        assert_eq!(add_to_path_list("", dir).unwrap(), dir);
        let added = add_to_path_list(r"%USERPROFILE%\bin;", dir).unwrap();
        assert_eq!(added, format!(r"%USERPROFILE%\bin;{dir}"));
        assert_eq!(add_to_path_list(&added, &dir.to_uppercase()), None);
        assert_eq!(add_to_path_list(&format!(r"{dir}\"), dir), None);
        assert_eq!(
            remove_from_path_list(&added, dir).unwrap(),
            r"%USERPROFILE%\bin"
        );
        assert_eq!(remove_from_path_list(r"C:\a;C:\b", dir), None);
    }

    #[test]
    fn command_script_starts_the_installed_copy() {
        assert_eq!(
            COMMAND_SCRIPT,
            "@\"%~dp0..\\bin\\serpula.exe\" %* & exit /b\r\n"
        );
        assert_eq!(COMMAND_SCRIPT.lines().count(), 1);
    }

    #[test]
    fn in_path_compares_directories() {
        let path = std::env::join_paths(["/a/b", "/c"]).unwrap();
        assert!(in_path(Some(&path), Path::new("/a/b/")));
        assert!(!in_path(Some(&path), Path::new("/a")));
        assert!(!in_path(None, Path::new("/a")));
    }

    #[cfg(unix)]
    mod unix {
        use super::super::*;
        use crate::context::{Context, Platform};
        use std::fs;

        fn context(tmp: &Path) -> Context {
            let c = Context::new(Platform::MacOs, tmp.into(), tmp.join("Library"), "h".into());
            c.ensure_directories().unwrap();
            fs::write(c.serpula_exe(), "").unwrap();
            c
        }

        #[test]
        fn install_makes_the_link_and_the_block() {
            let tmp = tempfile::tempdir().unwrap();
            let c = context(tmp.path());
            let zsh = Some(OsStr::new("/bin/zsh"));
            imp::install(&c, zsh, Some(OsStr::new("/usr/bin"))).unwrap();
            imp::install(&c, zsh, Some(OsStr::new("/usr/bin"))).unwrap();
            assert_eq!(fs::read_link(c.command_file()).unwrap(), c.serpula_exe());
            let profile = fs::read_to_string(tmp.path().join(".zprofile")).unwrap();
            assert_eq!(profile.matches(BLOCK_BEGIN).count(), 1);

            uninstall(&c).unwrap();
            assert!(fs::symlink_metadata(c.command_file()).is_err());
            assert_eq!(
                fs::read_to_string(tmp.path().join(".zprofile")).unwrap(),
                ""
            );
        }

        #[test]
        fn install_does_not_change_the_profile_if_the_path_has_the_directory() {
            let tmp = tempfile::tempdir().unwrap();
            let c = context(tmp.path());
            let path = c.command_dir.clone().into_os_string();
            imp::install(&c, Some(OsStr::new("/bin/zsh")), Some(&path)).unwrap();
            assert!(!tmp.path().join(".zprofile").exists());
        }

        #[test]
        fn install_and_uninstall_keep_files_of_other_programs() {
            let tmp = tempfile::tempdir().unwrap();
            let c = context(tmp.path());
            fs::create_dir_all(&c.command_dir).unwrap();
            fs::write(c.command_file(), "mine").unwrap();
            assert!(imp::install(&c, Some(OsStr::new("/bin/zsh")), None).is_err());
            uninstall(&c).unwrap();
            assert_eq!(fs::read_to_string(c.command_file()).unwrap(), "mine");
        }

        #[test]
        fn uninstall_keeps_the_block_if_the_directory_is_not_empty() {
            let tmp = tempfile::tempdir().unwrap();
            let c = context(tmp.path());
            imp::install(&c, Some(OsStr::new("/bin/zsh")), None).unwrap();
            fs::write(c.command_dir.join("other"), "").unwrap();
            uninstall(&c).unwrap();
            let profile = fs::read_to_string(tmp.path().join(".zprofile")).unwrap();
            assert!(profile.contains(BLOCK_BEGIN));
        }
    }
}
