# Security policy

## Report a vulnerability

Do not open a public issue for a vulnerability.
Use the "Report a vulnerability" function of GitHub (private vulnerability reporting).
We reply in 7 days.

## Supported versions

Only the latest release gets security fixes.

## Security design

serpula keeps the password of a restic repository and, for S3, the access keys. A summary of the controls:

- The secrets are in one file. The file has mode `0600`, and its directory has mode `0700`.
- serpula gives restic only the variables of an allow list (see [README.md](README.md), "Configuration").
- The launchd agents do not contain secrets. They contain only the restic arguments and `PATH`.
- A notification gives only the restic command, the host name and the type of the error. It does not give
  the error message, because the message can contain paths or repository addresses.
- serpula sends notifications only over HTTPS, with the certificate check of the Python standard library.
- The ntfy topic is 48 random hexadecimal characters (`secrets.token_hex`). The topic is the only
  protection of the notifications on `ntfy.sh`.
- A lock file makes sure that only one restic command runs at a time.
- serpula has no dependencies other than the Python standard library and restic.

## Recommendations for users

1. Keep the secrets file on a disk with full-disk encryption (FileVault).
2. Do not put secrets into the launchd agents or into the shell history.
3. Do not publish your ntfy topic. Anyone with the topic can read the notifications.
4. Keep a copy of the repository password in a password manager. Without it, you cannot restore a backup.
5. Update serpula and restic regularly.
