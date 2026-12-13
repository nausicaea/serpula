//! The scheduler interface and its backends: launchd on macOS, Task Scheduler on Windows, systemd on
//! Linux.

mod launchd;
mod systemd;
mod task_scheduler;

use std::path::Path;
use std::process::Command;

use anyhow::{Context as _, Result, bail};

use crate::context::{Context, Platform};
use crate::job::Job;

pub trait Scheduler {
    /// Write the jobs and start them. Replace jobs that exist.
    fn install(&self, ctx: &Context, exe: &Path, jobs: &[Job]) -> Result<()>;
    /// Stop the jobs and remove them. Jobs that do not exist are not an error.
    fn uninstall(&self, ctx: &Context) -> Result<()>;
}

pub fn for_platform(platform: Platform) -> Box<dyn Scheduler> {
    match platform {
        Platform::MacOs => Box::new(launchd::Launchd),
        Platform::Windows => Box::new(task_scheduler::TaskScheduler),
        Platform::Linux => Box::new(systemd::Systemd),
    }
}

/// The scheduler starts `exe job RESTIC_ARGS...`.
fn job_command(exe: &Path, job: &Job) -> Vec<String> {
    let mut v = vec![exe.display().to_string(), "job".to_string()];
    v.extend(job.args.iter().cloned());
    v
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// Start a program and wait for it. Return an error if it fails.
fn run(program: &str, args: &[&str]) -> Result<()> {
    let out = Command::new(program)
        .args(args)
        .output()
        .with_context(|| format!("Cannot start {program}"))?;
    if !out.status.success() {
        bail!(
            "{program} {} failed: {}",
            args.first().unwrap_or(&""),
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(())
}

/// Start a program and wait for it. Ignore a failure, for example when a job is not loaded.
fn run_ignore_failure(program: &str, args: &[&str]) {
    let _ = Command::new(program).args(args).output();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xml_escape_escapes_the_special_characters() {
        assert_eq!(xml_escape(r#"a&b<c>"d'"#), "a&amp;b&lt;c&gt;&quot;d&apos;");
    }
}
