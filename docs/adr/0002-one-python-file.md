# ADR-0002: Make serpula one Python file with no dependencies

- Status: Accepted
- Date: 2026-12-11 (the decision: 2026-08-15)

## Context

The first version of serpula was a Rust program. It needed a build for each computer, and it used
external crates (for example `log` and `anyhow`). serpula has a small task: it starts restic, keeps a
lock, writes plist files and sends one HTTPS request. macOS has Python 3.9 with the command line tools of
Xcode.

## Options

1. Keep the Rust program.
2. Write a Python package with dependencies from PyPI.
3. Write one Python file that uses only the standard library.

## Decision

We use option 3. `serpula.py` contains all of the code and the unit tests. It uses only the Python
standard library, and it stays compatible with Python 3.9. We removed the Rust version on 2026-08-15.

## Consequences

- Good: The user copies one file. There is no build and no installation of packages.
- Good: There are no third-party dependencies that can contain vulnerabilities.
- Bad: The code must use `http.client`, `argparse` and `xml.etree` without helper libraries.
- Bad: The code cannot use features of Python versions after 3.9.
