#!/bin/sh
# Validate and push an annotated release tag; GitHub Actions builds a draft release.
set -eu
[ "$#" -eq 1 ] || { echo "Usage: $0 vMAJOR.MINOR.PATCH[-PRERELEASE]" >&2; exit 1; }
tag=$1
cd "$(git rev-parse --show-toplevel)"
[ -z "$(git status --porcelain)" ] || { echo 'Commit all changes before releasing.' >&2; exit 1; }
python3 scripts/check-version.py --release "$tag"
if git rev-parse --verify "refs/tags/$tag" >/dev/null 2>&1; then
    echo "Tag $tag already exists." >&2
    exit 1
fi
python3 -m unittest discover -s tests -p 'test_*.py'
sh -n install.sh scripts/release.sh scripts/package-release.sh
cargo test --locked
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
git tag -a "$tag" -m "Release $tag"
# Push only the tag. A failed push leaves the local tag available for retry.
git push origin "refs/tags/$tag"
printf '\nRelease builds queued for %s. Review and publish the draft on GitHub when complete.\n' "$tag"
