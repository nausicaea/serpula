//! launchd agents for macOS.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result};

use super::{Scheduler, job_command, run, run_ignore_failure, xml_escape};
use crate::context::{Context, JOB_NAMES, RDN};
use crate::job::{Job, Schedule};

pub struct Launchd;

impl Scheduler for Launchd {
    fn install(&self, ctx: &Context, exe: &Path, jobs: &[Job]) -> Result<()> {
        let dir = agents_dir(ctx);
        fs::create_dir_all(&dir)
            .with_context(|| format!("Cannot make the directory {}", dir.display()))?;
        for job in jobs {
            let path = plist_path(ctx, job.name);
            fs::write(&path, plist_document(exe, job))
                .with_context(|| format!("Cannot write {}", path.display()))?;
            let path = path.display().to_string();
            // bootstrap fails if the agent is loaded. Unload it first.
            run_ignore_failure("launchctl", &["bootout", &service_target(job.name)]);
            run("launchctl", &["bootstrap", &domain_target(), &path])?;
        }
        Ok(())
    }

    fn uninstall(&self, ctx: &Context) -> Result<()> {
        for name in JOB_NAMES {
            run_ignore_failure("launchctl", &["bootout", &service_target(name)]);
            let path = plist_path(ctx, name);
            if path.exists() {
                fs::remove_file(&path)
                    .with_context(|| format!("Cannot remove {}", path.display()))?;
            }
        }
        Ok(())
    }
}

pub fn plist_label(name: &str) -> String {
    format!("{RDN}.{name}")
}

fn agents_dir(ctx: &Context) -> PathBuf {
    ctx.app_data.join("LaunchAgents")
}

fn plist_path(ctx: &Context, name: &str) -> PathBuf {
    agents_dir(ctx).join(format!("{}.plist", plist_label(name)))
}

fn domain_target() -> String {
    // SAFETY: getuid has no preconditions and cannot fail.
    #[cfg(unix)]
    let uid = unsafe { libc::getuid() };
    #[cfg(not(unix))]
    let uid = 0;
    format!("gui/{uid}")
}

fn service_target(name: &str) -> String {
    format!("{}/{}", domain_target(), plist_label(name))
}

pub fn plist_document(exe: &Path, job: &Job) -> String {
    let mut s = String::from(concat!(
        r#"<?xml version="1.0" encoding="UTF-8"?>"#,
        "\n",
        r#"<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">"#,
        "\n<plist version=\"1.0\">\n<dict>\n"
    ));
    let key = |s: &mut String, k: &str| writeln!(s, "  <key>{k}</key>").unwrap();
    key(&mut s, "Label");
    writeln!(s, "  <string>{}</string>", plist_label(job.name)).unwrap();
    key(&mut s, "ProgramArguments");
    s.push_str("  <array>\n");
    for arg in job_command(exe, job) {
        writeln!(s, "    <string>{}</string>", xml_escape(&arg)).unwrap();
    }
    s.push_str("  </array>\n");
    match job.schedule {
        Schedule::Interval { seconds } => {
            key(&mut s, "StartInterval");
            writeln!(s, "  <integer>{seconds}</integer>").unwrap();
        }
        Schedule::Calendar {
            weekday,
            hour,
            minute,
        } => {
            key(&mut s, "StartCalendarInterval");
            s.push_str("  <dict>\n");
            if let Some(w) = weekday {
                writeln!(s, "    <key>Weekday</key>\n    <integer>{w}</integer>").unwrap();
            }
            writeln!(s, "    <key>Hour</key>\n    <integer>{hour}</integer>").unwrap();
            writeln!(s, "    <key>Minute</key>\n    <integer>{minute}</integer>").unwrap();
            s.push_str("  </dict>\n");
        }
    }
    key(&mut s, "RunAtLoad");
    s.push_str("  <false/>\n");
    key(&mut s, "ProcessType");
    s.push_str("  <string>Background</string>\n");
    key(&mut s, "LowPriorityIO");
    s.push_str("  <true/>\n");
    s.push_str("</dict>\n</plist>\n");
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::test_macos;

    fn job(schedule: Schedule) -> Job {
        Job {
            name: "backup",
            schedule,
            args: vec!["backup".into(), "/a & b".into()],
        }
    }

    #[test]
    fn plist_labels_do_not_change() {
        assert_eq!(plist_label("backup"), "net.nausicaea.serpula.backup");
        assert_eq!(
            plist_path(&test_macos(), "check"),
            PathBuf::from("/Users/u/Library/LaunchAgents/net.nausicaea.serpula.check.plist")
        );
    }

    #[test]
    fn plist_has_the_arguments_and_the_interval() {
        let doc = plist_document(
            Path::new("/bin/serpula"),
            &job(Schedule::Interval { seconds: 3600 }),
        );
        assert!(doc.contains("<string>net.nausicaea.serpula.backup</string>"));
        assert!(doc.contains(
            "<string>/bin/serpula</string>\n    <string>job</string>\n    <string>backup</string>\n    <string>/a &amp; b</string>"
        ));
        assert!(doc.contains("<key>StartInterval</key>\n  <integer>3600</integer>"));
        assert!(doc.contains("<key>RunAtLoad</key>\n  <false/>"));
    }

    #[test]
    fn plist_has_the_calendar() {
        let doc = plist_document(
            Path::new("/s"),
            &job(Schedule::Calendar {
                weekday: Some(0),
                hour: 3,
                minute: 30,
            }),
        );
        assert!(doc.contains("<key>Weekday</key>\n    <integer>0</integer>"));
        assert!(doc.contains("<key>Hour</key>\n    <integer>3</integer>"));
        assert!(doc.contains("<key>Minute</key>\n    <integer>30</integer>"));
        let daily = plist_document(
            Path::new("/s"),
            &job(Schedule::Calendar {
                weekday: None,
                hour: 2,
                minute: 0,
            }),
        );
        assert!(!daily.contains("Weekday"));
    }

    #[test]
    fn plist_contains_no_secrets_or_environment() {
        let doc = plist_document(Path::new("/s"), &job(Schedule::Interval { seconds: 1 }));
        assert!(!doc.contains("EnvironmentVariables"));
        assert!(!doc.contains("RESTIC_"));
    }
}
