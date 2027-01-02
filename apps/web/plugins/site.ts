import { createHash } from "node:crypto"
import { readFile, readdir, rm, writeFile } from "node:fs/promises"
import { resolve } from "node:path"
import type { Plugin } from "vite"
import { markdownPath, skillsPath } from "../src/content.ts"
import { read, root, skill, used } from "./files.ts"
import { highlight } from "./highlight.ts"
import { inApp } from "./links.ts"
import { createPages } from "./pages.ts"

const modules = "apps/web/node_modules/"
const licenses = {
  "third-party.md": "THIRD-PARTY.md",
  "ui-sdk-license.txt": "crates/leno/LICENSE-ui-sdk",
  "geist-license.txt": modules + "@fontsource-variable/geist/LICENSE",
  "geist-mono-license.txt": modules + "@fontsource-variable/geist-mono/LICENSE",
  "core-license.txt": modules + "@phosphor-icons/core/LICENSE",
  "highlights-license.txt": modules + "@pierre/highlights/LICENSE.md",
  "highlights-notice.txt": modules + "@pierre/highlights/NOTICE.md",
}

const mine = /^\0?virtual:(pages$|contents$|search$|page\/|code\/)/
const json = (value: unknown) => "export default " + JSON.stringify(value)

// https://github.com/cloudflare/agent-skills-discovery-rfc
function skillFiles() {
  const source = read(skill)
  const [, name, description] = source.match(/^---\nname: (.+)\ndescription: (.+)\n---\n/) ?? []
  if (!name || !description) throw Error("Check the top of " + skill)
  const url = skillsPath + name + "/SKILL.md"
  const digest = "sha256:" + createHash("sha256").update(source).digest("hex")
  const index = {
    $schema: "https://schemas.agentskills.io/discovery/0.2.0/schema.json",
    skills: [{ name, type: "skill-md", description, url, digest }],
  }
  return [[url, source], [skillsPath + "index.json", JSON.stringify(index, null, 2) + "\n"]] as const
}

/**
 * The pages as modules, and the plain files made from them:
 * - `virtual:pages` lists all pages, and `virtual:contents` loads the content of one by its path
 * - `virtual:search` is the search index
 * - `virtual:code/<path>` is a highlighted source file
 */
export function site(api: boolean): Plugin {
  let site = createPages(api)

  function load(id: string) {
    if (id === "pages") return json(site.manifest)
    if (id === "search") return json(site.search())
    if (id === "contents") {
      const imports = site.pages.map(({ path }) => {
        return JSON.stringify(path) + ': () => import("virtual:page' + path + '")'
      })
      return "export default {" + imports.join(",\n") + "}"
    }
    if (id.startsWith("code/")) return json(highlight(inApp(read(id.slice(5))), "rust"))
    const content = json(site.content(id.slice(4)))
    return content.replace(/"load":"([^"]+)"/g, '"load":() => import("virtual:code/$1")')
  }

  function files() {
    return new Map([
      ...site.pages.map((page) => [markdownPath(page.path), page.exported] as const),
      ["/llms.txt", site.llms()],
      ...skillFiles(),
      ...Object.entries(licenses).map(([name, path]) => ["/" + name, read(path)] as const),
    ])
  }

  return {
    name: "leno:site",
    resolveId(id) {
      if (mine.test(id)) return "\0" + id
    },
    load(id) {
      if (mine.test(id)) return load(id.slice(9))
    },
    configureServer(server) {
      server.middlewares.use((request, response, next) => {
        const file = files().get(request.url ?? "")
        if (file === undefined) return next()
        response.setHeader("Content-Type", "text/plain; charset=utf-8")
        response.end(file)
      })
      server.watcher.add([...used])
      server.watcher.on("change", (file) => {
        if (!used.has(file)) return
        site = createPages(api)
        for (const { moduleGraph, hot } of Object.values(server.environments)) {
          for (const [id, module] of moduleGraph.idToModuleMap)
            if (mine.test(id)) moduleGraph.invalidateModule(module)
          hot.send({ type: "full-reload" })
        }
      })
    },
    generateBundle() {
      if (this.environment.name !== "client") return
      for (const [path, source] of files())
        this.emitFile({ type: "asset", fileName: path.slice(1), source })
    },
  }
}

/**
 * Lets each page run only its own inline scripts, by their hashes. The header of the host allows
 * inline scripts, because it is the same for all pages, and a browser obeys both.
 */
export function pagePolicy(): Plugin {
  return {
    name: "leno:page-policy",
    apply: "build",
    enforce: "post",
    buildApp: {
      order: "post",
      async handler(builder) {
        const dist = resolve(root, "apps/web", builder.environments.client!.config.build.outDir)
        // A list of the pages that nobody asks for. The sitemap has them too.
        await rm(resolve(dist, "pages.json"), { force: true })
        const files = await readdir(dist, { recursive: true })
        await Promise.all(
          files.filter((file) => file.endsWith(".html")).map(async (name) => {
            const file = resolve(dist, name)
            const html = await readFile(file, "utf8")
            const hashes = [...html.matchAll(/<script(?![^>]* src=)[^>]*>([\s\S]*?)<\/script>/g)].map(
              ([, script]) => " 'sha256-" + createHash("sha256").update(script!).digest("base64") + "'",
            )
            const policy = "script-src 'self' 'wasm-unsafe-eval'" + [...new Set(hashes)].join("")
            const meta = '<meta http-equiv="Content-Security-Policy" content="' + policy + '"/>'
            await writeFile(file, html.replace("<head>", "<head>" + meta))
          }),
        )
      },
    },
  }
}
