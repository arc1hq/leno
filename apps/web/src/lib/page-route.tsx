import type { AnyRouteMatch } from "@tanstack/react-router"
import type { ComponentProps } from "react"
import { Article } from "@/components/article"
import { componentPath, frameworks, markdownPath, origin, type Page, socialPath } from "@/content"
import { loadContent, loadedContent } from "@/lib/content"
import { findPage } from "@/lib/pages"

/** What search engines and chat apps read. */
export function pageMeta(path: string, title: string, summary: string, alt = "Leno Docs. The o is a four-petal flower.") {
  const url = origin + path
  const image = origin + socialPath(path)
  return {
    meta: [
      { title },
      { name: "description", content: summary },
      { property: "og:type", content: "website" },
      { property: "og:site_name", content: "Leno" },
      { property: "og:title", content: title },
      { property: "og:description", content: summary },
      { property: "og:url", content: url },
      { property: "og:image", content: image },
      { property: "og:image:width", content: "1200" },
      { property: "og:image:height", content: "630" },
      { property: "og:image:alt", content: alt },
      { name: "twitter:card", content: "summary_large_image" },
      { name: "twitter:title", content: title },
      { name: "twitter:description", content: summary },
      { name: "twitter:image", content: image },
      { name: "twitter:image:width", content: "1200" },
      { name: "twitter:image:height", content: "630" },
      { name: "twitter:image:alt", content: alt },
    ],
    links: [{ rel: "canonical", href: url }],
  }
}

/** Facts for search engines, from schema.org. The router knows this entry, and its types do not. */
export const structuredData = (facts: object) =>
  ({ "script:ld+json": { "@context": "https://schema.org", ...facts } }) as ComponentProps<"meta">

/** Shows search engines which list a page is in. */
function breadcrumbs({ path, title, framework }: Page) {
  const parent = framework
    ? { name: frameworks[framework] + " components", path: componentPath(framework, "components") }
    : { name: "Docs", path: "/docs" }
  if (path === parent.path) return []
  const itemListElement = [parent, { name: title, path }].map(({ name, path }, index) => ({
    ...{ "@type": "ListItem", position: index + 1, name, item: origin + path },
  }))
  return [structuredData({ "@type": "BreadcrumbList", itemListElement })]
}

/** What the written pages share: they load their content and show it in the layout of the site. */
export const pageRoute = {
  component: Article,
  async loader({ location, preload }: { location: { pathname: string; href: string }; preload: boolean }) {
    try {
      await loadContent(location.pathname)
    } catch (error) {
      // After a deployment, the file may be gone. The server has the page with today's files.
      if (preload || !(error instanceof TypeError)) throw error
      window.location.assign(location.href)
      await new Promise(() => {})
    }
  },
  head({ match }: { match: Pick<AnyRouteMatch, "pathname"> }) {
    const page = findPage(match.pathname)
    const content = page && loadedContent(page.path)
    if (!content) return {}
    const place = page.framework ? " for " + frameworks[page.framework] : ""
    const { meta, links } = pageMeta(page.path, page.title + place + " · Leno", content.summary)
    const markdown = { rel: "alternate", type: "text/markdown", href: markdownPath(page.path) }
    return { meta: [...meta, ...breadcrumbs(page)], links: [...links, markdown] }
  },
}
