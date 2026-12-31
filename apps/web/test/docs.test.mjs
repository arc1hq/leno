import assert from "node:assert/strict"
import { readFile } from "node:fs/promises"
import test from "node:test"
import { createHost } from "../host.mjs"
import { dist as root } from "./browser.mjs"
import { api, pages, read } from "./pages.mjs"

const dist = new URL("../dist/client/", import.meta.url)

test("exported Markdown links resolve to pages, sections and Rust items", () => {
  const respond = createHost(root)
  const known = new Map(pages.map((page) => [page.path, page]))
  for (const { path, markdownPath, html, sections, markdown: written, exported } of pages) {
    const markdown = read(markdownPath)
    assert.doesNotMatch(markdown, /\{\{\w+\}\}/, path + " has an unfilled placeholder")
    const prose = markdown.replace(/^(```|~~~)[\s\S]*?^\1$/gm, "")
    assert.equal(
      [...prose.matchAll(/^## .+$/gm)].length,
      sections.length + Number(exported !== written),
      path + " exports other headings than it shows",
    )
    if (!api) assert.ok(!prose.includes("/api/"), path)
    for (const [, href] of prose.matchAll(/\]\(([^)]+)\)/g)) {
      const target = new URL(href, "https://leno.rs" + path)
      if (target.origin !== "https://leno.rs") continue
      const { status, file } = respond(target.pathname)
      assert.equal(status, 200, path + " → " + href)
      if (!target.hash) continue
      const body = known.get(target.pathname)?.html ?? read(file.slice(root.length))
      assert.ok(body.includes('id="' + target.hash.slice(1) + '"'), path + " → " + href)
    }
    assert.ok(html.includes('type="text/markdown" href="' + markdownPath + '"'), path)
  }
})

test("settings recipes reconstruct each application and its first headless test", async () => {
  for (const example of ["settings", "gpui-settings"]) {
    const markdown = await readFile(new URL("docs/" + example + ".md", dist), "utf8")
    const snippets = [...markdown.matchAll(/^```rust\n([\s\S]*?)\n```$/gm)].map((match) => match[1])
    const source = new URL("../../../examples/" + example + "/src/", import.meta.url)
    const main = await readFile(new URL("main.rs", source), "utf8")
    const tests = await readFile(new URL("tests.rs", source), "utf8")
    const headless = snippets.pop()
    const inApp = (code) => code.replaceAll(/\bleno_(rune|gpui)_ui::/g, "crate::ui::")
    assert.equal(snippets.join("\n\n"), inApp(main).trim(), example)
    assert.match(headless, /^#\[(gpui::)?test\]\nfn /m, example)
    assert.ok(inApp(tests).startsWith(headless + "\n"), example)
  }
})
