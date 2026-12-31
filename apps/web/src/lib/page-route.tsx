import type { AnyRouteMatch } from "@tanstack/react-router"
import { Article } from "@/components/article"
import { frameworks, markdownPath, origin, socialPath } from "@/content"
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
    return { meta, links: [...links, markdown] }
  },
}
