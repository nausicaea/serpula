//! Task Scheduler tasks for Windows.

use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use anyhow::{Context as _, Result};

use super::{Scheduler, job_command, run, run_ignore_failure, xml_escape};
use crate::context::{Context, JOB_NAMES, RDN};
use crate::job::{Job, Schedule};

pub struct TaskScheduler;

/// Task Scheduler opens a console window for a console program. `conhost.exe --headless` starts serpula
/// without a window.
const CONHOST: &str = r"%SystemRoot%\System32\conhost.exe";

/// The days of the week as Task Scheduler names them. Index 0 is Sunday, as in launchd.
const WEEKDAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];

impl Scheduler for TaskScheduler {
    fn install(&self, ctx: &Context, exe: &Path, jobs: &[Job]) -> Result<()> {
        let user = current_user();
        for job in jobs {
            let path = ctx.data_dir.join(format!("{}.task.xml", job.name));
            fs::write(&path, utf16le_with_bom(&task_document(exe, job, &user)))
                .with_context(|| format!("Cannot write {}", path.display()))?;
            let path_str = path.display().to_string();
            let result = run(
                "schtasks",
                &[
                    "/Create",
                    "/F",
                    "/TN",
                    &task_name(job.name),
                    "/XML",
                    &path_str,
                ],
            );
            let _ = fs::remove_file(&path);
            result?;
        }
        Ok(())
    }

    fn uninstall(&self, _ctx: &Context) -> Result<()> {
        for name in JOB_NAMES {
            run_ignore_failure("schtasks", &["/End", "/TN", &task_name(name)]);
            run_ignore_failure("schtasks", &["/Delete", "/F", "/TN", &task_name(name)]);
        }
        Ok(())
    }
}

/// The tasks are in a folder with the name of the RDN.
pub fn task_name(name: &str) -> String {
    format!(r"\{RDN}\{name}")
}

fn current_user() -> String {
    let user = std::env::var("USERNAME").unwrap_or_default();
    match std::env::var("USERDOMAIN") {
        Ok(domain) if !domain.is_empty() => format!(r"{domain}\{user}"),
        _ => user,
    }
}

/// schtasks reads task XML reliably only in UTF-16.
fn utf16le_with_bom(s: &str) -> Vec<u8> {
    std::iter::once(0xFEFF)
        .chain(s.encode_utf16())
        .flat_map(u16::to_le_bytes)
        .collect()
}

/// Quote one argument for the command line of a Windows program (the rules of the Microsoft C runtime).
pub fn quote_arg(arg: &str) -> String {
    if !arg.is_empty() && !arg.contains([' ', '\t', '\n', '"']) {
        return arg.to_string();
    }
    let mut out = String::from('"');
    let mut backslashes = 0;
    for c in arg.chars() {
        match c {
            '\\' => backslashes += 1,
            '"' => {
                out.extend(std::iter::repeat_n('\\', backslashes * 2 + 1));
                out.push('"');
                backslashes = 0;
            }
            _ => {
                out.extend(std::iter::repeat_n('\\', backslashes));
                out.push(c);
                backslashes = 0;
            }
        }
    }
    out.extend(std::iter::repeat_n('\\', backslashes * 2));
    out.push('"');
    out
}

pub fn task_document(exe: &Path, job: &Job, user: &str) -> String {
    let arguments: Vec<String> = std::iter::once("--headless".to_string())
        .chain(job_command(exe, job).iter().map(|a| quote_arg(a)))
        .collect();
    let trigger = match job.schedule {
        Schedule::Interval { seconds } => {
            let minutes = (seconds / 60).max(1);
            format!(
                "    <TimeTrigger>\n      <StartBoundary>2026-01-01T00:00:00</StartBoundary>\n      \
             <Repetition><Interval>PT{minutes}M</Interval></Repetition>\n    </TimeTrigger>"
            )
        }
        Schedule::Calendar {
            weekday,
            hour,
            minute,
        } => {
            let schedule = match weekday {
                Some(w) => format!(
                    "<ScheduleByWeek><WeeksInterval>1</WeeksInterval><DaysOfWeek><{0} /></DaysOfWeek></ScheduleByWeek>",
                    WEEKDAYS[usize::from(w) % 7]
                ),
                None => "<ScheduleByDay><DaysInterval>1</DaysInterval></ScheduleByDay>".to_string(),
            };
            format!(
                "    <CalendarTrigger>\n      <StartBoundary>2026-01-01T{hour:02}:{minute:02}:00</StartBoundary>\n      \
                 {schedule}\n    </CalendarTrigger>"
            )
        }
    };
    let mut s = String::new();
    writeln!(
        s,
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Description>serpula: restic {name}</Description>
  </RegistrationInfo>
  <Triggers>
{trigger}
  </Triggers>
  <Principals>
    <Principal id="Author">
      <UserId>{user}</UserId>
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>LeastPrivilege</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <StartWhenAvailable>true</StartWhenAvailable>
    <RunOnlyIfNetworkAvailable>true</RunOnlyIfNetworkAvailable>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>7</Priority>
  </Settings>
  <Actions Context="Author">
    <Exec>
      <Command>{conhost}</Command>
      <Arguments>{arguments}</Arguments>
    </Exec>
  </Actions>
</Task>"#,
        name = xml_escape(job.name),
        user = xml_escape(user),
        conhost = CONHOST,
        arguments = xml_escape(&arguments.join(" ")),
    )
    .unwrap();
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(schedule: Schedule) -> Job {
        Job {
            name: "backup",
            schedule,
            args: vec!["backup".into(), r"C:\My Files".into()],
        }
    }

    #[test]
    fn task_names_are_in_the_rdn_folder() {
        assert_eq!(task_name("check"), r"\net.nausicaea.serpula\check");
    }

    #[test]
    fn quote_arg_follows_the_windows_rules() {
        assert_eq!(quote_arg("plain"), "plain");
        assert_eq!(quote_arg(""), r#""""#);
        assert_eq!(quote_arg(r"C:\My Files"), r#""C:\My Files""#);
        assert_eq!(quote_arg(r"C:\My Dir\"), r#""C:\My Dir\\""#);
        assert_eq!(quote_arg(r#"a "b""#), r#""a \"b\"""#);
        assert_eq!(quote_arg(r#"a\"b"#), r#""a\\\"b""#);
    }

    #[test]
    fn utf16_has_a_bom() {
        assert_eq!(utf16le_with_bom("A"), [0xFF, 0xFE, 0x41, 0x00]);
    }

    #[test]
    fn task_starts_serpula_without_a_window() {
        let doc = task_document(
            Path::new(r"C:\bin\serpula.exe"),
            &job(Schedule::Interval { seconds: 3600 }),
            r"PC\u",
        );
        assert!(doc.contains(r"<Command>%SystemRoot%\System32\conhost.exe</Command>"));
        assert!(doc.contains(
            r#"<Arguments>--headless C:\bin\serpula.exe job backup &quot;C:\My Files&quot;</Arguments>"#
        ));
        assert!(doc.contains("<Interval>PT60M</Interval>"));
        assert!(doc.contains(r"<UserId>PC\u</UserId>"));
        assert!(doc.contains("<LogonType>InteractiveToken</LogonType>"));
        assert!(doc.contains("<RunLevel>LeastPrivilege</RunLevel>"));
        assert!(!doc.contains("RESTIC_"));
    }

    #[test]
    fn task_has_the_calendar() {
        let weekly = task_document(
            Path::new("s"),
            &job(Schedule::Calendar {
                weekday: Some(0),
                hour: 3,
                minute: 30,
            }),
            "u",
        );
        assert!(weekly.contains("<StartBoundary>2026-01-01T03:30:00</StartBoundary>"));
        assert!(weekly.contains("<DaysOfWeek><Sunday /></DaysOfWeek>"));
        let daily = task_document(
            Path::new("s"),
            &job(Schedule::Calendar {
                weekday: None,
                hour: 2,
                minute: 0,
            }),
            "u",
        );
        assert!(daily.contains("<StartBoundary>2026-01-01T02:00:00</StartBoundary>"));
        assert!(daily.contains("<DaysInterval>1</DaysInterval>"));
    }
}
