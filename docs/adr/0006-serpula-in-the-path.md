# ADR-0006: Add the command `serpula` to the PATH

- Status: Proposed
- Date: 2026-12-11

## Context

`serpula install` copies serpula to `DATA/bin` (ADR-0005). This directory is not in the PATH. The user
must type the full path for each manual command, for example `serpula unlock` or `serpula secret set`.

`DATA/bin` also contains restic. If `DATA/bin` is in the PATH, this restic can replace a restic that the
user installed. The paths of `DATA` contain spaces on macOS (`Application Support`).

## Options

1. Show the full path at the end of the installation. The user adds an alias.
2. Add `DATA/bin` to the PATH.
3. Put only a command `serpula` in a separate directory, and add that directory to the PATH.

## Decision

We use option 3. The scheduled jobs continue to start the installed copy in `DATA/bin`.

- macOS: `~/.local/bin/serpula` is a symbolic link to the installed copy. Other tools also use
  `~/.local/bin`. If it is not in the PATH, serpula adds a block of lines to `~/.zprofile` (zsh) or to the
  login profile of bash. `/usr/local/bin` needs administrator rights on Apple silicon.
- Windows: a symbolic link needs administrator rights or the developer mode. Thus `DATA\path\serpula.cmd`
  starts the installed copy. serpula adds `DATA\path` to the end of the PATH of the user in the registry
  (`HKEY_CURRENT_USER\Environment`). Then it sends `WM_SETTINGCHANGE`.

serpula does not replace or remove a file that it did not write. `serpula uninstall` removes the command
and the change to the PATH.

## Consequences

- Good: The user can type `serpula` in a new terminal after the installation.
- Good: restic does not go into the PATH.
- Good: No administrator rights and no new dependency. Windows uses more features of `windows-sys`.
- Bad: serpula changes a login profile of the user on macOS. Other shells, for example fish, need a manual
  change.
- Bad: On Windows, Ctrl+C in a `serpula` command can ask "Terminate batch job (Y/N)?", because cmd.exe
  starts the command script.
- Bad: Terminals that are open during the installation do not get the new PATH.
