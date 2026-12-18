#!/bin/sh
# Usage: curl -fsSL URL/install.sh | sh
set -eu
repo=Frankoslaw/rustybottles
version=${RUSTYBOTTLES_VERSION:-latest}
install_dir=${INSTALL_DIR:-"$HOME/.local/bin"}
fail() { printf '%s\n' "$*" >&2; exit 1; }
[ "$(uname -s)" = Linux ] || fail 'Only Linux is supported.'
case "$(uname -m)" in
    x86_64|amd64) target=x86_64-unknown-linux-gnu ;;
    *) fail 'Only Linux x86-64 release binaries are available.' ;;
esac
command -v getconf >/dev/null 2>&1 || fail 'glibc 2.39 or newer is required.'
libc=$(getconf GNU_LIBC_VERSION 2>/dev/null) || fail 'glibc 2.39 or newer is required (musl is unsupported).'
libc_version=${libc#glibc }
major=${libc_version%%.*}
minor=${libc_version#*.}
minor=${minor%%.*}
[ "$major" -gt 2 ] || { [ "$major" -eq 2 ] && [ "$minor" -ge 39 ]; } || fail 'glibc 2.39 or newer is required.'
if command -v curl >/dev/null 2>&1; then
    download() { curl --fail --silent --show-error --location --proto '=https' --proto-redir '=https' "$1" -o "$2"; }
elif command -v wget >/dev/null 2>&1; then
    download() { wget -q --https-only -O "$2" "$1"; }
else
    fail 'Install curl or wget first.'
fi
command -v sha256sum >/dev/null 2>&1 || fail 'sha256sum is required.'
command -v tar >/dev/null 2>&1 || fail 'tar is required.'
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
trap 'exit 1' HUP INT TERM
if [ "$version" = latest ]; then
    download "https://api.github.com/repos/$repo/releases/latest" "$work/release.json"
    version=$(sed -n 's/.*"tag_name":[[:space:]]*"\([^"]*\)".*/\1/p' "$work/release.json")
fi
case "$version" in v*) ;; *) version="v$version" ;; esac
# The tag becomes part of a URL and filename; reject separators and shell metacharacters.
case "$version" in v[0-9]*.[0-9]*.[0-9]*) ;; *) fail "Invalid release version: $version" ;; esac
case "$version" in *[!A-Za-z0-9.+-]*) fail "Invalid release version: $version" ;; esac
archive="rustybottles-${version}-${target}.tar.gz"
base="https://github.com/$repo/releases/download/$version"
printf 'Downloading rustybottles %s (%s)…\n' "$version" "$target"
download "$base/$archive" "$work/$archive"
download "$base/$archive.sha256" "$work/$archive.sha256"
# Verify only the expected archive, never filenames supplied by a checksum manifest.
expected=$(cut -d ' ' -f 1 "$work/$archive.sha256")
[ "${#expected}" -eq 64 ] || fail 'Invalid checksum file.'
case "$expected" in *[!a-fA-F0-9]*) fail 'Invalid checksum file.' ;; esac
printf '%s  %s\n' "$expected" "$archive" > "$work/checksum"
(cd "$work" && sha256sum -c checksum)
# Extract only the expected executable.
tar -xzf "$work/$archive" -C "$work" -- rustybottles
[ -f "$work/rustybottles" ] && [ ! -L "$work/rustybottles" ] || fail 'Release executable is missing or invalid.'
mkdir -p "$install_dir"
# Install beside the destination, then rename so a failed copy preserves the existing executable.
staged=$(mktemp "$install_dir/.rustybottles.XXXXXX")
trap 'rm -rf "$work"; rm -f "$staged"' EXIT
install -m 755 "$work/rustybottles" "$staged"
actual_version=$("$staged" --version) || fail 'Downloaded executable cannot run on this system.'
[ "$actual_version" = "rustybottles ${version#v}" ] || fail 'Executable version does not match the requested release.'
mv -f "$staged" "$install_dir/rustybottles"
printf 'Installed %s\nEnsure %s is on your PATH.\n' "$install_dir/rustybottles" "$install_dir"
