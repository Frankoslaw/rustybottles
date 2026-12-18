#!/bin/sh
set -eu
[ "$#" -eq 1 ] || { echo "Usage: $0 VERSION" >&2; exit 1; }
version=$1
target=x86_64-unknown-linux-gnu
python3 scripts/check-version.py --release "v$version"
cargo build --locked --release --target "$target"
mkdir -p dist
archive="rustybottles-v${version}-${target}.tar.gz"
# Keep a single top-level executable so installers need not interpret arbitrary paths.
tar -czf "dist/$archive" -C "target/$target/release" rustybottles
(cd dist && sha256sum "$archive" > "$archive.sha256")
