import { use } from "react"
import { notFound } from "@tanstack/react-router"
import contents from "virtual:contents"
import type Lab from "@/components/lab"
import type { Content } from "@/content"
import { findPage } from "@/lib/pages"

let lab: typeof Lab | undefined
const loaded = new Map<string, Content>()
const pending = new Map<string, Promise<Content>>()

async function loadLab() {
  lab = (await import("@/components/lab")).default
}
/** The simulated input of the guides that show no component. It comes with their content, so the page never waits for it halfway. */
export const loadedLab = () => lab

// Content is not loader data, because the router would write that into the HTML a second time.
export function loadContent(pathname: string) {
  const page = findPage(pathname)
  if (!page) return Promise.reject(notFound())
  const { path } = page
  let promise = pending.get(path)
  if (!promise) {
    promise = Promise.all([contents[path]!(), page.module && !page.demo && loadLab()]).then(([module]) => {
      loaded.set(path, module.default)
      return module.default
    })
    promise.catch(() => pending.delete(path))
    pending.set(path, promise)
  }
  return promise
}

export const loadedContent = (path: string) => loaded.get(path)

export const useContent = (path: string) => loaded.get(path) ?? use(loadContent(path))
