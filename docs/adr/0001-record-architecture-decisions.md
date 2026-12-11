# ADR-0001: Record the architecture decisions

- Status: Accepted
- Date: 2026-12-11

## Context

serpula has one maintainer, and AI coding agents write a large part of the code. A new maintainer or an
agent must understand why serpula works as it does. Comments in the code do not give this history.

## Decision

We record each important decision in an ADR. We use the MADR format.
We write the ADRs in ASD-STE100 Simplified Technical English.

## Consequences

- Good: New maintainers and agents can read the reasons for the design.
- Good: A pull request that changes the architecture must include an ADR.
- Bad: Each important decision needs some more work.
