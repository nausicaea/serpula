# Security policy

## Report a vulnerability

Do not open a public issue for a vulnerability.
Use the "Report a vulnerability" function of GitHub (private vulnerability reporting).
We reply in 7 days.

## Supported versions

Only the latest release gets security fixes.

## Security design

serpula keeps the password of a restic repository and, for S3, the access keys. A summary of the controls:

- The secrets are in one file. On macOS and Linux, the file has mode `0600`, and its directory has mode
  `0700`. On Windows, DPAPI encrypts the file with the key of the user.
- `serpula secret set` reads a password or a key without an echo, so that it is not in the shell history.
- serpula gives restic only the variables in [README.md](README.md), "Configuration".
- The scheduled jobs do not contain secrets. They contain only the path of serpula and the restic
  arguments. On Windows and Linux, a job runs with the rights of the user, without administrator or root rights.
- serpula downloads restic over HTTPS from the GitHub releases of restic. It runs the download only if the
  SHA-256 is equal to the value in the source code (ADR-0005).
- A notification gives only the restic command, the host name and the type of the error. It does not give
  the error message, because the message can contain paths or repository addresses.
- serpula sends notifications only over HTTPS, with the TLS library and the certificates of the operating
  system.
- The ntfy topic is 48 random hexadecimal characters from the random generator of the operating system. The topic is the only
  protection of the notifications on `ntfy.sh`.
- A lock file makes sure that only one restic command runs at a time.

## Recommendations for users

1. Keep the secrets file on a disk with full-disk encryption (FileVault, BitLocker or LUKS).
2. Do not put secrets into the scheduled jobs or into the shell history.
3. Do not publish your ntfy topic. Anyone with the topic can read the notifications.
4. Keep a copy of the repository password in a password manager. Without it, you cannot restore a backup.
5. Update serpula regularly. A new serpula version can also contain a new restic version.
