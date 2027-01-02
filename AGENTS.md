# Leno

UI behaviors and components for Rust apps, for two renderers: Rune and GPUI. Work in the lowest layer that owns the change.

| Layer | Where |
| --- | --- |
| Interaction decisions, no renderer | `crates/leno` |
| Events, focus, accessibility | `crates/leno-rune`, `crates/leno-gpui` |
| Colors, sizes, motion | `crates/leno-theme` |
| Styled components, copied into people's apps | `crates/leno-cli/kits/{rune,gpui}` |
| The `leno` command | `crates/leno-cli/src` |
| The skill for agents that use Leno | `skills/leno/SKILL.md`, also served by the site |
| The site | `apps/web`, see its `AGENTS.md` |
| CI and releases | `release`, see its `AGENTS.md` |

## Kits

- `crates/leno-cli/kits` holds the only copy of each component. `leno-rune-ui` and `leno-gpui-ui` compile those files for tests and examples, and are never published.
- Each kit is one flat folder whose files refer to each other with `super::`, because they land in one folder in someone's app.
- Titles, descriptions and groups are in `kits/catalog.toml`. After any kit change, run `cargo registry build` and commit what it generates.
- Keep both kits alike, or say why they differ.
- Copied files contain only our own code, except `icons.rs`: their license lets people drop the notice.
- The format of `leno.lock` is fixed from 0.1.0 on, because `leno update` merges from it.

## Checks

```sh
cargo registry check
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
RUSTDOCFLAGS="-D warnings" cargo doc --locked --workspace --no-deps
```

`examples/settings` and `examples/gpui-settings` are separate workspaces. Run fmt, clippy and test there too with `--manifest-path`, and update their lockfiles when a renderer moves.

Test through the public interface: feed inputs and assert effects in the core, press keys and move the pointer in the headless runtimes. Cover focus after dismissal, and targets that get disabled or removed.

## Conventions

- Commit messages follow Conventional Commits: `feat(web): add a spinning 404`, `fix(gpui): …`, `ci: …`.
- `leno`, `leno-theme` and `leno-cli` support Rust 1.89, the Rune crates 1.99, the GPUI crates 1.100. CI uses `release/rust-version`.
- Comments are short and say why. Text for users is plain, and names no other product as inspiration.
- The Markdown in `crates/*/docs` and the crate READMEs is compiled into rustdoc and the site.
- Code, icons or fonts from elsewhere need an entry in `THIRD-PARTY.md`, their license file, and a line at the top of each adapted file. `node docs/rust-licenses.mjs --target <triple> <crate>` checks the crates in a binary.
