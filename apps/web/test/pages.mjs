import { existsSync, readFileSync } from "node:fs"
import { createPages } from "../plugins/pages.ts"
import { markdownPath } from "../src/content.ts"
import { dist } from "./browser.mjs"

export const read = (path) => readFileSync(dist + path, "utf8")
export const fileOf = (path) => path + ".html"

export const api = existsSync(dist + "/api")

// The only page that is not written in Markdown.
export const home = read("/index.html")

// Every page, with the HTML that the build made of it.
export const pages = createPages(api).pages.map((page) => {
  const html = read(fileOf(page.path))
  const sections = [...html.matchAll(/<h2 id="([^"]+)"/g)].map(([, id]) => id)
  return { ...page, html, sections, markdownPath: markdownPath(page.path) }
})
export const guides = pages.filter((page) => !page.framework)
export const docs = guides.filter((page) => !page.section)
/** The pages about the logic alone, which have a sidebar of their own. */
export const own = guides.filter((page) => page.section)
