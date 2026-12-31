import { resolve } from "node:path"
import stylex from "@stylexjs/unplugin/vite"
import { tanstackStart } from "@tanstack/react-start/plugin/vite"
import react from "@vitejs/plugin-react"
import { defineConfig } from "vite"
import { createPages } from "./plugins/pages.ts"
import { runtimes } from "./plugins/runtimes.ts"
import { pagePolicy, site } from "./plugins/site.ts"
import { origin } from "./src/content.ts"

const rootDir = import.meta.dirname
// The Rust API docs hold the source, so only a public site may link to them.
const api = process.env.LENO_API === "1"

export default defineConfig({
  resolve: { tsconfigPaths: true },
  build: {
    cssTarget: ["chrome123", "edge123", "firefox120", "safari17.5"],
    // Highlighted source files are large, and small once they are compressed.
    chunkSizeWarningLimit: 1000,
  },
  environments: { client: { build: { license: { fileName: "page-actions-licenses.txt" } } } },
  worker: { format: "es", plugins: () => [runtimes()] },
  plugins: [
    stylex({
      unstable_moduleResolution: { type: "commonJS", rootDir },
      aliases: { "@/*": [resolve(rootDir, "src/*")] },
      useCSSLayers: { before: ["arene", "base"] },
    }),
    site(api),
    runtimes(),
    tanstackStart({
      prerender: {
        enabled: true,
        crawlLinks: false,
        autoStaticPathsDiscovery: false,
        // `docs/host.html` and not `docs/host/index.html`, so that no address ends in a slash.
        autoSubfolderIndex: false,
      },
      pages: [
        { path: "/" },
        ...createPages(api).manifest.map(({ path }) => ({ path })),
        {
          path: "/404",
          sitemap: { exclude: true },
        },
      ],
      sitemap: { enabled: true, host: origin },
    }),
    pagePolicy(),
    react(),
  ],
})
