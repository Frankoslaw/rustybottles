#!/bin/sh
# Build the same portable executable locally and in GitHub Actions.
set -eu
cd "$(git rev-parse --show-toplevel)"
output=$(nix build --no-update-lock-file --no-link --print-out-paths .#release)
mkdir -p dist
asset=rustybottles-linux-x86_64
install -m 755 "$output/bin/rustybottles" "dist/$asset"
(cd dist && sha256sum "$asset" > "$asset.sha256")
printf 'Release assets written to dist/\n'
