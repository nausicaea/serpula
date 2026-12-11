# Contributing

serpula is one Python file with no dependencies (see [ADR-0002](docs/adr/0002-one-python-file.md)).

## Procedure: prepare the development environment

1. Install Python 3.9 or later. CI uses the version in `.github/workflows/ci.yml`.
2. Install the Git hooks. They format and examine the code, check the commit messages and do the tests
   before a push:

   ```bash
   pipx run pre-commit install --hook-type pre-commit --hook-type commit-msg --hook-type pre-push
   ```

You do not need macOS or restic for the tests.

## Procedure: do the checks before a pull request

1. Do all checks of the Git hooks:

   ```bash
   pipx run pre-commit run --all-files
   ```

   The hooks run black, ruff, mypy, trufflehog and talisman.

2. Do the tests:

   ```bash
   python3 -m unittest serpula -v
   ```

CI does the tests.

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

## Rules

- Write an ADR for each important decision (see [docs/adr](docs/adr/README.md)).
- Write the documentation in ASD-STE100 (see [docs/writing-style.md](docs/writing-style.md)).
- Add tests for each change. Add a test for each security control.
- Do not add real secrets, repository addresses or ntfy topics to the repository. Use synthetic test data.
- A contribution is in the public domain, as the rest of the project ([UNLICENSE](UNLICENSE)).
