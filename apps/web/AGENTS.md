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
- After a visual change to a component, run `npm run posters` and build again: posters are the pictures shown while a preview loads.
- Clippy for the previews: `cargo clippy --locked -p leno-preview -p leno-gpui-preview -p leno-guides --target wasm32-unknown-unknown -- -D warnings`.

## Add a component page

1. Add it to both kits and `catalog.toml`, then run `cargo registry build`.
2. Add a view to `preview/src` and `gpui-preview/src`, and register it in `DEMOS`.
3. Add an example to `docs/examples` of `leno-rune-ui` and `leno-gpui-ui`, and register it in their `src/examples.rs`.
4. Write `content/components/{rune,gpui}/<name>.md` with API reference, Styling and Accessibility. Link both in `content/reference.md`.
5. Register it in `test/browser.mjs`, add interaction tests and refresh the posters.

## Add a behavior guide

Write it in `crates/leno/docs`, include it from its module, add it to a group in `plugins/guides.ts`, and give it an example in `guides/src/exercise`. Link other guides as `#name` and rustdoc as `./api/…`.

## Traps

- `src/components/ui`, `src/theme` and `src/styles` come from Arene. Add more with `npx shadcn@latest add @arene/<name>`.
- Page content stays out of the route's loader data, which would write it into the HTML twice.
- Rune takes browser input at the previous frame's time. Previews with springs queue changes until the next `poll`.
- The page hides the focus and blur that Rune's canvas and text editor trade, because they can panic the renderer. The GPUI frame sends a last pointer move on exit. Test whether both are still needed when a renderer is updated.
- The host refuses files over 25 MiB. The build stops at 23.
- `LENO_API=1 npm run build`, then `npm run api`, adds rustdoc with full source. Publish that only when the repo is public.
