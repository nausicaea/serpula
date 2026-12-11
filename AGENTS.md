# Instructions for coding agents

This file gives the rules for AI coding agents that change serpula. Human contributors use
[CONTRIBUTING.md](CONTRIBUTING.md). The rules in CONTRIBUTING.md also apply to agents. This file does not
repeat them.

## The project

serpula is one Python file, `serpula.py`. It starts restic with the secrets of the user, and it sends an
ntfy notification when restic fails. The command `install` writes launchd agents for macOS.

## Read before you change the code

1. Read [CONTRIBUTING.md](CONTRIBUTING.md), especially the section "Rules".
2. Read the related section of [README.md](README.md). It is the user documentation.
3. Read [SECURITY.md](SECURITY.md) before you change the secrets file, the environment of restic or the
   notifications.
4. Read [docs/writing-style.md](docs/writing-style.md) before you write documentation.
5. Read the decision records in [docs/adr/](docs/adr/README.md) before you propose a large change.

## Structure

`serpula.py` has these parts, from top to bottom:

| Part | Contents |
| --- | --- |
| `RDN`, `RESTIC`, `Context` | The constants and the paths in `~/Library`. |
| `Schedule`, `Interval`, `Calendar` | The launchd schedules. |
| `Job`, `Backup`, `Forget`, `Check` | The restic commands of the launchd agents. |
| `Priority`, `notify`, `get_ntfy_topic` | The ntfy notifications. |
| `parse_env_content` to `build_restic_env` | The secrets file and the environment of restic. |
| `plist_label`, `plist_document` | The launchd plist files. |
| `cmd_proxy`, `cmd_install`, `main` | The commands. |
| `Test...` classes | The unit tests. |

## Rules

- Keep serpula in one file. Use only the Python standard library (ADR-0002).
- Keep the code compatible with Python 3.9.
- Do not change `RDN`, the paths in `Context` or the plist labels without a reason in the pull request.
  Installed agents and secrets files use them.
- Give restic only the variables of the allow list in `build_restic_env`.
- Do not put a secret, a path or the output of restic into a notification. A notification gives only the
  restic command, the host name and the type of the error.
- Tests do not use the network, restic or launchd. Use `unittest.mock` and temporary directories.
- Write `--help` text, error messages and documentation in ASD-STE100 (Simplified Technical English).
- Update `README.md` when you change the behaviour that a user sees.

## Procedure: complete a change

1. Do the checks of CONTRIBUTING.md ("Procedure: do the checks before a pull request").
2. Make sure that all checks pass without warnings.
3. Write the commit message as a Conventional Commit.
4. Do not change the version number or `CHANGELOG.md`. The maintainer does this with `cz bump`.

## Old names

serpula was a Rust program before 15 August 2026 (ADR-0002). The `CHANGELOG.md` and the Git history still
show that version, for example the log crate and radicle. Do not change these entries.
