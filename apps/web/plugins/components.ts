import { existsSync, readdirSync } from "node:fs"
import { resolve } from "node:path"
import { type Component, components, groups, installs } from "./catalog.ts"
import { componentPath, type Framework, frameworks, type Node } from "../src/content.ts"
import { read, root, site, skill } from "./files.ts"
import { highlight } from "./highlight.ts"
import { icon } from "./icon.ts"
import { inApp } from "./links.ts"
import { headingId } from "./markdown.ts"
import type { BuiltContent, PageSource } from "./pages.ts"
import { playgroundTemplates } from "./playground.ts"

// The headless source behind each control, when it isn't the binding of the same name.
// A pair names another crate, and an empty string means there is nothing to show.
const none = { rune: "", gpui: "" }
const origins: Record<string, string | [string, string] | Partial<Record<Framework, string>>> = {
  accordion: ["leno", "behavior/disclosure.rs"],
  "alert-dialog": { gpui: "panels.rs" },
  autocomplete: "combobox.rs",
  avatar: ["leno", "pattern/avatar.rs"],
  badge: none,
  board: "transfer.rs",
  button: { gpui: "choices.rs" },
  "button-group": { rune: "button.rs", gpui: "choices.rs" },
  checkbox: { gpui: "choices.rs" },
  collapsible: "disclosure.rs",
  "color-picker": "area.rs",
  "context-menu": { rune: "dropdown.rs", gpui: "menu.rs" },
  "date-input": "date_field.rs",
  "date-picker": "calendar.rs",
  dialog: { gpui: "panels.rs" },
  drawer: { gpui: "panels.rs" },
  dropdown: { gpui: "menu.rs" },
  editable: "inline_edit.rs",
  field: { rune: "label.rs", gpui: "input.rs" },
  kbd: none,
  meter: ["leno", "pattern/progress.rs"],
  "number-input": { rune: "number.rs" },
  "otp-input": { rune: "otp.rs" },
  "password-input": "input.rs",
  popover: { gpui: "panels.rs" },
  progress: ["leno", "pattern/progress.rs"],
  radio: { gpui: "choices.rs" },
  "segmented-control": { rune: "radio.rs", gpui: "choices.rs" },
  separator: { gpui: "" },
  skeleton: none,
  sortable: "reorder.rs",
  spinner: none,
  switch: { gpui: "choices.rs" },
  textarea: "input.rs",
  "token-input": { gpui: "input.rs" },
  "time-input": "date_field.rs",
  toggle: { gpui: "choices.rs" },
  "week-view": "spans.rs",
}

// The entries of DEMOS in the `lib.rs` of a preview, such as `("tree", workspace::tree)`.
function demosIn(crate: string) {
  const table = read("apps/web/" + crate + "/src/lib.rs").match(/^const DEMOS[\s\S]*?^\];/m)?.[0]
  if (!table) throw Error("No DEMOS in " + crate)
  return [...table.matchAll(/\("([\w-]+)", (?:(\w+)::)?(\w+)\)/g)].map(
    ([, slug, file, fn]) => [slug!, { file, fn: fn! }] as const,
  )
}
const demos = new Map(demosIn("preview"))
const gpuiFolder = "gpui-preview/src/"
const gpuiFiles = readdirSync(resolve(root, "apps/web", gpuiFolder))
  .filter((name) => name.endsWith(".rs") && name !== "tests.rs")
  .map((name) => gpuiFolder + name)

// Everything that is still to write, at once, so that nobody finds it one build at a time.
function gaps() {
  const gpui = new Map(demosIn("gpui-preview"))
  const reference = read(site + "reference.md").toLowerCase()
  const index = read(skill)
  const page = (path: string) => existsSync(resolve(root, site, "components", path + ".md"))
  const lines = components.flatMap(({ slug, title }) => {
    const missing = [
      !demos.has(slug) && "DEMOS in preview",
      !gpui.has(slug) && "DEMOS in gpui-preview",
      !page("rune/" + slug) && "the Rune page",
      !page("gpui/" + slug) && "the GPUI page",
      !reference.includes("\n| " + title.toLowerCase() + " |") && "reference.md",
      !index.includes("`" + slug + "`") && skill,
    ].filter(Boolean)
    return missing.length ? slug + ": " + missing.join(", ") : []
  })
  const known = new Set(components.map(({ slug }) => slug))
  const unknown = [...new Set([...demos.keys(), ...gpui.keys()])].filter((slug) => !known.has(slug))
  return [...lines, ...unknown.map((slug) => slug + ": not in catalog.toml, but in DEMOS")]
}
const unfinished = gaps()
if (unfinished.length)
  throw Error("Components that the site is missing something for:\n  " + unfinished.join("\n  "))

function demo(slug: string, framework: Framework) {
  const { file, fn } = demos.get(slug)!
  const files = framework === "gpui" ? gpuiFiles : ["preview/src/" + file + ".rs"]
  const head = "pub fn " + fn + "("
  const path = files.map((name) => "apps/web/" + name).find((name) => read(name).includes(head))
  const code = path && read(path).slice(read(path).indexOf(head)).match(/^[\s\S]*?\n}/)?.[0]
  if (!path || !code) throw Error("Missing example for " + slug)
  return { path, code: inApp(code), fn }
}

function binding(slug: string, framework: Framework, fn: string) {
  const origin = origins[slug]
  if (Array.isArray(origin)) return origin
  const file = typeof origin === "string" ? origin : origin?.[framework]
  return ["leno-" + framework, file ?? fn + ".rs"]
}

function examplesOf(slug: string, usage: string) {
  return usage.split(/^### /mu).flatMap((section, index) => {
    const label = index === 0 ? "Example" : section.split("\n")[0]!
    const code = section.match(/```rust\n([\s\S]*?)\n```/u)?.[1]
    // A later section can be text only, such as one that points to another component.
    if (!code && index === 0) throw Error("Missing example for " + slug)
    return code ? { label, code } : []
  })
}

function keyboardTable(keys: Component["keys"]) {
  const rows = keys.map(([caps, action]) => {
    const list = caps.split(" / ").map((key) => "<kbd>" + key + "</kbd>")
    return "| " + list.join(" ") + " | " + action + " |"
  })
  return ["| Key | Action |", "| --- | --- |", ...rows].join("\n")
}

export function componentPage(component: Component, framework: Framework): PageSource {
  const { slug, title, description, keys, group } = component
  const kit = "crates/leno-" + framework + "-ui/"
  const usage = read(kit + "docs/examples/" + slug + ".md").trim()
  const examples = examplesOf(slug, usage)
  const imports = examples[0]!.code.match(/^use leno_\w+::[^;]+;/gm) ?? []
  if (!imports.some((line) => line.includes("_ui::")))
    throw Error("Missing tested usage for " + slug)
  if (!read(kit + "src/examples.rs").includes("/examples/" + slug + ".md"))
    throw Error("Register the " + slug + " doctest in " + kit + "src/examples.rs")
  const [details, accessibility] = read(site + "components/" + framework + "/" + slug + ".md")
    .trim()
    .split("\n## Accessibility\n")
  if (!accessibility || !/^## API reference[\s\S]*\n## Styling\n/.test(details!))
    throw Error("Missing component documentation for " + slug)
  const { command, copies } = installs(slug, framework)
  const { path, code, fn } = demo(slug, framework)

  function preview(): BuiltContent["preview"] {
    const [crate, module] = binding(slug, framework, fn)
    const file = slug.replaceAll("-", "_") + ".rs"
    const sources = [
      { label: "ui / " + file, load: "crates/leno-cli/kits/" + framework + "/" + file },
      { label: "Preview / " + path.split("/").at(-1), load: path },
    ]
    if (module)
      sources.push({ label: crate + " / " + module, load: "crates/" + crate + "/src/" + module })
    return {
      code: highlight(code, "rust"),
      templates: playgroundTemplates(slug, framework === "gpui"),
      rustImport: imports
        .map((line) => line.replace(/\s+/g, " ").replace("{ ", "{").replace(/,? }/g, "}"))
        .map(inApp)
        .join("\n"),
      examples: examples.map(({ label }) => label),
      sources,
    }
  }
  return {
    path: componentPath(framework, slug),
    slug,
    group,
    framework,
    icon: component.icon,
    summary: title + " for " + frameworks[framework] + ". " + description,
    markdown: [
      "# " + title,
      description,
      "## Installation",
      "```sh\n" + command + "\n```",
      copies,
      "New here? [Set up your app](#installation) first.",
      "## Usage",
      usage.replace(/^### /gm, "## "),
      details!.trim(),
      "## Keyboard",
      keyboardTable(keys),
      "## Accessibility",
      accessibility.trim(),
    ].join("\n\n"),
    appendix: "\n\n## Live preview\n\n~~~rust\n" + code + "\n~~~\n",
    related: ["installation", "styling", framework === "gpui" ? "gpui-settings" : "settings"],
    content: () => ({ preview: preview() }),
  }
}

export function directoryPage(framework: Framework): PageSource {
  const link = (slug: string) => componentPath(framework, slug)
  const lines = [...groups].flatMap(([group, items]) => [
    "\n## " + group + "\n",
    ...items.map(({ title, slug, description }) => "- [" + title + "](." + link(slug) + "): " + description),
  ])
  // The page shows cards where the Markdown has lists.
  const body = [...groups].flatMap(([group, items]): Node[] => [
    ["h2", { id: headingId(group) }, group],
    [
      "cards",
      {
        items: items.map(({ title, slug, description, ...item }) => ({
          ...{ title, description, path: link(slug), icon: icon(item.icon) },
        })),
      },
    ],
  ])
  return {
    path: link("components"),
    slug: "components",
    group: "Overview",
    framework,
    icon: "book-open",
    markdown:
      "# Components\n\nStyled " + frameworks[framework] +
      " controls to copy into your app, with live previews.\n" + lines.join("\n"),
    related: [],
    content: () => ({ body }),
  }
}
