//! serpula starts restic on a schedule on macOS, Windows and Linux. When a restic command fails, serpula
//! sends a notification to an ntfy topic.

mod context;
mod job;
mod log;
mod notify;
mod restic;
mod scheduler;
mod secrets;
mod user_path;

use std::fs;
use std::io::{IsTerminal, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{ExitCode, ExitStatus};

use anyhow::{Context as _, Result, bail};
use clap::{Args, Parser, Subcommand};
use ureq::Agent;

use crate::context::Context;
use crate::notify::Priority;
use crate::restic::Output;

#[derive(Debug, Parser)]
#[command(
    name = "serpula",
    version,
    about = "Start restic on a schedule. Send a notification when restic fails.",
    long_about = "Start restic on a schedule. Send a notification when restic fails.\n\n\
                  Use `serpula install` to install restic and the scheduled jobs. Use `serpula \
                  RESTIC_COMMAND` to start restic with the secrets, for example `serpula snapshots`."
)]
struct Cli {
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Debug, Subcommand)]
enum Cmd {
    /// Install serpula and restic, add the command `serpula` to the PATH, and start the scheduled jobs.
    Install(InstallArgs),
    /// Stop the scheduled jobs and remove them, serpula, restic and the command `serpula` in the PATH.
    Uninstall {
        /// Also remove the secrets file, the cache and the logs.
        #[arg(long)]
        purge: bool,
    },
    /// Show or change the secrets.
    #[command(subcommand)]
    Secret(SecretCmd),
    /// Start restic for a scheduled job. Write the output to the log files.
    #[command(hide = true)]
    Job {
        #[arg(required = true, trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Start restic with the arguments and the secrets.
    #[command(external_subcommand)]
    Restic(Vec<String>),
}

#[derive(Debug, Subcommand)]
enum SecretCmd {
    /// Show the names of the secrets and if they have a value. Do not show the values.
    List,
    /// Set the value of a secret. serpula reads the value from the terminal or from stdin.
    Set {
        /// The name of the secret, for example RESTIC_PASSWORD.
        name: String,
    },
}

#[derive(Debug, Args)]
struct InstallArgs {
    /// Add a tag to the snapshots. The host name is always a tag. You can use this option more than once.
    #[arg(short = 't', long = "tag")]
    tags: Vec<String>,
    /// Also back up the directories that contain a CACHEDIR.TAG file.
    #[arg(long)]
    no_exclude_caches: bool,
    /// Do not use the default excludes of the platform (caches, temporary files and locked files).
    #[arg(long)]
    no_default_excludes: bool,
    /// Exclude a pattern from the backup. You can use this option more than once.
    #[arg(short = 'e', long = "exclude")]
    excludes: Vec<String>,
    /// Number of hourly snapshots to keep.
    #[arg(short = 'H', long, default_value_t = 24)]
    keep_hourly: u32,
    /// Number of daily snapshots to keep.
    #[arg(short = 'd', long, default_value_t = 14)]
    keep_daily: u32,
    /// Number of weekly snapshots to keep.
    #[arg(short = 'w', long, default_value_t = 4)]
    keep_weekly: u32,
    /// Number of monthly snapshots to keep.
    #[arg(short = 'm', long, default_value_t = 12)]
    keep_monthly: u32,
    /// Number of yearly snapshots to keep.
    #[arg(short = 'y', long, default_value_t = 10)]
    keep_yearly: u32,
    /// Part of the data packs that `restic check` reads.
    #[arg(long, default_value = "10%")]
    read_data_subset: String,
    /// The files and folders to back up.
    #[arg(required = true)]
    sources: Vec<PathBuf>,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("Error: {e:#}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<ExitCode> {
    let ctx = Context::load()?;
    let agent = notify::agent();
    match cli.command {
        Cmd::Install(args) => cmd_install(&ctx, &agent, args).map(|()| ExitCode::SUCCESS),
        Cmd::Uninstall { purge } => cmd_uninstall(&ctx, purge).map(|()| ExitCode::SUCCESS),
        Cmd::Secret(SecretCmd::List) => cmd_secret_list(&ctx).map(|()| ExitCode::SUCCESS),
        Cmd::Secret(SecretCmd::Set { name }) => {
            cmd_secret_set(&ctx, &name).map(|()| ExitCode::SUCCESS)
        }
        Cmd::Job { args } => cmd_restic(&ctx, &agent, &args, Output::Log),
        Cmd::Restic(args) => cmd_restic(&ctx, &agent, &args, Output::Inherit),
    }
}

/// Write a message to stderr. For a scheduled job, also write it to the log file of the job.
fn report(ctx: &Context, output: Output, name: &str, message: &str) {
    eprintln!("{message}");
    if output == Output::Log
        && let Ok(mut f) = log::open(ctx, name, "stderr")
    {
        let _ = writeln!(f, "serpula: {message}");
    }
}

/// restic exit code 11: restic cannot lock the repository.
const EXIT_LOCKED: i32 = 11;

/// Start restic. If a lock stops restic, remove the stale locks with `restic unlock` and start restic
/// again one time. A lock is stale if it is older than 30 minutes, or if its process on this computer
/// stopped. `restic unlock` does not remove the locks of restic processes that operate.
fn run_with_unlock(
    mut run: impl FnMut(&[String]) -> Result<ExitStatus>,
    args: &[String],
    mut report: impl FnMut(&str),
) -> Result<ExitStatus> {
    let status = run(args)?;
    if status.code() != Some(EXIT_LOCKED) {
        return Ok(status);
    }
    report("The repository is locked. serpula removes the stale locks and starts restic again.");
    match run(&["unlock".to_string()]) {
        Ok(s) if s.success() => run(args),
        Ok(s) => {
            report(&format!(
                "restic unlock exited with code {}",
                s.code().unwrap_or(1)
            ));
            Ok(status)
        }
        Err(e) => {
            report(&format!("Error: {e:#}"));
            Ok(status)
        }
    }
}

fn cmd_restic(ctx: &Context, agent: &Agent, args: &[String], output: Output) -> Result<ExitCode> {
    let sub = args.first().map(String::as_str).unwrap_or("restic");
    let result = run_with_unlock(
        |a| restic::run(ctx, agent, a, output),
        args,
        |m| report(ctx, output, sub, m),
    );
    let (message, code) = match result {
        Ok(status) if status.success() => return Ok(ExitCode::SUCCESS),
        // Exit code 3: restic made the snapshot, but could not read some files. This is usual for files
        // that other programs lock. It is not a failure of the backup.
        Ok(status) if sub == "backup" && status.code() == Some(3) => {
            let warning =
                "Warning: restic could not read some files. The snapshot is not complete.";
            report(ctx, output, sub, warning);
            return Ok(ExitCode::from(3));
        }
        Ok(status) => {
            let code = status.code().unwrap_or(1).clamp(1, 255);
            let mut message = format!("restic exited with code {code}");
            if code == EXIT_LOCKED {
                message.push_str(". A different restic process locks the repository");
            }
            report(ctx, output, sub, &message);
            (message, code as u8)
        }
        Err(e) => {
            report(ctx, output, sub, &format!("Error: {e:#}"));
            ("serpula could not start restic".to_string(), 1)
        }
    };
    let title = notify::failure_title(ctx, sub);
    if let Err(e) = notify::notify(agent, ctx, Priority::Default, &title, &message) {
        report(ctx, output, sub, &format!("Error: {e:#}"));
    }
    Ok(ExitCode::from(code))
}

fn cmd_install(ctx: &Context, agent: &Agent, a: InstallArgs) -> Result<()> {
    let sources = a
        .sources
        .iter()
        .map(|s| {
            let p = std::path::absolute(s)?;
            if !p.exists() {
                bail!("The source {} does not exist", p.display());
            }
            Ok(p)
        })
        .collect::<Result<Vec<_>>>()?;
    ctx.ensure_directories()?;
    let exe = install_self(ctx)?;
    restic::ensure(ctx, agent, true)?;
    secrets::ensure_scaffold(ctx)?;
    ask_for_missing_secrets(ctx)?;
    let topic = secrets::ntfy_topic(ctx)?;

    let settings = job::JobSettings {
        tags: std::iter::once(ctx.host_name.clone())
            .chain(a.tags)
            .collect(),
        exclude_caches: !a.no_exclude_caches,
        default_excludes: !a.no_default_excludes,
        excludes: a.excludes,
        sources,
        keep_hourly: a.keep_hourly,
        keep_daily: a.keep_daily,
        keep_weekly: a.keep_weekly,
        keep_monthly: a.keep_monthly,
        keep_yearly: a.keep_yearly,
        read_data_subset: a.read_data_subset,
    };
    let jobs = job::jobs(ctx, &settings);
    scheduler::for_platform(ctx.platform).install(ctx, &exe, &jobs)?;

    println!(
        "serpula installed restic {} and started the jobs: backup, forget and check.",
        restic::VERSION
    );
    // The jobs do not need the command in the PATH. Thus a failure here is only a warning.
    match user_path::install(ctx) {
        Ok(false) => println!("You can use the command `serpula` now."),
        Ok(true) => println!("Open a new terminal to use the command `serpula`."),
        Err(e) => println!(
            "Warning: serpula cannot add the command `serpula` to the PATH: {e:#}. Use {}.",
            exe.display()
        ),
    }
    println!("Subscribe to this ntfy topic to get the notifications: {topic}");
    let missing = secrets::missing_required(&secrets::load(ctx)?);
    if !missing.is_empty() {
        println!("Set these secrets before the first backup:");
        for m in missing {
            println!("  serpula secret set {m}");
        }
    }
    Ok(())
}

/// Copy the running serpula to its permanent location. The scheduled jobs start this copy.
fn install_self(ctx: &Context) -> Result<PathBuf> {
    let current = std::env::current_exe().context("Cannot find the serpula executable")?;
    let target = ctx.serpula_exe();
    if same_file(&current, &target) {
        return Ok(target);
    }
    let tmp = target.with_extension("new");
    fs::copy(&current, &tmp)
        .with_context(|| format!("Cannot copy serpula to {}", tmp.display()))?;
    // Windows cannot overwrite a running executable, but it can rename it.
    let old = target.with_extension("old");
    if target.exists() {
        let _ = fs::remove_file(&old);
        fs::rename(&target, &old)
            .with_context(|| format!("Cannot replace {}", target.display()))?;
    }
    fs::rename(&tmp, &target).with_context(|| format!("Cannot write {}", target.display()))?;
    let _ = fs::remove_file(&old);
    Ok(target)
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

fn ask_for_missing_secrets(ctx: &Context) -> Result<()> {
    if !std::io::stdin().is_terminal() {
        return Ok(());
    }
    let mut data = secrets::load(ctx)?;
    let missing = secrets::missing_required(&data);
    for name in &missing {
        let value = read_secret(name)?;
        if !value.is_empty() {
            secrets::set(&mut data, name, &value);
        }
    }
    if !missing.is_empty() {
        secrets::save(ctx, &data)?;
    }
    Ok(())
}

/// Read a value from the terminal. Do not show passwords and keys. If stdin is not a terminal, read
/// all of stdin.
fn read_secret(name: &str) -> Result<String> {
    if !std::io::stdin().is_terminal() {
        let mut s = String::new();
        std::io::stdin().read_to_string(&mut s)?;
        return Ok(s.trim_end_matches(['\r', '\n']).to_string());
    }
    let prompt = format!("{name}: ");
    if name == "RESTIC_REPOSITORY" || name == secrets::NTFY_TOPIC {
        print!("{prompt}");
        std::io::stdout().flush()?;
        let mut s = String::new();
        std::io::stdin().read_line(&mut s)?;
        Ok(s.trim().to_string())
    } else {
        Ok(rpassword::prompt_password(prompt)?.trim().to_string())
    }
}

fn cmd_secret_list(ctx: &Context) -> Result<()> {
    let data = secrets::load(ctx)?;
    for name in secrets::ALLOWED.iter().chain([secrets::NTFY_TOPIC].iter()) {
        let state = if secrets::get(&data, name).is_some() {
            "set"
        } else {
            "not set"
        };
        println!("{name}: {state}");
    }
    Ok(())
}

fn cmd_secret_set(ctx: &Context, name: &str) -> Result<()> {
    if !secrets::is_known_name(name) {
        bail!(
            "serpula does not use the secret {name}. Use one of: {}, {}",
            secrets::ALLOWED.join(", "),
            secrets::NTFY_TOPIC
        );
    }
    let value = read_secret(name)?;
    let mut data = secrets::load(ctx)?;
    secrets::set(&mut data, name, &value);
    secrets::save(ctx, &data)
}

fn cmd_uninstall(ctx: &Context, purge: bool) -> Result<()> {
    scheduler::for_platform(ctx.platform).uninstall(ctx)?;
    println!("serpula stopped and removed the scheduled jobs.");
    if let Err(e) = user_path::uninstall(ctx) {
        println!("Warning: serpula cannot remove the command `serpula` from the PATH: {e:#}");
    }
    let mut remaining = Vec::new();
    let mut remove = |path: &Path, is_dir: bool| {
        let result = if is_dir {
            fs::remove_dir_all(path)
        } else {
            fs::remove_file(path)
        };
        if let Err(e) = result
            && e.kind() != std::io::ErrorKind::NotFound
        {
            remaining.push(path.to_path_buf());
        }
    };
    remove(&ctx.restic_exe(), false);
    // Windows cannot remove a running executable.
    remove(&ctx.serpula_exe(), false);
    if purge {
        for dir in [&ctx.data_dir, &ctx.cache_dir, &ctx.log_dir] {
            remove(dir, true);
        }
    }
    for path in remaining {
        println!(
            "serpula cannot remove {}. Remove it manually.",
            path.display()
        );
    }
    if !purge {
        println!("The secrets file is at {}.", ctx.secrets_file.display());
        println!(
            "To also remove the secrets, the cache and the logs, use `serpula uninstall --purge`."
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn cli_is_valid() {
        Cli::command().debug_assert();
    }

    #[test]
    fn unknown_commands_go_to_restic() {
        let cli = Cli::try_parse_from(["serpula", "snapshots", "--latest", "1"]).unwrap();
        match cli.command {
            Cmd::Restic(a) => assert_eq!(a, ["snapshots", "--latest", "1"]),
            c => panic!("unexpected {c:?}"),
        }
    }

    #[test]
    fn job_takes_restic_options() {
        let cli = Cli::try_parse_from(["serpula", "job", "backup", "--json", "/src"]).unwrap();
        match cli.command {
            Cmd::Job { args } => assert_eq!(args, ["backup", "--json", "/src"]),
            c => panic!("unexpected {c:?}"),
        }
    }

    #[cfg(unix)]
    fn status(code: i32) -> ExitStatus {
        std::os::unix::process::ExitStatusExt::from_raw(code << 8)
    }

    #[cfg(windows)]
    fn status(code: i32) -> ExitStatus {
        std::os::windows::process::ExitStatusExt::from_raw(code as u32)
    }

    /// Start `run_with_unlock` with restic exit codes in sequence. Return the final exit code and the
    /// commands.
    fn unlock_sequence(codes: &[i32]) -> (Option<i32>, Vec<String>) {
        let mut calls = Vec::new();
        let mut codes = codes.iter();
        let args = vec!["backup".to_string(), "/src".to_string()];
        let s = run_with_unlock(
            |a| {
                calls.push(a.join(" "));
                Ok(status(*codes.next().unwrap()))
            },
            &args,
            |_| {},
        )
        .unwrap();
        (s.code(), calls)
    }

    #[test]
    fn a_lock_starts_unlock_and_one_more_try() {
        assert_eq!(unlock_sequence(&[0]), (Some(0), vec!["backup /src".into()]));
        assert_eq!(
            unlock_sequence(&[11, 0, 0]),
            (
                Some(0),
                vec!["backup /src".into(), "unlock".into(), "backup /src".into()]
            )
        );
        // A second lock is not stale. serpula does not try again.
        assert_eq!(unlock_sequence(&[11, 0, 11]).0, Some(11));
        // If unlock fails, serpula gives the first exit code.
        assert_eq!(
            unlock_sequence(&[11, 1]),
            (Some(11), vec!["backup /src".into(), "unlock".into()])
        );
        assert_eq!(unlock_sequence(&[1]).1.len(), 1);
    }

    #[test]
    fn install_has_the_defaults() {
        let cli = Cli::try_parse_from(["serpula", "install", "-t", "x", "/src"]).unwrap();
        let Cmd::Install(a) = cli.command else {
            panic!()
        };
        assert_eq!(a.tags, ["x"]);
        assert_eq!((a.keep_hourly, a.keep_daily, a.keep_weekly), (24, 14, 4));
        assert_eq!((a.keep_monthly, a.keep_yearly), (12, 10));
        assert_eq!(a.read_data_subset, "10%");
        assert!(!a.no_exclude_caches && !a.no_default_excludes);
        assert!(Cli::try_parse_from(["serpula", "install"]).is_err());
    }
}
