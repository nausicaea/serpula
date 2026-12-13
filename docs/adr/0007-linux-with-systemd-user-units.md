# ADR-0007: Add Linux with systemd user units

- Status: Accepted
- Date: 2026-12-13

## Context

Users must also make backups on Linux. ADR-0004 gives only macOS and Windows. The Rust code, the secrets
file of macOS (mode `0600`) and the restic download (ADR-0005) also operate on Linux. Only the scheduler
and the paths are different.

## Options

1. cron (`crontab`). Not on all distributions. It does not start a job that it missed.
2. systemd user units: one service and one timer for each job in `~/.config/systemd/user`.
3. systemd system units. They need root rights.

## Decision

We use option 2. This ADR adds Linux to ADR-0004.

- The units have the names `net.nausicaea.serpula.JOB.service` and `.timer`. They contain no secrets.
- A calendar timer has `Persistent=true`. If the computer was off at the time of the job, the job starts
  as soon as possible.
- The paths follow the XDG Base Directory specification.
- On Linux, `native-tls` uses OpenSSL of the operating system. CI builds the binaries on the oldest Ubuntu
  runner, so that they operate with an older glibc.

## Consequences

- Good: Most distributions have systemd. The user needs no root rights.
- Good: `systemctl --user` and `journalctl --user` show the jobs.
- Bad: The jobs run only while the user is logged in, unless the user enables lingering.
- Bad: Distributions without systemd, or without glibc and OpenSSL 3, cannot use serpula.
