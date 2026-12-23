#!/usr/bin/env bash
# Reports whether local Git state is ready to reconcile with a GitHub beta release.
set -euo pipefail
cd "$(dirname "$0")/.."

TAG=${1:-}
if [ -z "$TAG" ]; then
  echo "Usage: scripts/release-status.sh vX.Y.Z-beta.N" >&2
  exit 2
fi

GH=${GH:-~/.local/bin/gh}
REMOTE_URL=$(git remote get-url origin)
REPO=$(printf '%s\n' "$REMOTE_URL" | sed -E 's#(git@github\.com:|https://github\.com/)([^/]+/[^.]+)(\.git)?$#\2#')

READY=0
if [ -n "$(git status --porcelain)" ]; then
  echo "LOCAL_DIRTY"
  READY=1
else
  echo "LOCAL_CLEAN"
fi

echo "BRANCH=$(git branch --show-current)"
echo "HEAD=$(git rev-parse HEAD)"
git fetch --quiet origin main --tags

if git rev-parse -q --verify "refs/remotes/origin/main" >/dev/null && [ "$(git rev-parse HEAD)" = "$(git rev-parse origin/main)" ]; then
  echo "ORIGIN_MAIN_MATCHES"
else
  echo "ORIGIN_MAIN_DIVERGED"
  READY=1
fi

if git rev-parse -q --verify "refs/tags/$TAG" >/dev/null; then
  echo "LOCAL_TAG=$TAG"
else
  echo "LOCAL_TAG_MISSING=$TAG"
  READY=1
fi

if "$GH" api "repos/$REPO/releases/tags/$TAG" >/dev/null 2>&1; then
  echo "GITHUB_RELEASE_EXISTS=$TAG"
else
  echo "GITHUB_RELEASE_MISSING=$TAG"
  READY=1
fi

exit "$READY"
