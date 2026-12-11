# ADR-0004: Write serpula in Rust for macOS and Windows

- Status: Accepted
- Date: 2026-12-11

## Context

A user must make backups on Windows 11. Windows has no Python, and the user can install only serpula.
The binaries will possibly need a code signature. ADR-0002 assumed that each computer has Python.

## Options

1. Keep the Python file. Supply a Windows zip file with the embeddable Python.
2. Freeze the Python file into an `.exe` (PyInstaller or Nuitka).
3. Write serpula again in Rust. Release one binary for each platform.

## Decision

We use option 3. It gives one native binary that we can sign. This ADR supersedes ADR-0002.

A `Scheduler` interface has one backend for each platform:

- macOS: launchd agents in `~/Library/LaunchAgents`. The labels and the paths do not change.
- Windows: Task Scheduler tasks in the folder `\net.nausicaea.serpula`. A task runs only when the user is
  logged on, so it needs no administrator rights and no password. `conhost.exe --headless` starts
  serpula without a console window.

On Windows, DPAPI encrypts the secrets file with the key of the user.

## Consequences

- Good: The user copies one file. There is no runtime to install.
- Good: We can sign the binaries.
- Bad: Each release needs a build for each platform. CI does the builds.
- Bad: The code has third-party crates. `cargo audit` examines them.
