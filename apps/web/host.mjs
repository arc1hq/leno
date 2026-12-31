// Answers a path the way the static host does: extensionless pages, trailing slashes, 404.html,
// _redirects and _headers. The local server and the browser tests share it.
import { existsSync, readFileSync, statSync } from "node:fs"
import { extname, resolve, sep } from "node:path"

const types = {
  ".css": "text/css; charset=utf-8",
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".json": "application/json",
  ".md": "text/markdown; charset=utf-8",
  ".png": "image/png",
  ".svg": "image/svg+xml",
  ".ttf": "font/ttf",
  ".txt": "text/plain; charset=utf-8",
  ".wasm": "application/wasm",
  ".woff": "font/woff",
  ".woff2": "font/woff2",
  ".xml": "application/xml",
}

function rules(root, name) {
  const file = [root, resolve(import.meta.dirname, "deploy")]
    .map((dir) => resolve(dir, name))
    .find(existsSync)
  if (!file) return []
  return readFileSync(file, "utf8")
    .split("\n")
    .filter((line) => line.trim() && !line.startsWith("#"))
}

function matcher(pattern) {
  const source = pattern
    .split(/(\*|:[A-Za-z]\w*)/)
    .map((part) => {
      if (part === "*") return "(?<splat>.*)"
      if (/^:[A-Za-z]/.test(part)) return "(?<" + part.slice(1) + ">[^/]+)"
      return part.replace(/[.+?^${}()|[\]\\]/g, "\\$&")
    })
    .join("")
  return new RegExp("^" + source + "$")
}

function readHeaders(root) {
  const blocks = []
  for (const line of rules(root, "_headers")) {
    if (/^\S/.test(line)) blocks.push({ pattern: line.trim(), lines: [] })
    else blocks.at(-1).lines.push(line.trim())
  }
  return blocks
    .sort((a, b) => (a.pattern < b.pattern ? -1 : 1))
    .map(({ pattern, lines }) => ({ match: matcher(pattern), lines }))
}

function readRedirects(root) {
  return rules(root, "_redirects").map((line) => {
    const [from, to, status = "302"] = line.trim().split(/\s+/)
    return { match: matcher(from), to, status: Number(status) }
  })
}

export function createHost(root) {
  const headers = readHeaders(root)
  const redirects = readRedirects(root)
  const file = (path) => {
    const full = resolve(root, "." + path)
    if (!full.startsWith(root + sep) || /\/_(headers|redirects)$/.test(full)) return
    return existsSync(full) && statSync(full).isFile() ? full : undefined
  }
  const page = (path) => {
    if (path.endsWith("/index") || path.endsWith("/index.html"))
      return { to: path.slice(0, path.lastIndexOf("/") + 1) }
    if (path.endsWith(".html") && file(path)) return { to: path.slice(0, -5) }
    if (path.endsWith("/")) {
      const index = file(path + "index.html")
      if (index) return { file: index }
      return file(path.slice(0, -1) + ".html") && { to: path.slice(0, -1) }
    }
    const exact = file(path) ?? file(path + ".html")
    if (exact) return { file: exact }
    return file(path + "/index.html") && { to: path + "/" }
  }

  function headersFor(path, name) {
    const result = {
      "Content-Type": types[extname(name)] ?? "application/octet-stream",
      "Cache-Control": "public, max-age=0, must-revalidate",
    }
    for (const { match, lines } of headers) {
      if (!match.test(path)) continue
      for (const line of lines) {
        if (line.startsWith("! ")) {
          delete result[line.slice(2).trim()]
          continue
        }
        const [, key, value] = line.match(/^([^:]+):\s*(.*)$/)
        // A rule replaces the default, and a second rule adds to the first.
        const added = result[key] && !["Content-Type", "Cache-Control"].includes(key)
        result[key] = added ? result[key] + ", " + value : value
      }
    }
    return result
  }

  return function respond(pathname, search = "") {
    let path
    try {
      path = decodeURIComponent(pathname)
    } catch {
      path = pathname
    }
    for (const { match, to, status } of redirects) {
      const groups = match.exec(path)?.groups
      if (!match.test(path)) continue
      const target = to.replace(/:(\w+)/g, (all, name) => groups?.[name] ?? all)
      if (status === 200) path = target
      else return { status, headers: { Location: target + search } }
      break
    }
    const found = page(path)
    if (found?.to) return { status: 307, headers: { Location: found.to + search } }
    const name = found?.file ?? file("/404.html")
    return {
      status: found ? 200 : 404,
      headers: name ? headersFor(path, name) : {},
      file: name,
    }
  }
}
