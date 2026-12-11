# serpula

serpula starts [restic](https://restic.net/) on a schedule on macOS. When a restic command fails, serpula
sends a notification to an [ntfy](https://ntfy.sh/) topic.

serpula is one Python file. It uses only the Python standard library. The command `install` writes three
launchd agents: backup, forget and check.

> [!NOTE]
> **Claude wrote a large part of this project.** Claude is an AI model from Anthropic. Claude wrote
> large parts of the code, the tests and the documentation. A human gave the requirements, examined and
> changed the results and merged the changes.
>
> - Model: Claude (through Claude Code). Claude Opus 5.5 (`claude-opus-5-5`) wrote the documentation.
> - Development time: 2026-08-02 to 2026-08-17
> - See [Authorship](#authorship).

## Requirements

- macOS. serpula uses launchd and the macOS directories in `~/Library`.
- Python 3.9 or later.
- restic in the `PATH`.
- A restic repository.

## Procedure: install serpula

1. Copy `serpula.py` to a permanent location, for example `~/.local/bin/serpula.py`. The launchd agents
   contain this path. If you move the file, do the installation again.
2. Make the file executable:

   ```bash
   chmod +x ~/.local/bin/serpula.py
   ```

3. Write the launchd agents. Give the files and folders for the backup:

   ```bash
   ~/.local/bin/serpula.py install ~/Documents ~/Pictures
   ```

4. Open the secrets file `~/Library/Application Support/net.nausicaea.serpula/secrets/env`. Write the values
   of `RESTIC_REPOSITORY` and `RESTIC_PASSWORD`. For an S3 repository, also write the AWS values.
5. Subscribe to the ntfy topic in the ntfy app. The topic is the value of `NTFY_TOPIC` in the secrets file.
6. Load each launchd agent:

   ```bash
   launchctl bootstrap gui/$(id -u) ~/Library/LaunchAgents/net.nausicaea.serpula.backup.plist
   ```

   ```bash
   launchctl bootstrap gui/$(id -u) ~/Library/LaunchAgents/net.nausicaea.serpula.forget.plist
   ```

   ```bash
   launchctl bootstrap gui/$(id -u) ~/Library/LaunchAgents/net.nausicaea.serpula.check.plist
   ```

The command `install` does not overwrite a secrets file that exists. It writes the launchd agents again each
time.

## Commands

| Command | Description |
| --- | --- |
| `serpula.py install [OPTIONS] SOURCE...` | Write the launchd agents. Make the directories and the secrets file if necessary. |
| `serpula.py RESTIC_ARGUMENTS...` | Start restic with the arguments and the secrets. Send a notification if restic fails. |
| `serpula.py install --help` | Show all options of `install`. |

The options of `install`:

| Option | Default | Description |
| --- | --- | --- |
| `-D`, `--destination` | `~/Library/LaunchAgents` | Directory for the launchd agents. |
| `-t`, `--tag` | The host name | Tag for the snapshots. You can use this option more than once. |
| `--no-exclude-caches` | Off | Also back up the directories that contain a `CACHEDIR.TAG` file. |
| `-e`, `--exclude` | None | Pattern to exclude from the backup. You can use this option more than once. |
| `-H`, `--keep-hourly` | `24` | Number of hourly snapshots to keep. |
| `-d`, `--keep-daily` | `14` | Number of daily snapshots to keep. |
| `-w`, `--keep-weekly` | `4` | Number of weekly snapshots to keep. |
| `-m`, `--keep-monthly` | `12` | Number of monthly snapshots to keep. |
| `-y`, `--keep-yearly` | `10` | Number of yearly snapshots to keep. |
| `--read-data-subset` | `10%` | Part of the data packs that `restic check` reads. |

## Schedule

| Agent | restic command | Time |
| --- | --- | --- |
| `net.nausicaea.serpula.backup` | `backup` | Each hour. |
| `net.nausicaea.serpula.forget` | `forget --prune` | Each Sunday at 03:30. |
| `net.nausicaea.serpula.check` | `check` | Each day at 02:00. |

To change a time, edit the plist file. Then load the agent again with `launchctl bootout` and
`launchctl bootstrap`. The next `install` overwrites your change.

## Configuration

The secrets file contains `NAME=VALUE` lines. serpula gives only these variables to restic:

| Variable | Description |
| --- | --- |
| `RESTIC_REPOSITORY` | The restic repository. Necessary. |
| `RESTIC_PASSWORD` | The password of the repository. Necessary. |
| `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY` | The keys for an S3 repository. |
| `AWS_DEFAULT_REGION`, `AWS_SESSION_TOKEN` | Optional values for an S3 repository. |

The secrets file also contains `NTFY_TOPIC`, the ntfy topic for the notifications. If the file has no
topic, serpula makes a random topic and writes it to the file. The environment variable `NTFY_TOPIC` has
priority over the file. serpula sends the notifications to `ntfy.sh`.

## Files

| Path | Contents |
| --- | --- |
| `~/Library/Application Support/net.nausicaea.serpula/secrets/env` | The secrets file (mode `0600`). |
| `~/Library/Application Support/net.nausicaea.serpula/serpula.lock` | The lock file. Only one restic command runs at a time. |
| `~/Library/Caches/net.nausicaea.serpula/` | The restic cache. |
| `~/Library/Logs/net.nausicaea.serpula/` | The output of the launchd agents. |
| `~/Library/LaunchAgents/net.nausicaea.serpula.*.plist` | The launchd agents. |

## Documentation

- [Architecture decision records](docs/adr/README.md)
- [Security policy](SECURITY.md)
- [Contributing](CONTRIBUTING.md)
- [Writing rules (ASD-STE100)](docs/writing-style.md)
- [Instructions for coding agents](AGENTS.md)

## Authorship

Claude, an AI model of Anthropic, wrote a large part of this project: the first version in Rust, the
modules and the tests of that version, bug fixes and tests of the Python version, and this documentation.

The maintainer gave the requirements and the decisions. The maintainer examined the code, changed and
corrected it, removed the Rust version and merged the changes. The Git history shows the work of Claude in
the commit messages.

The time frame of the development:

| Date | Work |
| --- | --- |
| 2 August 2026 | The first commit. The first version in Rust. |
| 14 to 15 August 2026 | The Python version in one file. The removal of the Rust version. |
| 17 August 2026 | The last change to the behaviour. |
| 17 October 2026 | Version 0.1.0. |

## Licence

serpula is in the public domain. The maintainer releases it with [The Unlicense](UNLICENSE). You can copy,
change, publish, use, sell and distribute it for each purpose, without conditions.
