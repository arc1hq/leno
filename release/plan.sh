#!/usr/bin/env bash
# Decides what release.yml does, and prints version=... and mode=... for its other jobs. The reason goes to stderr
# and to the summary of the run.
# rehearsal  started by hand
# release    a new version, or one whose tag is already on this commit but that never got to its GitHub release
# finish     the GitHub release is out, but it was not tried and marked as latest
# (empty)    nothing to do
set -euo pipefail
version=$(release/version.sh) mode='' why=
tagged=$(git rev-parse -q --verify "refs/tags/v$version^{commit}" || true)
if [[ $GITHUB_EVENT_NAME == workflow_dispatch ]]; then
  mode=rehearsal why="Rehearsal of $version. Nothing is published."
elif ! release/notes.sh "$version" > /dev/null; then
  why="CHANGELOG.md has no notes for $version, so this is not a release."
elif [[ -z $tagged ]]; then
  mode=release why="Release $version"
else
  state=$(release/state.sh "v$version")
  if [[ $tagged != "$(git rev-parse HEAD)" ]]; then
    why="v$version is already tagged, on another commit."
    if [[ $state != published ]]; then
      echo "::warning::v$version is tagged but was never published. Rerun the release of commit $tagged." >&2
    fi
  elif [[ $state != published ]]; then
    mode=release why="Release $version, continued after its tag"
  elif [[ $(release/released.sh) != "v$version" ]]; then
    mode=finish why="Release $version is published. Trying it is what is left."
  else
    why="v$version is already the latest release."
  fi
fi
if [[ $mode == release || $mode == finish ]]; then release/keys.sh require >&2; fi
echo "$why" | tee -a "${GITHUB_STEP_SUMMARY:-/dev/null}" >&2
printf '%s\n' "version=$version" "mode=$mode"
