import { Lexer, type Token, type Tokens } from "marked"
import type { Node, Section } from "../src/content.ts"
import { highlight } from "./highlight.ts"

const labels: Record<string, string> = { rust: "Rust", toml: "Cargo.toml" }

function inline(tokens: Token[] = []) {
  const nodes: Node[] = []
  // `<kbd>` is the only HTML in the pages, and its text is a token of its own.
  let key: Node[] | undefined
  for (const token of tokens) {
    if (token.type === "html") {
      if (token.raw !== "<kbd>" && token.raw !== "</kbd>") throw Error("Unknown HTML " + token.raw)
      if (key) nodes.push(["kbd", null, ...key])
      key = key ? undefined : []
    } else (key ?? nodes).push(span(token))
  }
  return nodes
}

function span(token: Token): Node {
  switch (token.type) {
    case "text":
    case "escape":
      return token.text
    case "codespan":
      return ["code", null, token.text]
    case "link":
      return ["a", { href: token.href }, ...inline(token.tokens)]
    case "strong":
    case "em":
      return [token.type, null, ...inline(token.tokens)]
  }
  throw Error("Cannot show " + token.type + ": " + token.raw)
}

export const plainText = (nodes: Node[]): string =>
  nodes.map((node) => (typeof node === "string" ? node : plainText(node.slice(2) as Node[]))).join("")

export const headingId = (label: string) =>
  label
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-|-$/g, "")

function row(tag: string, cells: Tokens.TableCell[]): Node {
  return ["tr", null, ...cells.map((cell): Node => [tag, null, ...inline(cell.tokens)])]
}

function block(token: Token, sections: Section[]): Node[] {
  switch (token.type) {
    case "space":
      return []
    case "text":
      return inline(token.tokens)
    case "paragraph":
      return [["p", null, ...inline(token.tokens)]]
    case "heading": {
      const text = inline(token.tokens)
      if (token.depth !== 2) return [["h" + token.depth, null, ...text]]
      const label = plainText(text)
      const id = headingId(label)
      if (!id || sections.some((section) => section.id === id))
        throw Error("Invalid heading: " + label)
      sections.push({ label, id })
      return [["h2", { id }, ...text]]
    }
    case "list": {
      const items = (token as Tokens.List).items.map(
        (item): Node => ["li", null, ...item.tokens.flatMap((child) => block(child, sections))],
      )
      return [[token.ordered ? "ol" : "ul", null, ...items]]
    }
    case "table": {
      const { header, rows } = token as Tokens.Table
      const body = rows.map((cells) => row("td", cells))
      return [["table", null, ["thead", null, row("th", header)], ["tbody", null, ...body]]]
    }
    case "code": {
      const lang = token.lang === "sh" ? "bash" : token.lang
      return [["pre", { label: labels[lang] ?? "Terminal", html: highlight(token.text, lang) }]]
    }
  }
  throw Error("Cannot show " + token.type + ": " + token.raw)
}

// A page starts with its title and one paragraph that says what it is about.
export function parseMarkdown(markdown: string) {
  const [, lead, ...rest] = new Lexer().lex(markdown).filter(({ type }) => type !== "space")
  if (lead?.type !== "paragraph") throw Error("Expected a lead paragraph after " + markdown.slice(0, 40))
  const sections: Section[] = []
  const description = inline(lead.tokens)
  const body = rest.flatMap((token) => block(token, sections))
  return { description, summary: plainText(description), body, sections }
}
