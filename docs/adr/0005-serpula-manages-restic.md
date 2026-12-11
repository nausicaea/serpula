# ADR-0005: serpula installs and manages restic

- Status: Proposed
- Date: 2026-12-11

## Context

The Windows user can install only serpula. On macOS, serpula also needed restic in the `PATH`.

## Options

1. The user installs restic.
2. serpula contains the restic binary.
3. `serpula install` downloads a pinned restic release and examines its SHA-256.

## Decision

We use option 3 on all platforms. The version and the SHA-256 values are constants in `src/restic.rs`.
Renovate updates the version. A workflow then calculates the SHA-256 values and compares them with the
`SHA256SUMS` file of the release. The
binary is in the `bin` directory of serpula, not in the `PATH`. A scheduled job downloads restic again if
the binary is missing.

## Consequences

- Good: serpula and restic stay small and separate. Each platform uses the same procedure.
- Good: A changed download does not run, because its SHA-256 is not correct.
- Bad: A new restic version needs a workflow that can push to the Renovate branches.
- Bad: restic has no Windows ARM release. Windows on ARM uses the x86-64 release with emulation.
