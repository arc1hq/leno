import { use } from "react"
import { notFound } from "@tanstack/react-router"
import contents from "virtual:contents"
import type { Content } from "@/content"
import { findPage } from "@/lib/pages"

const loaded = new Map<string, Content>()
const pending = new Map<string, Promise<Content>>()

// Content is not loader data, because the router would write that into the HTML a second time.
export function loadContent(pathname: string) {
  const path = findPage(pathname)?.path
  if (!path) return Promise.reject(notFound())
  let promise = pending.get(path)
  if (!promise) {
    promise = contents[path]!().then((module) => {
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
