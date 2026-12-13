# serpula

serpula starts [restic](https://restic.net/) on a schedule on macOS, Windows and Linux. When a restic
command fails, serpula sends a notification to an [ntfy](https://ntfy.sh/) topic.

serpula is one binary (ADR-0004). It installs restic itself (ADR-0005). The command `install` starts three
scheduled jobs: backup, forget and check.

> [!NOTE]
> **Claude wrote a large part of this project.** Claude is an AI model from Anthropic. Claude wrote
> large parts of the code, the tests and the documentation. A human gave the requirements, examined and
> changed the results and merged the changes.
>
> - Model: Claude (through Claude Code). Claude Opus 5.5 (`claude-opus-5-5`) wrote the documentation.
> - Development time: 2026-08-02 to 2026-12-11

## Requirements

- macOS (Apple silicon or Intel), Windows 11 (x86-64 or ARM), or Linux (x86-64 or ARM64).
- On Linux: systemd, glibc 2.35 or later and OpenSSL 3, for example Ubuntu 22.04 or Debian 12.
- A restic repository.
- Internet access during the installation. serpula downloads restic from GitHub.

You do not install restic. serpula installs restic in its own directory.

## Procedure: install serpula on macOS

1. Download `serpula-aarch64-apple-darwin` (Apple silicon) or `serpula-x86_64-apple-darwin` (Intel) from
   the latest release.
2. Make the file executable. Remove the quarantine attribute, because the binary has no signature:

   ```bash
   chmod +x ~/Downloads/serpula-aarch64-apple-darwin
   ```

   ```bash
   xattr -d com.apple.quarantine ~/Downloads/serpula-aarch64-apple-darwin
   ```

3. Install serpula. Give the files and folders for the backup:

   ```bash
   ~/Downloads/serpula-aarch64-apple-darwin install ~/Documents ~/Pictures
   ```

4. Do the steps in "Procedure: complete the installation".

## Procedure: install serpula on Windows

1. Download `serpula-x86_64-pc-windows-msvc.exe` from the latest release. Use this file also on Windows
   on ARM.
2. Open PowerShell or Command Prompt. You do not need administrator rights.
3. Install serpula. Give the files and folders for the backup:

   ```powershell
   .\Downloads\serpula-x86_64-pc-windows-msvc.exe install $HOME\Documents $HOME\Pictures
   ```

4. If Windows SmartScreen shows a warning, select "More info" and then "Run anyway". The binary has no
   signature.
5. Do the steps in "Procedure: complete the installation".

## Procedure: install serpula on Linux

1. Download `serpula-x86_64-unknown-linux-gnu` (x86-64) or `serpula-aarch64-unknown-linux-gnu` (ARM64)
   from the latest release.
2. Make the file executable:

   ```bash
   chmod +x ~/Downloads/serpula-x86_64-unknown-linux-gnu
   ```

3. Install serpula as your user, not as root. Give the files and folders for the backup:

   ```bash
   ~/Downloads/serpula-x86_64-unknown-linux-gnu install ~/Documents ~/Pictures
   ```

4. Optional: let the jobs run also when you are not logged in (see "Schedule"):

   ```bash
   loginctl enable-linger
   ```

5. Do the steps in "Procedure: complete the installation".

## Procedure: complete the installation

The command `install` does these steps:

- It copies serpula to its `bin` directory (see "Files"). After the installation, you can delete the
  downloaded file.
- It adds the command `serpula` to the PATH (see "The command `serpula` in the PATH").
- It downloads restic and examines the SHA-256 of the download.
- It asks for `RESTIC_REPOSITORY` and `RESTIC_PASSWORD` if they are not in the secrets file.
- It writes the scheduled jobs and starts them.
- It shows the ntfy topic.

Then do these steps:

1. For an S3 repository, set the access keys:

   ```bash
   serpula secret set AWS_ACCESS_KEY_ID
   ```

   ```bash
   serpula secret set AWS_SECRET_ACCESS_KEY
   ```

2. Subscribe to the ntfy topic in the ntfy app.
3. Do a first backup to examine the configuration:

   ```bash
   serpula backup
   ```

If `install` tells you to open a new terminal, do this before you use the command `serpula`.

To change the sources or the options, do the installation again. The command `install` replaces the
scheduled jobs. It does not change a secrets file that exists. To use a new version of serpula, do the
installation again with the new file.

## Procedure: uninstall serpula

1. Stop and remove the scheduled jobs, serpula, restic and the command `serpula` in the PATH:

   ```bash
   serpula uninstall
   ```

2. Optional: also remove the secrets file, the cache and the logs.

   > [!WARNING]
   > The secrets file contains the password of the repository. Without the password, you cannot restore a
   > snapshot. Keep a copy of the password before you remove the file.

   ```bash
   serpula uninstall --purge
   ```

The command `uninstall` does not change the restic repository.

## Procedure: change from the Python version

The Python version used the same paths, the same secrets file and the same launchd labels.

1. Do the installation on macOS. The command `install` replaces the launchd agents.
2. Delete `serpula.py`.

## Commands

| Command | Description |
| --- | --- |
| `serpula install [OPTIONS] SOURCE...` | Install serpula and restic. Add the command `serpula` to the PATH. Write the scheduled jobs and start them. |
| `serpula uninstall [--purge]` | Stop the scheduled jobs and remove them, serpula, restic and the command `serpula` in the PATH. With `--purge`, also remove the secrets file, the cache and the logs. |
| `serpula secret list` | Show the names of the secrets and if they have a value. |
| `serpula secret set NAME` | Set a secret. serpula reads the value from the terminal or from stdin. |
| `serpula RESTIC_ARGUMENTS...` | Start restic with the arguments and the secrets, for example `serpula snapshots`. Send a notification if restic fails. |
| `serpula unlock` | Remove the stale locks from the repository (see "Repository locks"). |
| `serpula help COMMAND` | Show all options of a command. |

The options of `install`:

| Option | Default | Description |
| --- | --- | --- |
| `-t`, `--tag` | The host name | Tag for the snapshots. You can use this option more than once. |
| `--no-exclude-caches` | Off | Also back up the directories that contain a `CACHEDIR.TAG` file. |
| `--no-default-excludes` | Off | Do not use the default excludes (see "Default excludes"). |
| `-e`, `--exclude` | None | Pattern to exclude from the backup. You can use this option more than once. |
| `-H`, `--keep-hourly` | `24` | Number of hourly snapshots to keep. |
| `-d`, `--keep-daily` | `14` | Number of daily snapshots to keep. |
| `-w`, `--keep-weekly` | `4` | Number of weekly snapshots to keep. |
| `-m`, `--keep-monthly` | `12` | Number of monthly snapshots to keep. |
| `-y`, `--keep-yearly` | `10` | Number of yearly snapshots to keep. |
| `--read-data-subset` | `10%` | Part of the data packs that `restic check` reads. |

## Default excludes

serpula excludes caches, temporary files and files that the operating system locks. The list is in
`default_excludes` in `src/job.rs`.

- macOS: `~/.Trash`, `~/Library/Caches`, `~/Library/Logs`, the caches of the app containers and
  `.DS_Store`.
- Linux: the cache directory (`~/.cache`), the trash (`~/.local/share/Trash`) and `~/.thumbnails`.
- Windows: the registry files of the user (`NTUSER.DAT`, `UsrClass.dat`), the system files of a drive (for
  example `pagefile.sys`), `%LOCALAPPDATA%\Temp` and the caches of Windows, Edge, Chrome and Firefox. On
  Windows, the patterns ignore the case. serpula also gives `--exclude-cloud-files`, so that restic does
  not download the OneDrive files that are only in the cloud.

## Locked files

Some programs lock their files while they operate, for example Outlook. restic cannot read a locked file.
restic then makes the snapshot without the file and stops with exit code 3. serpula writes a warning to the
log, but it does not send a notification. The next backup tries the file again.

To read locked files on Windows, restic must use a VSS snapshot (`--use-fs-snapshot`). VSS needs
administrator rights. serpula does not use VSS.

## Repository locks

A restic command locks the repository while it operates. If the command stops before the end, for example
when the computer goes to sleep, the lock stays in the repository. A lock is stale if it is older than 30
minutes, or if its process on this computer stopped.

If a lock stops restic (exit code 11), serpula starts `restic unlock` one time. `restic unlock` removes only
the stale locks. Then serpula starts the restic command again. serpula does this for the scheduled jobs and
for the commands that you start. If restic stops again with exit code 11, a different restic process
operates on the repository. serpula then sends a notification.

To remove the stale locks manually, use this command:

```bash
serpula unlock
```

## Schedule

| Job | restic command | Time |
| --- | --- | --- |
| `backup` | `backup` | Each hour. |
| `forget` | `forget --prune` | Each Sunday at 03:30. |
| `check` | `check` | Each day at 02:00. |

On macOS, the launchd labels are `net.nausicaea.serpula.backup`, `.forget` and `.check`. On Windows, the
tasks are in the Task Scheduler folder `\net.nausicaea.serpula`. On Windows, a task runs only when the user
is logged on. If the computer was off at the time of a task, the task runs as soon as possible.

On Linux, each job is a systemd user timer and a service: `net.nausicaea.serpula.backup.timer` and
`.service`, and the same for `forget` and `check`. A timer runs only while the user is logged in, unless
lingering is on (`loginctl enable-linger`). If the computer was off at the time of `forget` or `check`, the
job runs as soon as possible. To see the jobs, use `systemctl --user list-timers 'net.nausicaea.serpula.*'`.

To change a time, edit the scheduled job. The next `install` overwrites your change.

## Logs

Each job writes the restic output to `JOB.stdout.log` and `JOB.stderr.log` in the log directory (see
"Files"). Before a job starts, serpula examines the size of its log files. If a log file is larger than
10 MiB, serpula compresses it to `JOB.stdout.log.1.gz`, and so on. serpula keeps 5 compressed files for
each log file and deletes older files.

## The command `serpula` in the PATH

The command `install` adds the command `serpula` to the PATH (ADR-0006). You do not need administrator
rights.

- macOS and Linux: serpula makes the symbolic link `~/.local/bin/serpula` to the installed copy. If `~/.local/bin` is
  not in the PATH, serpula adds three lines to `~/.zprofile` (zsh) or to the login profile of bash. The
  lines start with `# serpula: begin`. For a different shell, add `~/.local/bin` to the PATH manually.
- Windows: serpula writes `DATA\path\serpula.cmd`. This file starts the installed copy. serpula adds
  `DATA\path` to the end of the PATH of the user.

serpula does not replace a file `~/.local/bin/serpula` that it did not write. The command `uninstall`
removes the link or the file and the change to the PATH. On macOS and Linux, `uninstall` keeps the lines in the login
profile if `~/.local/bin` contains other files.

## Configuration

serpula gives only these secrets to restic:

| Variable | Description |
| --- | --- |
| `RESTIC_REPOSITORY` | The restic repository. Necessary. |
| `RESTIC_PASSWORD` | The password of the repository. Necessary. |
| `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY` | The keys for an S3 repository. |
| `AWS_DEFAULT_REGION`, `AWS_SESSION_TOKEN` | Optional values for an S3 repository. |

The secrets file also contains `NTFY_TOPIC`, the ntfy topic for the notifications. If the file has no
topic, serpula makes a random topic and writes it to the file. The environment variable `NTFY_TOPIC` has
priority over the file. serpula sends the notifications to `ntfy.sh`.

Use `serpula secret set` to change a secret. On macOS and Linux, you can also edit the secrets file. It contains
`NAME=VALUE` lines. On Windows, the file is encrypted (DPAPI), so you cannot edit it.

## Files

| macOS | Windows | Contents |
| --- | --- | --- |
| `~/Library/Application Support/net.nausicaea.serpula/` | `%LOCALAPPDATA%\net.nausicaea.serpula\` | The data directory. Below, `DATA`. |
| `DATA/bin/` | `DATA\bin\` | serpula and restic. |
| `~/.local/bin/serpula` | `DATA\path\serpula.cmd` | The command `serpula` in the PATH. |
| `DATA/secrets/env` | `DATA\secrets\env` | The secrets file. macOS and Linux: mode `0600`. Windows: encrypted with DPAPI. |
| `DATA/serpula.lock` | `DATA\serpula.lock` | The lock file. Only one restic command runs at a time. |
| `~/Library/Caches/net.nausicaea.serpula/` | `DATA\cache\` | The restic cache. |
| `~/Library/Logs/net.nausicaea.serpula/` | `DATA\logs\` | The output of the scheduled jobs (see "Logs"). |
| `~/Library/LaunchAgents/net.nausicaea.serpula.*.plist` | Task Scheduler | The scheduled jobs. |

On Linux, serpula uses the XDG base directories. If a variable `XDG_*_HOME` is set, it replaces the default
directory below.

| Linux | Contents |
| --- | --- |
| `~/.local/share/net.nausicaea.serpula/` | The data directory, `DATA`. It has the same contents as on macOS. |
| `~/.cache/net.nausicaea.serpula/` | The restic cache. |
| `~/.local/state/net.nausicaea.serpula/logs/` | The output of the scheduled jobs (see "Logs"). |
| `~/.config/systemd/user/net.nausicaea.serpula.*` | The scheduled jobs. |

## Documentation

- [Architecture decision records](docs/adr/README.md)
- [Security policy](SECURITY.md)
- [Contributing](CONTRIBUTING.md)
- [Instructions for coding agents](AGENTS.md)

## Licence

serpula is in the public domain. The maintainer releases it with [The Unlicense](UNLICENSE). You can copy,
change, publish, use, sell and distribute it for each purpose, without conditions.
