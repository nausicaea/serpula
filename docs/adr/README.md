# Architecture decision records

This directory contains the architecture decision records (ADRs) of serpula.
An ADR records one important decision, the context and the consequences.

## Procedure: add an ADR

1. Copy `0000-template.md`.
2. Give the file the next number and a short name.
3. Write the context, the options and the decision.
4. Set the status to "Proposed".
5. Add a row to the index below.
6. Open a pull request.
7. When the maintainer accepts the pull request, set the status to "Accepted".

Do not change an accepted ADR. If a decision changes, write a new ADR.
Then set the status of the old ADR to "Superseded by ADR-NNNN".

## Index

| ADR | Title | Status |
| --- | --- | --- |
| [0001](0001-record-architecture-decisions.md) | Record the architecture decisions | Accepted |
| [0002](0002-one-python-file.md) | Make serpula one Python file with no dependencies | Superseded by ADR-0004 |
| [0003](0003-development-workflow.md) | Use conventional commits, ASD-STE100 and shared rules for agents | Accepted |
| [0004](0004-rust-for-macos-and-windows.md) | Write serpula in Rust for macOS and Windows | Accepted |
| [0005](0005-serpula-manages-restic.md) | serpula installs and manages restic | Accepted |
| [0006](0006-serpula-in-the-path.md) | Add the command `serpula` to the PATH | Accepted |
| [0007](0007-linux-with-systemd-user-units.md) | Add Linux with systemd user units | Accepted |
