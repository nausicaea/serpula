# ADR-0003: Use conventional commits, ASD-STE100 and shared rules for agents

- Status: Accepted
- Date: 2026-12-11

## Context

One maintainer and AI coding agents change the code. The history, the changelog and the documentation must
stay clear.

## Decision

- Commit messages follow Conventional Commits. Commitizen checks them and makes the version and the
  changelog.
- Git hooks and CI do the checks of [CONTRIBUTING.md](../../CONTRIBUTING.md).
- Renovate updates the dependencies 7 days after a release.
- All documentation is in ASD-STE100 (see [the writing rules](../writing-style.md)).
- `AGENTS.md` gives the rules for agents. `CLAUDE.md` only refers to it.

## Consequences

- Good: Agents and humans use the same rules, and the changelog is clear.
- Bad: Contributors must learn the commit format and the writing rules.
