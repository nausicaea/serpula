# Instructions for coding agents

This file gives the rules for AI coding agents that change serpula. Human contributors use
[CONTRIBUTING.md](CONTRIBUTING.md). The rules in CONTRIBUTING.md also apply to agents. This file does not
repeat them.

## Read before you change the code

1. Read [CONTRIBUTING.md](CONTRIBUTING.md), especially the section "Rules".
2. Read the related section of [README.md](README.md). It is the user documentation.
3. Read [SECURITY.md](SECURITY.md) before you change the secrets file, the environment of restic or the
   notifications.
4. Read the decision records in [docs/adr/](docs/adr/README.md) before you propose a large change.

## Structure

| File | Contents |
| --- | --- |
| `src/main.rs` | The command line and the commands. |
| `src/context.rs` | `RDN`, the platform and the paths. |
| `src/job.rs` | The scheduled jobs, their restic arguments and the default excludes. |
| `src/scheduler/` | The `Scheduler` interface. `launchd.rs` for macOS, `task_scheduler.rs` for Windows, `systemd.rs` for Linux. |
| `src/restic.rs` | The download of restic and the restic commands. |
| `src/secrets.rs` | The secrets file, DPAPI and the environment of restic. |
| `src/notify.rs` | The ntfy notifications. |
| `src/log.rs` | The log files and their rotation. |
| `src/user_path.rs` | The command `serpula` in the PATH of the user (ADR-0006). |
| `scripts/update-restic-hashes.sh` | Calculates the SHA-256 values of a new restic release (CONTRIBUTING.md). |

Each file contains its unit tests.

## Rules

- serpula operates on macOS, Windows and Linux (ADR-0004, ADR-0007). Examine each change for all platforms.
- Do not change `RDN`, the paths in `Context`, the launchd labels, the task names or the systemd unit names
  without a reason in the pull request. Installed jobs and secrets files use them.
- Give restic only the variables of `ALLOWED` in `src/secrets.rs`.
- Keep the notification content as SECURITY.md describes. Add no secret, path or restic output.
- Do not add a dependency without a reason in the pull request.
- Tests do not use the network, restic, launchd or Task Scheduler. Test the generated documents and use
  temporary directories.
- Write `--help` text and error messages in ASD-STE100, as the documentation.
- Update `README.md` when you change the behaviour that a user sees.

## Procedure: complete a change

1. Do the checks of CONTRIBUTING.md. Make sure that they pass without warnings.
2. Do not change the version number or `CHANGELOG.md`. The maintainer does this with `cz bump`.

## Old names

serpula was a Rust program before 15 August 2026, and a Python file from 15 August 2026 to December 2026
(ADR-0002, ADR-0004). The `CHANGELOG.md` and the Git history still show these versions, for example the
log crate, radicle and `serpula.py`. Do not change these entries.
