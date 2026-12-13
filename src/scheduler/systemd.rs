//! systemd user units for Linux.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result};

use super::{Scheduler, job_command, run, run_ignore_failure};
use crate::context::{Context, JOB_NAMES, RDN};
use crate::job::{Job, Schedule};

pub struct Systemd;

/// The days of the week as systemd names them. Index 0 is Sunday, as in launchd.
const WEEKDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

impl Scheduler for Systemd {
    fn install(&self, ctx: &Context, exe: &Path, jobs: &[Job]) -> Result<()> {
        let dir = units_dir(ctx);
        fs::create_dir_all(&dir)
            .with_context(|| format!("Cannot make the directory {}", dir.display()))?;
        for job in jobs {
            for (path, doc) in [
                (
                    unit_path(ctx, job.name, "service"),
                    service_document(exe, job),
                ),
                (unit_path(ctx, job.name, "timer"), timer_document(job)),
            ] {
                fs::write(&path, doc)
                    .with_context(|| format!("Cannot write {}", path.display()))?;
            }
        }
        systemctl(&["daemon-reload"])?;
        for job in jobs {
            let timer = unit_name(job.name, "timer");
            systemctl(&["enable", &timer])?;
            // A timer that runs keeps its old schedule until it starts again.
            systemctl(&["restart", &timer])?;
        }
        Ok(())
    }

    fn uninstall(&self, ctx: &Context) -> Result<()> {
        for name in JOB_NAMES {
            for (suffix, verb) in [("timer", "disable"), ("service", "stop")] {
                let unit = unit_name(name, suffix);
                run_ignore_failure("systemctl", &["--user", verb, "--now", &unit]);
                let path = unit_path(ctx, name, suffix);
                if path.exists() {
                    fs::remove_file(&path)
                        .with_context(|| format!("Cannot remove {}", path.display()))?;
                }
            }
        }
        run_ignore_failure("systemctl", &["--user", "daemon-reload"]);
        Ok(())
    }
}

fn systemctl(args: &[&str]) -> Result<()> {
    let args: Vec<&str> = std::iter::once("--user")
        .chain(args.iter().copied())
        .collect();
    run("systemctl", &args)
}

pub fn unit_name(name: &str, suffix: &str) -> String {
    format!("{RDN}.{name}.{suffix}")
}

fn units_dir(ctx: &Context) -> PathBuf {
    ctx.app_data.join("systemd").join("user")
}

fn unit_path(ctx: &Context, name: &str, suffix: &str) -> PathBuf {
    units_dir(ctx).join(unit_name(name, suffix))
}

/// Quote one argument for `ExecStart=`. systemd removes the quotes and the C escapes, and replaces `%`
/// specifiers and `$` variables. The doubled `%%` and `$$` give the literal characters.
pub fn quote_arg(arg: &str) -> String {
    let mut out = String::from('"');
    for c in arg.chars() {
        match c {
            '\\' => out.push_str(r"\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str(r"\n"),
            '\t' => out.push_str(r"\t"),
            '%' => out.push_str("%%"),
            '$' => out.push_str("$$"),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}

pub fn service_document(exe: &Path, job: &Job) -> String {
    let command: Vec<String> = job_command(exe, job).iter().map(|a| quote_arg(a)).collect();
    let mut s = String::from("[Unit]\n");
    writeln!(s, "Description=serpula: restic {}", job.name).unwrap();
    s.push_str("\n[Service]\nType=oneshot\n");
    writeln!(s, "ExecStart={}", command.join(" ")).unwrap();
    if job.name == "backup" {
        // Exit code 3: the snapshot is not complete. serpula writes a warning. It is not a failure.
        s.push_str("SuccessExitStatus=3\n");
    }
    s.push_str("Nice=19\nIOSchedulingClass=idle\n");
    s
}

pub fn timer_document(job: &Job) -> String {
    let mut s = String::from("[Unit]\n");
    writeln!(s, "Description=serpula: restic {} schedule", job.name).unwrap();
    s.push_str("\n[Timer]\n");
    match job.schedule {
        Schedule::Interval { seconds } => {
            writeln!(s, "OnActiveSec={seconds}s").unwrap();
            writeln!(s, "OnUnitActiveSec={seconds}s").unwrap();
        }
        Schedule::Calendar {
            weekday,
            hour,
            minute,
        } => {
            let day = weekday
                .and_then(|w| WEEKDAYS.get(usize::from(w)))
                .map(|d| format!("{d} "))
                .unwrap_or_default();
            writeln!(s, "OnCalendar={day}*-*-* {hour:02}:{minute:02}:00").unwrap();
            // If the computer was off at the time of the job, start the job as soon as possible.
            s.push_str("Persistent=true\n");
        }
    }
    s.push_str("\n[Install]\nWantedBy=timers.target\n");
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::test_linux;

    fn job(schedule: Schedule) -> Job {
        Job {
            name: "backup",
            schedule,
            args: vec!["backup".into(), "/a b/100%$HOME\\\"".into()],
        }
    }

    #[test]
    fn unit_names_do_not_change() {
        assert_eq!(
            unit_name("backup", "timer"),
            "net.nausicaea.serpula.backup.timer"
        );
        assert_eq!(
            unit_path(&test_linux(), "check", "service"),
            PathBuf::from("/home/u/.config/systemd/user/net.nausicaea.serpula.check.service")
        );
    }

    #[test]
    fn quote_arg_escapes_the_special_characters() {
        assert_eq!(quote_arg("a"), r#""a""#);
        assert_eq!(quote_arg(""), r#""""#);
        assert_eq!(quote_arg("a b\n"), r#""a b\n""#);
        assert_eq!(quote_arg(r#"%h $X \ ""#), r#""%%h $$X \\ \"""#);
    }

    #[test]
    fn service_has_the_command() {
        let doc = service_document(
            Path::new("/home/u/bin/serpula"),
            &job(Schedule::Interval { seconds: 3600 }),
        );
        assert!(doc.contains(
            r#"ExecStart="/home/u/bin/serpula" "job" "backup" "/a b/100%%$$HOME\\\""
"#
        ));
        assert!(doc.contains("Type=oneshot\n"));
        assert!(doc.contains("SuccessExitStatus=3\n"));
        let mut check = job(Schedule::Interval { seconds: 1 });
        check.name = "check";
        assert!(!service_document(Path::new("/s"), &check).contains("SuccessExitStatus"));
    }

    #[test]
    fn timer_has_the_interval() {
        let doc = timer_document(&job(Schedule::Interval { seconds: 3600 }));
        assert!(doc.contains("OnActiveSec=3600s\nOnUnitActiveSec=3600s\n"));
        assert!(!doc.contains("OnCalendar"));
        assert!(doc.contains("WantedBy=timers.target"));
    }

    #[test]
    fn timer_has_the_calendar() {
        let weekly = timer_document(&job(Schedule::Calendar {
            weekday: Some(0),
            hour: 3,
            minute: 30,
        }));
        assert!(weekly.contains("OnCalendar=Sun *-*-* 03:30:00\nPersistent=true\n"));
        let daily = timer_document(&job(Schedule::Calendar {
            weekday: None,
            hour: 2,
            minute: 0,
        }));
        assert!(daily.contains("OnCalendar=*-*-* 02:00:00\n"));
    }

    #[test]
    fn units_contain_no_secrets_or_environment() {
        let j = job(Schedule::Interval { seconds: 1 });
        let doc = service_document(Path::new("/s"), &j) + &timer_document(&j);
        assert!(!doc.contains("Environment"));
        assert!(!doc.contains("RESTIC_"));
    }
}
