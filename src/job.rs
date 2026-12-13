//! The scheduled jobs and their restic arguments.

use std::path::PathBuf;

use crate::context::{Context, Platform};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Schedule {
    /// Start the job each `seconds` seconds.
    Interval { seconds: u32 },
    /// Start the job at a time of day. `weekday` 0 is Sunday. `None` is each day.
    Calendar {
        weekday: Option<u8>,
        hour: u8,
        minute: u8,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    pub name: &'static str,
    pub schedule: Schedule,
    pub args: Vec<String>,
}

/// The settings of `serpula install` that the jobs use.
#[derive(Debug, Clone)]
pub struct JobSettings {
    pub tags: Vec<String>,
    pub exclude_caches: bool,
    pub default_excludes: bool,
    pub excludes: Vec<String>,
    pub sources: Vec<PathBuf>,
    pub keep_hourly: u32,
    pub keep_daily: u32,
    pub keep_weekly: u32,
    pub keep_monthly: u32,
    pub keep_yearly: u32,
    pub read_data_subset: String,
}

pub fn jobs(ctx: &Context, s: &JobSettings) -> Vec<Job> {
    vec![
        Job {
            name: "backup",
            schedule: Schedule::Interval { seconds: 3600 },
            args: backup_args(ctx, s),
        },
        Job {
            name: "forget",
            schedule: Schedule::Calendar {
                weekday: Some(0),
                hour: 3,
                minute: 30,
            },
            args: vec![
                "forget".into(),
                "--json".into(),
                "--prune".into(),
                format!("--keep-hourly={}", s.keep_hourly),
                format!("--keep-daily={}", s.keep_daily),
                format!("--keep-weekly={}", s.keep_weekly),
                format!("--keep-monthly={}", s.keep_monthly),
                format!("--keep-yearly={}", s.keep_yearly),
            ],
        },
        Job {
            name: "check",
            schedule: Schedule::Calendar {
                weekday: None,
                hour: 2,
                minute: 0,
            },
            args: vec![
                "check".into(),
                "--json".into(),
                format!("--read-data-subset={}", s.read_data_subset),
            ],
        },
    ]
}

fn backup_args(ctx: &Context, s: &JobSettings) -> Vec<String> {
    let mut a = vec!["backup".to_string(), "--json".to_string()];
    if !s.tags.is_empty() {
        a.push(format!("--tag={}", s.tags.join(",")));
    }
    if s.exclude_caches {
        a.push("--exclude-caches".into());
    }
    if s.default_excludes {
        a.extend(default_excludes(ctx));
    }
    a.extend(s.excludes.iter().map(|e| format!("--exclude={e}")));
    a.extend(s.sources.iter().map(|p| p.display().to_string()));
    a
}

/// The default excludes of each platform: caches, temporary files and files that the operating system
/// locks. A locked file causes restic exit code 3 on each backup.
pub fn default_excludes(ctx: &Context) -> Vec<String> {
    let path = |base: &PathBuf, rel: &[&str]| {
        rel.iter()
            .fold(base.clone(), |p, r| p.join(r))
            .display()
            .to_string()
    };
    match ctx.platform {
        Platform::MacOs => {
            let (h, l) = (&ctx.home, &ctx.app_data);
            [
                path(h, &[".Trash"]),
                path(l, &["Caches"]),
                path(l, &["Logs"]),
                path(l, &["Containers", "*", "Data", "Library", "Caches"]),
                ".DS_Store".into(),
            ]
            .into_iter()
            .map(|p| format!("--exclude={p}"))
            .collect()
        }
        Platform::Windows => {
            let l = &ctx.app_data;
            let patterns = [
                // The registry hives of the user. Windows locks them.
                "ntuser.dat*".to_string(),
                "ntuser.ini".into(),
                "UsrClass.dat*".into(),
                // System files. They are only in a backup of a full drive.
                "$Recycle.Bin".into(),
                "System Volume Information".into(),
                "pagefile.sys".into(),
                "hiberfil.sys".into(),
                "swapfile.sys".into(),
                // Temporary files and caches.
                path(l, &["Temp"]),
                path(l, &["Microsoft", "Windows", "INetCache"]),
                path(l, &["Microsoft", "Windows", "WebCache"]),
                path(l, &["Microsoft", "Windows", "Explorer"]),
                path(l, &["Microsoft", "Edge", "User Data", "*", "Cache"]),
                path(l, &["Google", "Chrome", "User Data", "*", "Cache"]),
                path(l, &["Mozilla", "Firefox", "Profiles", "*", "cache2"]),
            ];
            let mut args: Vec<String> = patterns
                .into_iter()
                .map(|p| format!("--iexclude={p}"))
                .collect();
            // Do not download files that OneDrive keeps only in the cloud.
            args.push("--exclude-cloud-files".into());
            args
        }
        Platform::Linux => {
            // The XDG base directories are the parents of the directories of serpula.
            let parent = |p: &PathBuf| p.parent().unwrap_or(p).to_path_buf();
            let (cache, data) = (parent(&ctx.cache_dir), parent(&ctx.data_dir));
            [
                cache.display().to_string(),
                path(&data, &["Trash"]),
                path(&ctx.home, &[".thumbnails"]),
            ]
            .into_iter()
            .map(|p| format!("--exclude={p}"))
            .collect()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::{test_linux, test_macos, test_windows};

    fn settings() -> JobSettings {
        JobSettings {
            tags: vec!["host".into(), "extra".into()],
            exclude_caches: true,
            default_excludes: false,
            excludes: vec!["*.tmp".into()],
            sources: vec![PathBuf::from("/src")],
            keep_hourly: 24,
            keep_daily: 14,
            keep_weekly: 4,
            keep_monthly: 12,
            keep_yearly: 10,
            read_data_subset: "10%".into(),
        }
    }

    #[test]
    fn backup_job_has_the_arguments() {
        let j = &jobs(&test_macos(), &settings())[0];
        assert_eq!(j.name, "backup");
        assert_eq!(j.schedule, Schedule::Interval { seconds: 3600 });
        assert_eq!(
            j.args,
            [
                "backup",
                "--json",
                "--tag=host,extra",
                "--exclude-caches",
                "--exclude=*.tmp",
                "/src"
            ]
        );
    }

    #[test]
    fn backup_job_without_tags_and_caches() {
        let mut s = settings();
        s.tags.clear();
        s.exclude_caches = false;
        let j = &jobs(&test_macos(), &s)[0];
        assert_eq!(j.args, ["backup", "--json", "--exclude=*.tmp", "/src"]);
    }

    #[test]
    fn forget_and_check_jobs_have_the_arguments() {
        let all = jobs(&test_macos(), &settings());
        assert_eq!(all[1].name, "forget");
        assert_eq!(
            all[1].args,
            [
                "forget",
                "--json",
                "--prune",
                "--keep-hourly=24",
                "--keep-daily=14",
                "--keep-weekly=4",
                "--keep-monthly=12",
                "--keep-yearly=10"
            ]
        );
        assert_eq!(all[2].name, "check");
        assert_eq!(all[2].args, ["check", "--json", "--read-data-subset=10%"]);
    }

    #[test]
    fn default_excludes_come_before_the_user_excludes() {
        let mut s = settings();
        s.default_excludes = true;
        let args = &jobs(&test_macos(), &s)[0].args;
        let first_default = args.iter().position(|a| a.contains(".Trash")).unwrap();
        let user = args.iter().position(|a| a == "--exclude=*.tmp").unwrap();
        assert!(first_default < user);
    }

    #[test]
    fn macos_default_excludes() {
        let c = test_macos();
        let e = default_excludes(&c);
        let arg = |p: PathBuf| format!("--exclude={}", p.display());
        assert!(e.contains(&arg(c.home.join(".Trash"))));
        assert!(e.contains(&arg(c.app_data.join("Caches"))));
        assert!(e.iter().all(|a| a.starts_with("--exclude=")));
    }

    #[test]
    fn windows_default_excludes_ignore_case_and_cloud_files() {
        let e = default_excludes(&test_windows());
        assert!(e.contains(&"--iexclude=ntuser.dat*".to_string()));
        assert!(e.contains(&"--exclude-cloud-files".to_string()));
        assert!(e.iter().any(|a| a.contains("Temp")));
        assert!(!e.iter().any(|a| a.starts_with("--exclude=")));
    }

    #[test]
    fn linux_default_excludes() {
        let c = test_linux();
        let arg = |p: PathBuf| format!("--exclude={}", p.display());
        assert_eq!(
            default_excludes(&c),
            [
                arg(c.home.join(".cache")),
                arg(c.home.join(".local").join("share").join("Trash")),
                arg(c.home.join(".thumbnails")),
            ]
        );
    }
}
