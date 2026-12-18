#!/bin/sh
# Usage: curl -fsSL URL/install.sh | sh
set -eu
repo=Frankoslaw/rustybottles
version=${RUSTYBOTTLES_VERSION:-latest}
install_dir=${INSTALL_DIR:-"$HOME/.local/bin"}
fail() { printf '%s\n' "$*" >&2; exit 1; }
[ "$(uname -s)" = Linux ] || fail 'Only Linux is supported.'
case "$(uname -m)" in x86_64|amd64) ;; *) fail 'Only Linux x86-64 is supported.' ;; esac
if command -v curl >/dev/null 2>&1; then
    download() { curl --fail --silent --show-error --location --proto '=https' --proto-redir '=https' "$1" -o "$2"; }
elif command -v wget >/dev/null 2>&1; then
    download() { wget -q --https-only -O "$2" "$1"; }
else
    fail 'Install curl or wget first.'
fi
command -v sha256sum >/dev/null 2>&1 || fail 'sha256sum is required.'
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
trap 'exit 1' HUP INT TERM
asset=rustybottles-linux-x86_64
base="https://github.com/$repo/releases/latest/download"
if [ "$version" != latest ]; then
    case "$version" in v*) ;; *) version="v$version" ;; esac
    case "$version" in v[0-9]*.[0-9]*.[0-9]*) ;; *) fail "Invalid release version: $version" ;; esac
    case "$version" in *[!A-Za-z0-9.+-]*) fail "Invalid release version: $version" ;; esac
    base="https://github.com/$repo/releases/download/$version"
fi
printf 'Downloading rustybottles %s (Linux x86-64)…\n' "$version"
download "$base/$asset" "$work/$asset"
download "$base/$asset.sha256" "$work/$asset.sha256"
# Verify only the expected binary, never filenames supplied by a checksum manifest.
expected=$(cut -d ' ' -f 1 "$work/$asset.sha256")
[ "${#expected}" -eq 64 ] || fail 'Invalid checksum file.'
case "$expected" in *[!a-fA-F0-9]*) fail 'Invalid checksum file.' ;; esac
printf '%s  %s\n' "$expected" "$asset" > "$work/checksum"
(cd "$work" && sha256sum -c checksum)
mkdir -p "$install_dir"
# Install beside the destination, then rename so a failed copy preserves the existing executable.
staged=$(mktemp "$install_dir/.rustybottles.XXXXXX")
trap 'rm -rf "$work"; rm -f "$staged"' EXIT
install -m 755 "$work/$asset" "$staged"
actual_version=$("$staged" --version) || fail 'Downloaded executable cannot run on this system.'
case "$actual_version" in 'rustybottles '*) ;; *) fail 'Invalid release executable.' ;; esac
if [ "$version" != latest ]; then
    [ "$actual_version" = "rustybottles ${version#v}" ] || fail 'Executable version does not match the requested release.'
fi
mv -f "$staged" "$install_dir/rustybottles"
printf 'Installed %s\nEnsure %s is on your PATH.\n' "$install_dir/rustybottles" "$install_dir"
