import { type Content, markdownPath, origin, type Page, type Preview, type SearchIndex } from "../src/content.ts"
import { components } from "./catalog.ts"
import { componentPage, directoryPage } from "./components.ts"
import { guidePages } from "./guides.ts"
import { icon } from "./icon.ts"
import { parseMarkdown } from "./markdown.ts"
import { resolveLinks } from "./links.ts"

/** The page as it is written, before anything is highlighted. */
export interface PageSource extends Omit<Page, "title"> {
  icon: string
  markdown: string
  /** Only in the Markdown copy. */
  appendix?: string
  /** For search engines, when the lead paragraph alone would repeat on another page. */
  summary?: string
  /** Slugs, with the framework in front of those of components. */
  related: string[]
  content?: () => Partial<BuiltContent>
  /** Pages about the logic alone. Searches show finished components before them. */
  section?: "own"
  /** The module of `leno` that `module` is in. */
  namespace?: string
}

/** `load` is the path of a source file here, and a function in the browser. */
export type BuiltContent = Omit<Content, "preview"> & {
  preview?: Omit<Preview, "sources"> & { sources: { label: string; load: string }[] }
}

export function createPages(api: boolean) {
  const guides = guidePages(api)
  const catalog = (framework: "rune" | "gpui") => [
    directoryPage(framework),
    ...components.map((component) => componentPage(component, framework)),
  ]
  const lists = {
    guides: guides.filter(({ section }) => !section),
    own: guides.filter(({ section }) => section),
    rune: catalog("rune"),
    gpui: catalog("gpui"),
  }
  const pages = Object.values(lists)
    .flat()
    .map(({ appendix = "", ...page }) => {
      const markdown = resolveLinks(page.markdown, api)
      const title = markdown.match(/^# (.+)/)![1]!.replaceAll("`", "")
      return { ...page, title, markdown, exported: markdown + appendix }
    })

  function relatedTo({ related, module, namespace, framework }: PageSource): Content["related"] {
    const links = related.map((name) => {
      const page = pages.find((item) => [item.framework, item.slug].filter(Boolean).join("/") === name)
      if (!page) throw Error("No page called " + name)
      const query = name === "styling" && framework === "gpui" ? "?framework=gpui" : ""
      return { path: page.path + query, title: page.title, icon: icon(page.icon) }
    })
    if (module && api) {
      const path = "/api/leno/" + namespace + "/" + module.replaceAll("::", "/") + "/"
      links.unshift({ path, title: "Rust API", icon: icon("book-open") })
    }
    return links
  }

  function content(path: string): BuiltContent {
    const page = pages.find((item) => item.path === path)!
    const parsed = parseMarkdown(page.markdown)
    const summary = page.summary ?? parsed.summary
    // The site shows the first paragraph of a guide to a module above its example.
    const note = page.module ? parsed.body.shift() : undefined
    return { ...parsed, summary, note, related: relatedTo(page), ...page.content?.() }
  }

  function search(): SearchIndex & { icons: Record<string, string> } {
    const entries = (list: PageSource[]) =>
      list.map(({ path, slug, module, namespace, group, icon }) => {
        const { title, markdown } = pages.find((page) => page.path === path)!
        const { summary: detail, sections } = parseMarkdown(markdown)
        const keywords = [slug, module, namespace, module && "behavior"].filter(Boolean).join(" ")
        return { title, detail, group, path, icon, keywords, sections }
      })
    return {
      guides: entries(lists.guides),
      own: entries(lists.own),
      rune: entries(lists.rune),
      gpui: entries(lists.gpui),
      icons: Object.fromEntries(pages.map((page) => [page.icon, icon(page.icon)])),
    }
  }

  function llms() {
    const section = (title: string, test: (page: PageSource) => unknown) => [
      "\n## " + title + "\n",
      ...pages.filter((page) => page.slug !== "components" && test(page)).map((page) => {
        const { summary } = parseMarkdown(page.markdown)
        return "- [" + page.title + "](" + origin + markdownPath(page.path) + "): " + summary
      }),
    ]
    return [
      "# Leno\n",
      "> " + parseMarkdown(pages[0]!.markdown).summary + "\n",
      "Install the command with `cargo install leno-cli`. Run `leno init` in an app, then `leno add <name>` for each component.",
      ...section("Guides", (page) => !page.framework && !page.section),
      ...section("Rune components", (page) => page.framework === "rune"),
      ...section("GPUI components", (page) => page.framework === "gpui"),
      ...section("Build your own", (page) => page.section),
      "",
    ].join("\n")
  }

  const manifest: Page[] = pages.map(
    ({ path, slug, title, group, framework, module, demo }) => ({
      ...{ path, slug, title, group, framework, module, demo },
    }),
  )
  return { pages, manifest, content, search, llms }
}
