#!/bin/sh
# Validate and push an annotated release tag; GitHub Actions builds a draft release.
set -eu
[ "$#" -eq 1 ] || { echo "Usage: $0 vMAJOR.MINOR.PATCH[-PRERELEASE]" >&2; exit 1; }
tag=$1
cd "$(git rev-parse --show-toplevel)"
[ -z "$(git status --porcelain)" ] || { echo 'Commit all changes before releasing.' >&2; exit 1; }
nix develop --no-update-lock-file --command python3 scripts/check-version.py --release "$tag"
if git rev-parse --verify "refs/tags/$tag" >/dev/null 2>&1; then
    echo "Tag $tag already exists." >&2
    exit 1
fi
nix develop --no-update-lock-file --command sh scripts/check.sh
sh scripts/package-release.sh
after_checks=$(git status --porcelain --untracked-files=no)
[ -z "$after_checks" ] || { echo 'Checks modified tracked files; commit them before releasing.' >&2; exit 1; }
git tag -a "$tag" -m "Release $tag"
# Push only the tag. A failed push leaves the local tag available for retry.
git push origin "refs/tags/$tag"
printf '\nRelease builds queued for %s. Review and publish the draft on GitHub when complete.\n' "$tag"
