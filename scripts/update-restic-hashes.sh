#!/bin/sh
# update-restic-hashes BASE_REF [FILE]
# Set the SHA-256 values of the restic release files in src/restic.rs again (ADR-0005). The script changes
# them only if VERSION is different from the version in BASE_REF (a git commit, for example the base of a
# pull request). For a version that did not change, the values stay: a release file that changes under the
# same version must stop the download, not get a new value without notice.
# The script downloads each release file, calculates its SHA-256 and compares it with the SHA256SUMS file of
# the release. The workflow .github/workflows/renovate-hashes.yml runs this script on Renovate branches.
set -eu
base="$1"
file="${2:-src/restic.rs}"

version() { sed -n 's/^pub const VERSION: &str = "\(.*\)";$/\1/p'; }
new="$(version < "$file")"
old="$(git show "$base:./$file" | version)"
[ -n "$new" ] || { echo "$file has no VERSION" >&2; exit 1; }
if [ "$new" = "$old" ]; then
    echo "restic: version $new did not change, the SHA-256 values stay"
    exit 0
fi
echo "restic: ${old:-none} -> $new"

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
url="https://github.com/restic/restic/releases/download/v$new"
curl -fsSL -o "$tmp/SHA256SUMS" "$url/SHA256SUMS"
for pair in DARWIN_ARM64:darwin_arm64.bz2 DARWIN_AMD64:darwin_amd64.bz2 WINDOWS_AMD64:windows_amd64.zip \
    LINUX_AMD64:linux_amd64.bz2 LINUX_ARM64:linux_arm64.bz2; do
    name="SHA256_${pair%%:*}"
    asset="restic_${new}_${pair#*:}"
    curl -fsSL -o "$tmp/$asset" "$url/$asset" || { echo "No restic release file $asset" >&2; exit 1; }
    sum="$(sha256sum "$tmp/$asset" | cut -d' ' -f1)"
    grep -qx "$sum  $asset" "$tmp/SHA256SUMS" ||
        { echo "The SHA-256 of $asset is not in SHA256SUMS" >&2; exit 1; }
    grep -q "const $name: &str" "$file" || { echo "$file has no $name" >&2; exit 1; }
    # rustfmt can put the value on the next line.
    perl -0pi -e "s/(const $name: &str =\\s*\")[0-9a-f]{64}/\${1}$sum/" "$file"
    echo "  $name=$sum"
done
