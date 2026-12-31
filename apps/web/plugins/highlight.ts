import { codeToTokens } from "@pierre/highlights"
import { githubDarkDefault, githubLightDefault } from "@pierre/highlights/themes"

const themes = { light: githubLightDefault, dark: githubDarkDefault }
const escapes: Record<string, string> = { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }
const escape = (text: string) => text.replace(/[&<>"]/g, (char) => escapes[char]!)

// Code as HTML, a span for each line and each token. The colors of both themes are in its styles.
export function highlight(source: string, lang: "rust" | "toml" | "bash") {
  const { tokens } = codeToTokens(source, { lang, themes, defaultColor: false })
  return tokens
    .map((line) => {
      let space = ""
      let html = ""
      line.forEach(({ content, htmlStyle }, index) => {
        // Space joins the token after it, which leaves fewer spans.
        if (/^\s+$/.test(content) && line[index + 1]) {
          space += content
          return
        }
        const style = Object.entries(htmlStyle ?? {}).map((entry) => entry.join(":")).join(";")
        html += "<span" + (style && ' style="' + escape(style) + '"') + ">"
        html += escape(space + content) + "</span>"
        space = ""
      })
      return '<span class="line">' + html + "</span>"
    })
    .join("\n")
}
