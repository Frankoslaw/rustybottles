#!/bin/sh
# Run inside the locked flake: nix develop --command sh scripts/check.sh
set -eu
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
python3 -m unittest discover -s tests -p 'test_*.py'
shellcheck install.sh scripts/*.sh
