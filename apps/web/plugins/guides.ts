import { components, initCrates, rustVersions } from "./catalog.ts"
import { componentPath, type Framework } from "../src/content.ts"
import { read as readFile, site } from "./files.ts"
import { guidePath } from "./links.ts"
import type { PageSource } from "./pages.ts"
import { themeTemplates } from "./playground.ts"

const read = (path: string) => readFile("crates/leno/" + path)
const groups: [title: string, names: string, namespace?: string][] = [
  ["Focus and keys", "roving grid spatial typeahead focus focus_recovery"],
  ["Selection", "selection choice cell_range lasso"],
  [
    "Lists and trees",
    "collection listbox filter search async_options chips inline_edit preview tree_collection",
  ],
  ["Drag and drop", "drag hold auto_scroll reorder tree_reorder transfer"],
  ["Movement", "movement resize area spans swipe swipe_actions"],
  [
    "Popups and timing",
    "popup popup_controller layer handle hover group presence auto_close disclosure",
  ],
  ["Canvas", "viewport connect"],
  ["Composed patterns", "", "pattern"],
  ["Utilities", "", "util"],
]
const behaviors = groups.flatMap(([group, names]) =>
  names.split(" ").filter(Boolean).map((module) => {
    const file = module === "roving" ? "roving-focus" : module.replaceAll("_", "-")
    const slug = ["roving", "selection", "popup"].includes(module) ? file : "behaviors/" + file
    const path = "docs/" + file + ".md"
    if (!read("src/behavior/" + module + ".rs").includes('include_str!("../../' + path + '")'))
      throw Error("Missing Rust guide for " + module)
    return { slug, group, module, markdown: read(path) }
  }),
)

function behaviorIndex() {
  const lines = [
    "# All behaviors",
    "",
    behaviors.length + " renderer-independent behaviors with Rust examples and API references.",
  ]
  for (const [group, items] of Map.groupBy(behaviors, (item) => item.group)) {
    lines.push("", "## " + group, "", "| Behavior | Function |", "| --- | --- |")
    for (const { slug, markdown } of items) {
      const [title, lead] = markdown.split("\n\n") as [string, string]
      const summary = lead.split(/\.\s/)[0]!.replace(/\.$/, "").replaceAll("|", "\\|")
      lines.push("| [" + title.slice(2) + "](#" + slug + ") | " + summary + ". |")
    }
  }
  return lines.join("\n")
}

function installationGuide() {
  return readFile(site + "installation.md")
    .replace("{{rust}}", rustVersions.rune)
    .replace("{{gpuiRust}}", rustVersions.gpui)
    .replace("{{dependencies}}", initCrates("rune"))
    .replace("{{gpuiDependencies}}", initCrates("gpui"))
}

function settingsGuide(example: string) {
  const file = (path: string) => readFile("examples/" + example + "/" + path).trim()
  const gpui = example === "gpui-settings"
  const source = file("src/main.rs")
  const tests = file("src/tests.rs")
  const view = source.indexOf(gpui ? "impl Render for Settings" : "fn view(")
  const main = source.indexOf("fn main()")
  const marker = gpui ? "#[gpui::test]" : "#[test]"
  const devDependencies = file("Cargo.toml").match(/^\[dev-dependencies\][\s\S]*?(?=\n\[)/m)?.[0]
  if (view < 0 || main < view || !tests.includes(marker) || (gpui && !devDependencies))
    throw Error("Check " + example + " recipe")
  const parts: Record<string, string | undefined> = {
    model: source.slice(0, view),
    view: source.slice(view, main),
    main: source.slice(main),
    test: tests.split(marker, 2).join(marker),
    devDependencies,
  }
  return readFile(site + example + ".md").replace(/{{(\w+)}}/g, (_, key) => parts[key]!.trim())
}

function stylingGuide(rune: string, gpui: string) {
  const theme = gpui.split("\n## Theme\n")[1]?.match(/```rust\n[\s\S]*?\n```/)?.[0]
  const surfaces = rune.indexOf("## Surfaces")
  if (!theme || surfaces < 0) throw Error("Check theme examples")
  return readFile(site + "styling.md").replace("{{gpui}}", theme) + "\n" + rune.slice(surfaces)
}

// Without the API docs, rows of the component table point at each component's own page.
function withoutApi(markdown: string) {
  return markdown.replace(
    /^\| ([^|]+) \| ([^|]+) \| ([^|]+) \|$/gm,
    (row, name: string, rune: string, gpui: string) => {
      const component = components.find(({ title }) => title.toLowerCase() === name.toLowerCase())
      if (!component) return row
      const linked = (cell: string, framework: Framework) =>
        cell.replaceAll(
          /\]\([^)]+\)/g,
          "](." + componentPath(framework, component.slug) + "#api-reference)",
        )
      return "| " + [name, linked(rune, "rune"), linked(gpui, "gpui")].join(" | ") + " |"
    },
  )
}

function reference(api: boolean) {
  const sections = groups.map(([title, names, namespace = "behavior"]) => {
    const modules = [...read("src/" + namespace + ".rs").matchAll(/^pub mod (\w+);/gm)].map(
      (match) => match[1]!,
    )
    const links = (names ? names.split(" ") : modules).map((name) => {
      if (api) return "[`" + name + "`](./api/leno/" + namespace + "/" + name + "/index.html)"
      const guide = namespace === "behavior" && behaviors.find(({ module }) => module === name)
      return guide ? "[`" + name + "`](#" + guide.slug + ")" : "`" + name + "`"
    })
    const known = new Set(behaviors.map(({ module }) => module))
    if (namespace === "behavior" && modules.length !== known.size)
      throw Error("Unlisted behaviors: " + modules.filter((name) => !known.has(name)))
    return "## " + title + "\n\n" + links.join(" · ")
  })
  const text = readFile(site + "reference.md").replace(
    "{{summary}}",
    api
      ? "Rustdoc for the Leno crates, generated from the same source as the component examples."
      : "Every component, behavior and pattern by its name in Rust.",
  )
  return (api ? text : withoutApi(text)) + "\n" + sections.join("\n\n")
}

const related: Record<string, string[]> = {
  "getting-started": ["installation", "architecture", "settings", "reference"],
  installation: ["settings", "gpui-settings", "first-behavior"],
  "first-behavior": ["host", "compose", "all-behaviors"],
  architecture: ["host", "compose", "styling"],
  "gpui-ui": ["gpui-settings", "styling", "gpui/components", "reference"],
  "gpui-settings": ["gpui/input", "gpui/switch", "gpui/alert-dialog"],
  "rune-ui": ["settings", "styling", "rune/components", "reference"],
  settings: ["rune/input", "rune/switch", "rune/alert-dialog"],
  styling: ["rune/button", "rune/input", "rune/dialog"],
  host: ["compose", "roving-focus"],
  compose: ["popup", "roving-focus", "selection"],
  popup: ["rune/popover", "rune/dropdown", "rune/dialog"],
  "roving-focus": ["rune/button-group", "rune/tabs", "selection"],
  selection: ["rune/checkbox", "rune/select", "behaviors/listbox"],
}

export function guidePages(api: boolean): PageSource[] {
  const rune = (path: string) => readFile("crates/leno-rune-ui/" + path)
  const gpui = (path: string) => readFile("crates/leno-gpui-ui/" + path)
  const start = { group: "Getting started" }
  const core = { group: "Core SDK" }
  const guides: { slug: string; group: string; markdown: string; module?: string }[] = [
    { ...start, slug: "getting-started", markdown: readFile(site + "introduction.md") },
    { ...start, slug: "installation", markdown: installationGuide() },
    {
      ...start,
      slug: "architecture",
      markdown: rune("docs/architecture.md") + "\n" + gpui("docs/architecture.md"),
    },
    { ...start, slug: "styling", markdown: stylingGuide(rune("docs/styling.md"), gpui("README.md")) },
    { slug: "rune-ui", group: "Rune", markdown: rune("README.md") },
    { slug: "settings", group: "Rune", markdown: settingsGuide("settings") },
    { slug: "gpui-ui", group: "GPUI", markdown: gpui("README.md") },
    { slug: "gpui-settings", group: "GPUI", markdown: settingsGuide("gpui-settings") },
    { ...core, slug: "first-behavior", markdown: read("docs/getting-started.md") },
    { ...core, slug: "host", markdown: read("docs/host.md") },
    { ...core, slug: "compose", markdown: read("docs/compose.md") },
    { ...core, slug: "reference", markdown: reference(api) },
    { ...core, slug: "all-behaviors", markdown: behaviorIndex() },
    ...behaviors,
  ]
  return guides.map((guide) => {
    const neighbors = guides.filter(({ group, module, slug }) =>
      Boolean(module && group === guide.group && slug !== guide.slug),
    )
    return {
      ...guide,
      path: guidePath(guide.slug),
      icon: guide.module ? "cube" : "book-open",
      related:
        related[guide.slug] ??
        (guide.module ? neighbors.slice(0, 3).map(({ slug }) => slug) : []),
      content: guide.slug === "styling" ? () => ({ theme: themeTemplates() }) : undefined,
    }
  })
}
