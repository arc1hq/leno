#!/usr/bin/env bash
# What a run of release.yml does: a new release, the rest of a half-finished one, or nothing. And the two steps that
# write to GitHub without files: the tag and "latest".
# shellcheck source=release/tests/lib.sh
source "$(dirname "$0")/lib.sh"
fake_repo
keys active standby
release/keys.sh write > /dev/null
save "Keys"
fake_gh
head=$(git rev-parse HEAD)
# plans TEXT MODE [EVENT]
plans() {
  export GITHUB_EVENT_NAME=${3:-push}
  release/plan.sh > "$work/output" 2> "$work/why" || wrong "$1 (it failed)"
  passes "$1: ${2:-nothing to do}" test "$(cat "$work/output")" = "version=0.2.0"$'\n'"mode=$2"
}

plans "started by hand" rehearsal workflow_dispatch
plans "a new version" release
passes "says so in the summary" test "$(GITHUB_STEP_SUMMARY=$work/summary release/plan.sh > /dev/null 2>&1; cat "$work/summary")" = "Release 0.2.0"
git_ tag v0.2.0
plans "all jobs again after the tag" release
on_github v0.2.0 draft
plans "all jobs again with a draft" release
on_github v0.2.0 published && echo v0.1.0 > "$FAKE/latest"
plans "all jobs again after the GitHub release" finish
touch "$FAKE/down"
refuses "to guess while GitHub does not answer" "Could not ask GitHub" release/plan.sh
rm "$FAKE/down"
echo v0.2.0 > "$FAKE/latest"
plans "all jobs again after everything" ""
echo text > README.md && save "Text"
plans "a later commit" ""
passes "is no reason to warn" test -z "$(grep warning "$work/why" || true)"
rm -r "$FAKE/releases/v0.2.0"
plans "a later commit after a half-finished release" ""
passes "names the commit to go on with" grep -q "Rerun the release of commit $head" "$work/why"
git_ tag -d v0.2.0 > /dev/null
rm -r crates/leno-cli/keys
refuses "a release without keys" "no signing keys" release/plan.sh
printf '%s\n' '# Changelog' '' '## Unreleased' > CHANGELOG.md
plans "a version without notes" ""

passes "a new tag" release/tag.sh 0.2.0 "$head"
passes "on the commit" test "$(cat "$FAKE/tags/v0.2.0")" = "$head"
passes "the same tag again" release/tag.sh 0.2.0 "$head"
refuses "a tag on another commit" "is on another commit: $head" release/tag.sh 0.2.0 "$(git rev-parse HEAD)"
touch "$FAKE/protected"
refuses "a tag that GitHub does not take" "Push it yourself" release/tag.sh 0.3.0 "$head"

rm "$FAKE/latest"
for version in 0.1.0 0.2.0 0.3.0-rc.1; do on_github "v$version" published; done
passes "a candidate" release/announce.sh 0.3.0-rc.1
passes "does not become the latest" test ! -e "$FAKE/latest"
passes "the first release" release/announce.sh 0.2.0
passes "becomes the latest" test "$(cat "$FAKE/latest")" = v0.2.0
passes "the same one again" release/announce.sh 0.2.0
passes "an older release" release/announce.sh 0.1.0
passes "leaves the newer one there" test "$(cat "$FAKE/latest")" = v0.2.0

# Which checks a push needs, and waiting for them.
export BEFORE=$head AFTER=$head
# needs FILES TEXT RUST INSTALL
needs() {
  printf '%s\n' "$1" > "$FAKE/changed"
  passes "$2: rust=$3 install=$4" test "$(release/changed.sh)" = "rust=$3"$'\n'"install=$4"
}
rm -f "$FAKE/tags/v0.2.0"
needs apps/web/src/a.css "the site, before a release" true true
echo "$head" > "$FAKE/tags/v0.2.0"
needs apps/web/src/a.css "only the site" false false
needs $'apps/web/src/a.css\nrelease/AGENTS.md' "the site and notes for agents" false false
needs $'apps/web/src/a.css\ncrates/leno/src/lib.rs' "the site and a crate" true false
needs release/install.ps1 "an install script" true true
needs .github/workflows/check.yml "a workflow" true true
needs "$(for i in {1..300}; do echo "apps/web/$i"; done)" "more files than GitHub names" true true
BEFORE=0000000000000000000000000000000000000000 needs apps/web/src/a.css "a new branch" true true
BEFORE='' needs apps/web/src/a.css "a run by hand" true true

export PASSED_WAIT=0
echo "completed success https://run" > "$FAKE/run"
passes "checks that passed" release/passed.sh "$head"
echo "completed failure https://run" > "$FAKE/run"
refuses "checks that failed" "did not pass: https://run" release/passed.sh "$head"
echo "completed cancelled https://run" > "$FAKE/run"
refuses "checks that were cancelled" "did not pass" release/passed.sh "$head"
echo "in_progress  https://run" > "$FAKE/run"
refuses "checks that never finish" "in time" release/passed.sh "$head"
