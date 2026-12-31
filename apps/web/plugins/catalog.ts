// The component list and what each one brings, from the files that `cargo registry build` writes.
import type { Framework } from "../src/content.ts"
import { read } from "./files.ts"

interface Crate {
  name: string
  features?: string[]
  default_features?: boolean
  version?: string
  git?: string
  tag?: string
  rev?: string
  branch?: string
}
interface Item {
  name: string
  kind: string
  file: string
  needs?: string[]
  example?: string[]
  crates?: Crate[]
}
interface Catalog {
  components: {
    name: string
    title: string
    category: string
    icon: string
    description: string
    keys: [string, string][]
  }[]
}

const json = (name: string) => JSON.parse(read("crates/leno-cli/kits/" + name + ".json"))
const kits: Record<Framework, { rust: string; items: Item[] }> = {
  rune: json("rune"),
  gpui: json("gpui"),
}
const version = read("Cargo.toml").match(
  /^\[workspace\.package\][\s\S]*?^version = "([^"]+)"/m,
)![1]!

export const rustVersions = { rune: kits.rune.rust, gpui: kits.gpui.rust }

export const components = (json("catalog") as Catalog).components.map(
  ({ name, category, ...item }) => ({ ...item, slug: name, group: category }),
)
export type Component = (typeof components)[number]
export const groups = Map.groupBy(components, (item) => item.group)

const list = (names: string[]) =>
  new Intl.ListFormat("en-GB").format(names.map((name) => "`" + name + "`"))

export function installs(slug: string, framework: Framework) {
  const items = new Map(kits[framework].items.map((item) => [item.name, item]))
  const item = items.get(slug)!
  const needed = new Set<string>()
  const visit = (name: string) => {
    for (const need of items.get(name)!.needs ?? []) {
      if (needed.has(need) || need === slug) continue
      needed.add(need)
      visit(need)
    }
  }
  visit(slug)
  const extra = (item.example ?? []).filter((name) => !needed.has(name))
  const files = [...needed]
    .map((name) => items.get(name)!)
    .filter(({ kind }) => kind !== "base")
    .map(({ file }) => file)
    .sort()
  let copies = "This copies `" + item.file + "` into `src/ui/`"
  if (files.length)
    copies += ", with " + list(files) + " unless you already have " + (files[1] ? "them" : "it")
  if (extra.length)
    copies += ". The first example below also uses " + list(extra) + ", so the command adds that too"
  return { command: ["leno add", slug, ...extra].join(" "), copies: copies + "." }
}

// What `leno init` writes under [dependencies] in a new app.
export function initCrates(framework: Framework) {
  const crates = new Map<string, Crate>()
  for (const item of kits[framework].items) {
    if (item.kind !== "base") continue
    for (const crate of item.crates ?? []) {
      const known = crates.get(crate.name)
      const features = [...new Set([...(known?.features ?? []), ...(crate.features ?? [])])]
      crates.set(crate.name, { ...known, ...crate, features })
    }
  }
  const lines = [...crates.values()]
    .sort((a, b) => (a.name < b.name ? -1 : 1))
    .map(({ name, features, default_features, ...source }) => {
      const parts = (["version", "git", "tag", "rev", "branch"] as const)
        .filter((key) => source[key])
        .map((key) => key + ' = "' + source[key]!.replace("{version}", version) + '"')
      if (default_features === false) parts.push("default-features = false")
      if (features?.length) parts.push('features = ["' + features.join('", "') + '"]')
      return name + " = { " + parts.join(", ") + " }"
    })
  return ["[dependencies]", ...lines].join("\n")
}
