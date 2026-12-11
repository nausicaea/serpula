# ADR-0003: Use conventional commits, ASD-STE100 and Renovate

- Status: Accepted
- Date: 2026-12-11

## Context

The project must be maintainable by one person for a long time. AI coding agents and the maintainer change
the code. The history, the changelog and the documentation must stay clear.

## Decision

- Commit messages follow Conventional Commits. Commitizen checks the messages in a Git hook. Commitizen
  makes the version number and the changelog (`cz bump`).
- Git hooks (pre-commit) run black, ruff, mypy, trufflehog and talisman. Before a push, they do the unit
  tests.
- GitHub Actions does the unit tests. The workflows use actions pinned to a commit SHA and have read-only
  permissions.
- Renovate opens pull requests for dependency updates. It waits 7 days after a release, to decrease the
  risk of a compromised package.
- Documentation is in ASD-STE100 Simplified Technical English.
- `AGENTS.md` gives the rules for AI coding agents. `CLAUDE.md` only refers to `AGENTS.md`.

## Consequences

- Good: The history and the changelog are clear.
- Good: Agents and humans use the same rules.
- Bad: Contributors must learn the commit format and the writing rules.
