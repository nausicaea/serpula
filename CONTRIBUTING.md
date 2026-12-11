# Contributing

## Procedure: prepare the development environment

1. Install Rust with [rustup](https://rustup.rs/) (ADR-0004).
2. Install the Git hooks. They format and examine the code, check the commit messages and do the tests
   before a push:

   ```bash
   pipx run pre-commit install --hook-type pre-commit --hook-type commit-msg --hook-type pre-push
   ```

You do not need macOS, Windows or restic for the tests. To examine the code of the other platforms, add
their targets:

```bash
rustup target add aarch64-apple-darwin x86_64-pc-windows-msvc
```

## Procedure: do the checks before a pull request

1. Do all checks of the Git hooks:

   ```bash
   pipx run pre-commit run --all-files
   ```

   The hooks run cargo fmt, cargo clippy, trufflehog and talisman.

2. Do the tests:

   ```bash
   cargo test
   ```

3. Examine the code for the other platforms:

   ```bash
   cargo clippy --all-targets --target aarch64-apple-darwin -- -D warnings
   ```

   ```bash
   cargo clippy --all-targets --target x86_64-pc-windows-msvc -- -D warnings
   ```

CI does the checks and the tests on Linux, macOS and Windows.

## Commit messages

Use [Conventional Commits](https://www.conventionalcommits.org/). Examples:

- `feat(install): add an option for the time of the check`
- `fix(proxy): keep PATH in the environment of restic`
- `docs(adr): add ADR-0004 for the notification service`

You can use `pipx run --spec commitizen cz commit` to write the message.

## Procedure: make a release

1. Make sure that CI passes on `main`.
2. Increase the version and update the changelog:

   ```bash
   pipx run --spec commitizen cz bump
   ```

3. Push the commit and the tag:

   ```bash
   git push --follow-tags
   ```

CI builds the binaries for each tag and attaches them to a GitHub release.

## Procedure: update restic

1. Find the version of the latest restic release.
2. Download its `SHA256SUMS` file:

   ```bash
   curl -sSL https://github.com/restic/restic/releases/download/v0.20.0/SHA256SUMS
   ```

3. In `src/restic.rs`, change `VERSION`. Copy the SHA-256 values of the `darwin_arm64`, `darwin_amd64` and
   `windows_amd64` files into `asset`.
4. Install serpula on macOS and on Windows. Make sure that the download is successful.

## Rules

- Write an ADR for each important decision (see [docs/adr](docs/adr/README.md)).
- Write the documentation in ASD-STE100 (see [docs/writing-style.md](docs/writing-style.md)).
- Add tests for each change. Add a test for each security control.
- Do not add real secrets, repository addresses or ntfy topics to the repository. Use synthetic test data.
- A contribution is in the public domain, as the rest of the project ([UNLICENSE](UNLICENSE)).
