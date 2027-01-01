export function guidePath(slug: string) {
  return slug === "getting-started" ? "/docs" : "/docs/" + slug
}

// Markdown writes `#guide`, `#guide/section`, `./components/…` and `./api/…`.
function resolve(target: string) {
  if (target.startsWith("./api/"))
    return target.slice(1).replace(/index\.html(?=#|$)/, "").replace(/\.html(?=#|$)/, "")
  if (target.startsWith("./")) return target.slice(1)
  if (!target.startsWith("#")) return target
  const parts = target.slice(1).split("/")
  const slug = parts.splice(0, /^(behaviors|patterns|utilities)$/.test(parts[0]!) ? 2 : 1).join("/")
  const gpui = slug === "styling" && parts[0] === "gpui"
  if (gpui) parts.shift()
  return guidePath(slug) + (gpui ? "?framework=gpui" : "") + (parts[0] ? "#" + parts[0] : "")
}

// The kits are crates here and a `ui` module in the reader's app.
export const inApp = (code: string) => code.replaceAll(/\bleno_(?:rune|gpui)_ui::/g, "crate::ui::")

const link = /\[((?:[^[\]]|\[[^\]]*\])*)\]\(([^)\s]+)\)/g
const onlyApi = /^(?:\[[^\]]*\]\(\.\/api\/[^)]*\)(?: · )?)+$\n*/gm

// Without the API docs, their links become plain text and lines that held nothing else go away.
export function resolveLinks(markdown: string, api: boolean) {
  return inApp(markdown)
    .split(/(^(?:```|~~~)[\s\S]*?^(?:```|~~~)$)/m)
    .map((part, index) => {
      if (index % 2) return part
      return (api ? part : part.replace(onlyApi, "")).replace(link, (_, text, target) =>
        !api && target.startsWith("./api/") ? text : "[" + text + "](" + resolve(target) + ")",
      )
    })
    .join("")
}
