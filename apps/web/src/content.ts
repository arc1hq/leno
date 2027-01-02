// What the build and the pages agree on. The build makes the content in plugins/pages.ts.
export const origin = "https://leno.rs"
export const repository = "https://github.com/arc1hq/leno"
export const frameworks = { rune: "Rune", gpui: "GPUI" }
export type Framework = keyof typeof frameworks

export const componentPath = (framework: Framework, slug: string) =>
  "/components/" + framework + (slug === "components" ? "" : "/" + slug)

/** Where the Markdown copy of a page is. */
export const markdownPath = (path: string) => path + ".md"

/** Where coding agents look for the skills of a site. */
export const skillsPath = "/.well-known/agent-skills/"

/** The image that chat apps and social networks show for a page. */
export const socialPath = (path: string) =>
  path === "/" ? "/social.png" : path === "/404" ? "/404.png" : "/docs.png"

/** Text, or an element with its tag, props and children. */
export type Node = string | [tag: string, props: Record<string, unknown> | null, ...Node[]]

/** Known to every page: enough for the sidebar, the header and links. */
export interface Page {
  path: string
  slug: string
  title: string
  group: string
  framework?: Framework
  /** The Rust module of a behavior. */
  module?: string
  /** The component that shows the module at work, and what to try with it. */
  demo?: { slug: string; hint: string }
}

export interface Section {
  id: string
  label: string
}

/** Loaded with a page, one file each. Code is highlighted HTML and icons are the inside of an SVG. */
export interface Content {
  description: Node[]
  summary: string
  /** Who needs the page, above its example. */
  note?: Node
  body: Node[]
  sections: Section[]
  related: { path: string; title: string; icon: string }[]
  preview?: Preview
  /** The Rust behind the theme settings of the styling page. */
  theme?: { standard: string; custom: string }
}

export interface Preview {
  code: string
  /** Code that follows the settings, by the position of the icon. */
  templates?: Record<string, string>
  rustImport: string
  examples: string[]
  sources: Source[]
}

export interface Source {
  label: string
  load: () => Promise<{ default: string }>
}

export interface SearchEntry {
  title: string
  detail: string
  group: string
  path: string
  icon: string
  keywords: string
  sections: Section[]
}

export type SearchIndex = Record<"guides" | "own" | Framework, SearchEntry[]>
