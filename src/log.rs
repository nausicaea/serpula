//! The log files of the scheduled jobs, and their rotation.
//!
//! Before a job starts, serpula rotates each log file that is larger than `MAX_BYTES`:
//! `NAME.log` becomes `NAME.log.1.gz`, `NAME.log.1.gz` becomes `NAME.log.2.gz`, and so on. serpula deletes
//! the file after `NAME.log.KEEP.gz`.

use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result};
use flate2::Compression;
use flate2::write::GzEncoder;

use crate::context::Context;

/// A log file that is larger than this gets a rotation.
pub const MAX_BYTES: u64 = 10 * 1024 * 1024;
/// The number of compressed log files that serpula keeps for each log file.
pub const KEEP: u32 = 5;

/// The path of the compressed log file with the number `n`.
pub fn archive_path(path: &Path, n: u32) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(format!(".{n}.gz"));
    PathBuf::from(name)
}

/// Rotate and compress the log file if it is larger than `max_bytes`.
pub fn rotate(path: &Path, max_bytes: u64) -> Result<()> {
    match fs::metadata(path) {
        Ok(m) if m.len() > max_bytes => {}
        _ => return Ok(()),
    }
    remove_if_exists(&archive_path(path, KEEP))?;
    for n in (1..KEEP).rev() {
        let from = archive_path(path, n);
        if from.exists() {
            fs::rename(&from, archive_path(path, n + 1))?;
        }
    }
    let target = archive_path(path, 1);
    let tmp = target.with_extension("gz.tmp");
    compress(path, &tmp).with_context(|| format!("Cannot compress {}", path.display()))?;
    fs::rename(&tmp, &target)?;
    fs::remove_file(path)?;
    Ok(())
}

fn compress(from: &Path, to: &Path) -> io::Result<()> {
    let mut input = File::open(from)?;
    let mut enc = GzEncoder::new(File::create(to)?, Compression::default());
    io::copy(&mut input, &mut enc)?;
    enc.finish()?.sync_all()
}

fn remove_if_exists(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// Open a log file to append to it.
pub fn open(ctx: &Context, name: &str, stream: &str) -> Result<File> {
    fs::create_dir_all(&ctx.log_dir)?;
    let path = ctx.log_file(name, stream);
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .with_context(|| format!("Cannot open {}", path.display()))
}

/// Rotate the log file if necessary, then open it to append to it.
pub fn rotate_and_open(ctx: &Context, name: &str, stream: &str) -> Result<File> {
    let path = ctx.log_file(name, stream);
    // A failed rotation must not stop the backup. The log file then continues to grow.
    let _ = rotate(&path, MAX_BYTES);
    open(ctx, name, stream)
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::read::GzDecoder;
    use std::io::Read;

    fn gunzip(path: &Path) -> Vec<u8> {
        let mut out = Vec::new();
        GzDecoder::new(File::open(path).unwrap())
            .read_to_end(&mut out)
            .unwrap();
        out
    }

    #[test]
    fn archive_path_appends_the_number() {
        assert_eq!(
            archive_path(Path::new("d/backup.stdout.log"), 2),
            PathBuf::from("d/backup.stdout.log.2.gz")
        );
    }

    #[test]
    fn small_files_do_not_rotate() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("a.log");
        fs::write(&path, b"12345").unwrap();
        rotate(&path, 5).unwrap();
        assert!(path.exists());
        assert!(!archive_path(&path, 1).exists());
        rotate(&tmp.path().join("missing.log"), 0).unwrap();
    }

    #[test]
    fn large_files_are_compressed() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("a.log");
        fs::write(&path, b"line\n".repeat(100)).unwrap();
        rotate(&path, 10).unwrap();
        assert!(!path.exists());
        assert_eq!(gunzip(&archive_path(&path, 1)), b"line\n".repeat(100));
    }

    #[test]
    fn rotation_keeps_only_keep_files() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("a.log");
        for i in 0..=KEEP + 1 {
            fs::write(&path, format!("generation {i}")).unwrap();
            rotate(&path, 0).unwrap();
        }
        for n in 1..=KEEP {
            let expected = format!("generation {}", KEEP + 2 - n);
            assert_eq!(gunzip(&archive_path(&path, n)), expected.as_bytes());
        }
        assert!(!archive_path(&path, KEEP + 1).exists());
    }
}
