// Run with node scripts/social.ts to redraw the images that chat apps and social networks show.
import { readFileSync, writeFileSync } from "node:fs"
import { resolve } from "node:path"
import { chromium } from "playwright"
import { four, petal } from "../src/ink-shapes.ts"

const at = (path: string) => resolve(import.meta.dirname, "..", path)
const font = readFileSync(at("node_modules/@fontsource-variable/geist/files/geist-latin-wght-normal.woff2"), "base64")
const petals = [0, 90, 180, 270].map((angle) => `<path d="${petal}" transform="rotate(${angle} 50 50)"/>`)
const text = (x: number, y: number, size: number, weight: number, tracking: number, content: string) =>
  `<text x="${x}" y="${y}" style="font:${weight} ${size}px G;letter-spacing:${tracking}em">${content}</text>`

// The last letter and the lower left petal are one drop.
const letter =
  "M748 369C748 299 791 253 856 253C979 253 866 177 993 167C990 268 926 220 955 308C985 396 949 483 856 483C791 483 748 436 748 369Z" +
  "M805 369C805 321 825 297 856 297C888 297 908 321 908 369C908 415 888 439 856 439C825 439 805 415 805 369Z"
const home = `<g transform="translate(24 29) scale(.966)">
  ${text(72, 478, 410, 625, -0.048, "Len")}
  <path d="${letter}" fill-rule="evenodd"/>
  <ellipse cx="866" cy="198" rx="13" ry="17" transform="rotate(-41 866 198)"/>
  <circle cx="827" cy="158" r="7"/><circle cx="1002" cy="299" r="10"/>
  <g transform="translate(1002 159) scale(2.27) translate(-50 -50)">${petals.slice(0, 3).join("")}</g>
</g>`

const docs = `${text(90, 125, 65, 620, -0.043, "Leno")}
${text(64, 524, 410, 625, -0.048, "D")}
<g transform="translate(362 262) scale(2.62)">${petals.join("")}</g>
${text(634, 524, 410, 625, -0.048, "cs")}`

// The flower in full spin, over where it was a moment ago.
const trail = [[45, 0.1], [30, 0.2], [15, 0.36], [0, 1]]
const missing = `<g transform="translate(450 150) scale(3.3)">
  <path d="${four}" transform="translate(-95) rotate(-7 52 94)"/>
  <path d="${four}" transform="translate(119) rotate(7 52 94)"/>
  ${trail.map(([behind, strength]) => `<g opacity="${strength}" transform="rotate(${24 - behind!} 50 50)">${petals.join("")}</g>`).join("")}
</g>`

const browser = await chromium.launch()
const page = await browser.newPage({ viewport: { width: 1200, height: 630 } })
for (const [name, drawing, ink, paper] of [
  ["social", home, "#0a0a0a", "#fff"],
  ["docs", docs, "#fafafa", "#171717"],
  ["404", missing, "#0a0a0a", "#fff"],
] as const) {
  await page.setContent(`<style>@font-face{font-family:G;src:url(data:font/woff2;base64,${font});font-weight:100 900}
    body{margin:0;background:${paper}}svg{display:block}</style>
    <svg width="1200" height="630" fill="${ink}">${drawing}</svg>`)
  await page.evaluate(() => document.fonts.ready)
  writeFileSync(at(`public/${name}.png`), await page.screenshot())
}
await browser.close()
