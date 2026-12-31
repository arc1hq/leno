import { createRouter } from "@tanstack/react-router"
import { NotFound } from "@/components/not-found"
import { loadContent } from "@/lib/content"
import { routeTree } from "./routeTree.gen"

// Data Saver and very slow connections only load what the reader opens.
function thrifty() {
  const connection = (globalThis.navigator as { connection?: { saveData?: boolean; effectiveType?: string } })
    ?.connection
  return Boolean(connection?.saveData || connection?.effectiveType?.includes("2g"))
}

export function getRouter() {
  return createRouter({
    routeTree,
    scrollRestoration: true,
    defaultPreload: thrifty() ? false : "viewport",
    defaultPreloadStaleTime: 0,
    defaultNotFoundComponent: NotFound,
    // React takes over the finished HTML, so it needs the content of the page first.
    async hydrate() {
      await loadContent(window.location.pathname).catch(() => {})
    },
  })
}

declare module "@tanstack/react-router" {
  interface Register {
    router: ReturnType<typeof getRouter>
  }
}
