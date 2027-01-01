#!/usr/bin/env bash
# Usage: release/prepare.sh 0.2.0. Sets the version everywhere and gives the unreleased notes its heading.
# Run it on a branch, then review the diff. Running it again changes nothing.
set -euo pipefail
new=${1:-}
[[ $new =~ ^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(-rc\.[1-9][0-9]*)?$ ]] || { echo "Not a version: '$new'" >&2; exit 1; }
if git rev-parse -q --verify "refs/tags/v$new" >/dev/null; then echo "v$new is already released" >&2; exit 1; fi

# Only the newest version gets fixes, so versions only go up. A candidate may follow a plain version nobody released.
old=$(release/version.sh)
older() { echo "$new comes before $1" >&2; exit 1; }
if release/newer.sh "${old%%-*}" "${new%%-*}"; then older "$old"; fi
while read -r tag; do
  if release/newer.sh "${tag#v}" "$new"; then older "$tag"; fi
done < <(git tag --list 'v[0-9]*.[0-9]*.[0-9]*')

# A release candidate leaves the notes where they are, for the release itself.
if [[ $new == *-rc.* ]] || ! release/notes.sh "$new" >/dev/null; then
  release/notes.sh Unreleased >/dev/null || { echo "Write the notes under '## Unreleased' in CHANGELOG.md first" >&2; exit 1; }
  if [[ $new != *-rc.* ]]; then
    NEW="$new ($(date -u +%Y-%m-%d))" perl -pi -e 's/^## Unreleased$/## Unreleased\n\n## $ENV{NEW}/' CHANGELOG.md
  fi
fi

# An exact version, "=0.1.0", stays exact.
OLD=$old NEW=$new perl -pi -e \
  's/^version = "\Q$ENV{OLD}\E"/version = "$ENV{NEW}"/; s/version = "(=?)\Q$ENV{OLD}\E"/version = "$1$ENV{NEW}"/ if m{path = "crates/}' Cargo.toml
[[ $(release/version.sh) == "$new" ]] || { echo "Could not set the version in Cargo.toml" >&2; exit 1; }

# People copy this tag, and a candidate is not for them.
if [[ $new != *-rc.* ]]; then
  NEW=$new perl -pi -e 's/tag = "v[^"]+"/tag = "v$ENV{NEW}"/' crates/leno-rune/README.md
fi

# Only the workspace's own entries change in the lock files.
cargo update --workspace
for app in examples/*/; do (cd "$app" && cargo update --workspace); done
cargo registry build
