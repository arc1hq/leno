import { useMatches } from "@tanstack/react-router"
import pages from "virtual:pages"
import type { Page } from "@/content"

const known = new Map(pages.map((page) => [page.path, page]))

export const hasPreview = (page: Page) =>
  page.framework ? page.slug !== "components" : page.slug === "styling" || Boolean(page.demo)

/** The pages of the same sidebar. */
export const siblings = (page?: Page) => 
  pages.filter((item) => item.framework === page?.framework && item.section === page?.section)

export function findPage(pathname: string) {
  return known.get(pathname.replace(/(.)\/$/, "$1"))
}

/** The page on screen, which stays until the next one has loaded. */
export function useCurrentPage() {
  return findPage(useMatches({ select: (matches) => matches.at(-1)!.pathname }))
}
