# CI and releases

One version and one tag cover everything. Each script here says what it does in its first lines.

| Workflow | Starts | Does |
| --- | --- | --- |
| `check.yml` | Every push to main and pull request | Tests everything on Linux and Windows. The Rust jobs are skipped when only the site changed |
| `mac.yml` | A push to main that changes the crates | Tests on a Mac. Nothing waits for it, so look at it before approving a release |
| `site.yml` | By hand | Builds the site, and puts it on leno.rs with "publish" |
| `release.yml` | By hand: a rehearsal that publishes nothing. A new version on main: a release | |

```sh
release/tests/run.sh       # the release scripts, with fake services
release/items.sh gpui      # every component alone, also: rune
release/package.sh         # what crates.io would get
apps/web/deploy/test.sh    # the built site in Cloudflare's local server
```

## Release

1. Write what changed under `## Unreleased` in `CHANGELOG.md`.
2. Run `release/prepare.sh 0.2.0-rc.1` and get it onto main. Versions only go up. It also adds the files of the last release to `kits/old`, for `leno update`, so fetch the tags first.
3. Approve the `release` job, then try it: `LENO_VERSION=0.2.0-rc.1 sh release/install.sh`.
4. Do the same with `0.2.0`, from the same code.
5. Run **Site** with "publish". Until then leno.rs offers the old version.

## When it goes wrong

- **Before the tag:** nothing is public. Fix main and push.
- **After the tag:** rerun the failed jobs. Finished parts are skipped. If GitHub refuses the tag, the error shows the command to push it yourself.
- **The code is wrong:** yank the crates and release a patch. If it was already the latest, run `gh release edit v0.1.0 --latest` with the last good version and roll `leno-site` back in Cloudflare.
- **The site is wrong:** roll `leno-site` back in Cloudflare.
- **Signing key leaked:** delete the secret `MINISIGN_KEY`, copy `standby.pub` over `active.pub`, make a new standby key, run `release/keys.sh write`, set `MINISIGN_KEY` to the old standby's secret, and release at once.
- **Cloudflare token leaked:** revoke it, roll the site back, and compare the live install scripts with the release tag.

## Setup

- Signing keys: the public halves are in `crates/leno-cli/keys`. The owner keeps the secret halves offline, in two places.
- Environment `release`, for main only, waits for the owner's approval. It holds `MINISIGN_KEY`.
- Environment `production`, for main only, holds `CLOUDFLARE_API_TOKEN`.
- Variables: `LENO_RELEASES` and `LENO_SITE` turn releases and the site on.
- crates.io trusts `release.yml` in the environment `release`, so it needs no token. A new crate in `crates.txt` needs its first version by hand: at the tag, with a one-day token, run `release/publish.sh VERSION`. Then add trusted publishing to it and rerun the failed job.
- Cloudflare: Always Use HTTPS is on. Speed Brain, Rocket Loader, Email Obfuscation and automatic analytics stay off.
