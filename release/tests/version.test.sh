#!/usr/bin/env bash
# shellcheck source=release/tests/lib.sh
source "$(dirname "$0")/lib.sh"
fake_repo
mkdir "$work/bin"
printf '#!/bin/sh\necho "$*" >> "%s/cargo.log"\n' "$work" > "$work/bin/cargo" && chmod +x "$work/bin/cargo"
PATH=$work/bin:$PATH

refuses "a wrong version" "Not a version" release/prepare.sh 1.2
passes "a release candidate" release/prepare.sh 0.3.0-rc.1
passes "keeps the notes of a candidate under Unreleased" grep -qx '## Unreleased' CHANGELOG.md
never "gives a candidate a heading" grep -q 'rc' CHANGELOG.md
passes "a candidate has notes" test "$(release/notes.sh 0.3.0-rc.1)" = $'\nNew things.'
passes "a version stays loose" grep -qF 'leno = { version = "0.3.0-rc.1", path' Cargo.toml
passes "an exact version stays exact" grep -qF 'leno-theme = { version = "=0.3.0-rc.1", path' Cargo.toml
passes "another crate is left alone" grep -qF 'other = { version = "0.2.0" }' Cargo.toml
passes "the release after its candidate" release/prepare.sh 0.3.0
passes "moves the notes" test "$(release/notes.sh 0.3.0)" = $'\nNew things.'
cp CHANGELOG.md Cargo.toml "$work/"
passes "a second run" release/prepare.sh 0.3.0
passes "changes no notes" cmp CHANGELOG.md "$work/CHANGELOG.md"
passes "changes no versions" cmp Cargo.toml "$work/Cargo.toml"
passes "builds the registry" test "$(tail -n 1 "$work/cargo.log")" = "registry build"
refuses "the next version without notes" "Write the notes" release/prepare.sh 0.4.0
refuses "a lower version" "0.2.9 comes before 0.3.0" release/prepare.sh 0.2.9
passes "changes nothing then" cmp Cargo.toml "$work/Cargo.toml"
git_ tag v0.5.0
refuses "a version that is tagged" "already released" release/prepare.sh 0.5.0
refuses "a version before a released one" "0.4.0 comes before v0.5.0" release/prepare.sh 0.4.0
refuses "a candidate of a released version" "0.5.0-rc.2 comes before v0.5.0" release/prepare.sh 0.5.0-rc.2

while read -r new old; do
  passes "$new comes after $old" release/newer.sh "$new" "$old"
  never "says the opposite too" release/newer.sh "$old" "$new"
done <<'PAIRS'
0.2.0 0.1.9
0.10.0 0.9.0
0.2.0 0.2.0-rc.3
0.2.0-rc.10 0.2.0-rc.9
0.2.1-rc.1 0.2.0
PAIRS
never "says that a version comes after itself" release/newer.sh 0.2.0 0.2.0

cd "$repo"
printf '#!/bin/sh\necho "$*" > "%s/rustup.log"\n' "$work" > "$work/bin/rustup" && chmod +x "$work/bin/rustup"
GITHUB_ENV=$work/env passes "installs the Rust of release/rust-version" release/rust.sh --target some
passes "that one" grep -q "install $(cat release/rust-version) .*--target some" "$work/rustup.log"
passes "for all later steps" test "$(cat "$work/env")" = "RUSTUP_TOOLCHAIN=$(cat release/rust-version)"
never "installs Rust in another way" grep -rnE 'rustup |toolchain:|RUST:' .github
