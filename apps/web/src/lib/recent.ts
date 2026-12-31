const key = "leno-recent"
const limit = 5

/** The addresses of the last visited pages, latest first. Storage can be blocked. */
export function recentPages(): string[] {
  try {
    const paths: unknown = JSON.parse(localStorage.getItem(key) ?? "[]")
    return Array.isArray(paths) ? paths.filter((path) => typeof path === "string") : []
  } catch {
    return []
  }
}

export function rememberPage(path: string) {
  try {
    const paths = [path, ...recentPages().filter((other) => other !== path)]
    // One more than the search shows, because it leaves out the current page.
    localStorage.setItem(key, JSON.stringify(paths.slice(0, limit + 1)))
  } catch {}
}
