# The site

React, TanStack Start, Vite and StyleX. The build writes every page as finished HTML to `dist/client`. No server code runs. Previews are WebAssembly: Rune on a canvas, GPUI in an iframe.

## Run it

Needs Node 22.18 and `cargo install wasm-bindgen-cli --locked --version 0.2.131`, the version in the workspace lockfile.

```sh
npm ci
npm run previews    # once, and after changes to preview or guide Rust code
npm run dev         # localhost:5173
npm run build && npm run typecheck && npm test
npm run screenshots
```

- Tests use the built site, so build first.
- `UPDATE_SCREENSHOTS=1 npm run screenshots` accepts new reference images. Look at `target/web-screenshots` before that.
- After a visual change to a component, run `npm run posters` and build again: posters are the pictures shown while a preview loads. `POSTERS=button,drawer` and `SCREENSHOTS=button,drawer` limit a run to these components.
- Clippy for the previews: `cargo clippy --locked -p leno-preview -p leno-gpui-preview -p leno-guides --target wasm32-unknown-unknown -- -D warnings`.

## Add a component page

The build lists everything that is missing for each component in `catalog.toml`.

1. Add it to both kits and `catalog.toml`, then run `cargo registry build`. Add an example to `docs/examples` of `leno-rune-ui` and `leno-gpui-ui`, and register it in their `src/examples.rs`.
2. Add a view to any file in `preview/src` and `gpui-preview/src`, and its name to `DEMOS` in both `lib.rs`. Share sample data in `samples.rs`. A demo that needs more height goes in `tall` in `src/components/playground.tsx`.
3. Write `content/components/{rune,gpui}/<name>.md` with API reference, Styling and Accessibility. Link both in `content/reference.md`, and name the component in `skills/leno/SKILL.md`.
4. Name one of its controls in `test/browser.mjs`, and add interaction tests.
5. Run `npm run previews`, build, run `npm run posters`, and build again.

## Add a guide

Write it in `crates/leno/docs`, and include it from its module. Patterns and utilities are then listed by themselves. Add a behavior to a group in `plugins/guides.ts`.

If a component uses the module, add it to `plugins/finished.ts`. The guide then links to that component. With a `hint` it also shows the component, so try the hint in the preview first. Without a `hint`, give it simulated input in `guides/src/exercise`. If no component uses it, say when to reach for it in a paragraph below the lead. The build stops when both are missing.

Link other guides as `#name` and rustdoc as `./api/…`, or with a path such as `crate::behavior::spans`.

## Traps

- `src/components/ui`, `src/theme` and `src/styles` come from Arene. Add more with `npx shadcn@latest add @arene/<name>`.
- Page content stays out of the route's loader data, which would write it into the HTML twice.
- Rune takes browser input at the previous frame's time. Previews with springs queue changes until the next `poll`.
- The page hides the focus and blur that Rune's canvas and text editor trade, because they can panic the renderer. The GPUI frame sends a last pointer move on exit. Test whether both are still needed when a renderer is updated.
- The host refuses files over 25 MiB. The build stops at 23. Most of a preview file is its renderer: a component adds about 50 kB. Running `wasm-opt` as well makes the download larger.
- `LENO_API=1 npm run build`, then `npm run api`, adds rustdoc with full source.
