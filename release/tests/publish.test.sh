#!/usr/bin/env bash
# Fix 4: what is published once is never replaced. Reruns pass only with the same files and the same commit.
# shellcheck source=release/tests/lib.sh
source "$(dirname "$0")/lib.sh"
fake_repo
fake_gh
printf '#!/bin/sh\necho "$*" >> "%s/cargo.log"\n' "$work" > "$work/bin/cargo" && chmod +x "$work/bin/cargo"
same_files() { diff -r out "$FAKE/releases/$1/files"; }

archives out && for file in out/*.tar.gz; do echo signature > "$file.minisig"; done
echo sums > out/SHA256SUMS
passes "a new release" release/github.sh 0.2.0 out
passes "with every file" same_files v0.2.0
passes "is not latest yet" grep -q -- '^release create .*--verify-tag.*--latest=false$' "$FAKE/gh.log"
passes "the same files again" release/github.sh 0.2.0 out
said "already published with these files"
echo other > out/SHA256SUMS
refuses "other files for the same version" "Release the next version" release/github.sh 0.2.0 out
never "touches a published release" same_files v0.2.0
on_github v0.2.0 draft
passes "a leftover draft is replaced" release/github.sh 0.2.0 out
passes "with every new file" same_files v0.2.0
passes "a release candidate" release/github.sh 0.3.0-rc.1 out
passes "is a pre-release and says nothing about latest" grep -q -- '^release create v0.3.0-rc.1 .*--prerelease$' "$FAKE/gh.log"
never "marks a candidate as latest" grep -- '^release create v0.3.0-rc.1 .*--latest' "$FAKE/gh.log"
touch "$FAKE/down"
refuses "to guess while GitHub does not answer" "Could not ask GitHub" release/github.sh 0.2.0 out
rm "$FAKE/down"
never "lets the workflow overwrite an artifact" grep -n 'overwrite: *true' "$repo/.github/workflows/release.yml"

mkdir "$work/web"
serve "$work/web"
export CRATES_INDEX=$address CRATES_FILES=$address/files
on_registry() { # NAME COMMIT. The registry also has an older version of it.
  mkdir -p "$work/web/${1:0:2}/${1:2:2}" "$work/web/files/$1" "$1-0.2.0"
  printf '%s\n' '{"vers":"0.1.0"}' '{"vers":"0.2.0"}' > "$work/web/${1:0:2}/${1:2:2}/$1"
  echo "{\"git\":{\"sha1\":\"$2\"}}" > "$1-0.2.0/.cargo_vcs_info.json"
  tar -czf "$work/web/files/$1/$1-0.2.0.crate" "$1-0.2.0"
}
on_registry leno "$(git rev-parse HEAD)"
passes "goes on after a half-finished run" release/publish.sh 0.2.0
calls() { for crate in "$@"; do echo "publish --locked --no-verify -p $crate"; done; }
passes "with the missing crates, in order, and no other options" test "$(cat "$work/cargo.log")" = "$(calls leno-theme leno-gpui leno-cli)"
echo '{"vers":"0.1.0"}' > "$work/web/le/no/leno" && rm "$work/cargo.log"
passes "a crate of which only an older version is out" release/publish.sh 0.2.0
passes "gets the new one" test "$(head -n 1 "$work/cargo.log")" = "$(calls leno)"
on_registry leno "$(git rev-parse HEAD)" && rm "$work/cargo.log"
mkdir -p "$work/web/le/no" && echo 503 > "$work/web/le/no/leno-theme.status"
refuses "to guess while crates.io is broken" "crates.io answered 503 for leno-theme" release/publish.sh 0.2.0
never "publishes anything then" test -e "$work/cargo.log"
rm "$work/web/le/no/leno-theme.status"
on_registry leno-theme 0000
refuses "a crate from another commit" "was published from 0000" release/publish.sh 0.2.0
