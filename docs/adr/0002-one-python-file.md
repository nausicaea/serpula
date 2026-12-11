# ADR-0002: Make serpula one Python file with no dependencies

- Status: Superseded by ADR-0004
- Date: 2026-12-11 (the decision: 2026-08-15)

## Context

The first version of serpula was a Rust program with external crates. It needed a build for each computer.
The task of serpula is small: start restic, keep a lock, write plist files and send one HTTPS request.
macOS has Python 3.9 with the command line tools of Xcode.

## Options

1. Keep the Rust program.
2. Write a Python package with dependencies from PyPI.
3. Write one Python file that uses only the standard library.

## Decision

We use option 3. `serpula.py` contains all of the code and the unit tests, and stays compatible with
Python 3.9.

## Consequences

- Good: The user copies one file. There is no build and no third-party dependency.
- Bad: The code cannot use helper libraries or features of Python versions after 3.9.
