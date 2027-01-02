import { readFileSync } from "node:fs"
import { resolve } from "node:path"

export const root = resolve(import.meta.dirname, "../../..")
export const site = "apps/web/content/"
export const skill = "skills/leno/SKILL.md"

// Every file a page is made of, so that `vite dev` knows what to watch.
export const used = new Set<string>()

export function read(path: string) {
  const file = resolve(root, path)
  used.add(file)
  return readFileSync(file, "utf8")
}
