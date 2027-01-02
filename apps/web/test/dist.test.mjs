import { test } from "node:test"
import assert from "node:assert/strict"
import { createHash } from "node:crypto"
import { existsSync, readdirSync, readFileSync } from "node:fs"
import { components } from "../plugins/catalog.ts"
import { createHost } from "../host.mjs"
import { dist, setup } from "./browser.mjs"
import { api, fileOf, guides, home, pages, read } from "./pages.mjs"

const respond = createHost(dist)
const inside = (html, tag) => html.match(new RegExp("<" + tag + "[ >][\\s\\S]*</" + tag + ">"))[0]
const text = (html) =>
  html
    .replace(/<(script|style|svg)[\s\S]*?<\/\1>/g, "")
    .replace(/<[^>]*>/g, " ")
    .replace(/\s+/g, " ")
    .trim()
const one = (html, pattern) => {
  const found = [...html.matchAll(pattern)]
  assert.equal(found.length, 1, String(pattern))
  return found[0][1]
}

test("the build has a file for every guide and component, and no others", () => {
  const files = readdirSync(dist, { recursive: true })
    .filter((file) => file.endsWith(".html") && !file.startsWith("api/"))
    .map((file) => "/" + file)
  const expected = [...pages.map(({ path }) => fileOf(path)), "/index.html", "/404.html", "/gpui.html"]
  assert.deepEqual(files.sort(), expected.sort())
  for (const framework of ["rune", "gpui"])
    for (const slug of ["", ...components.map((item) => "/" + item.slug)])
      assert.ok(pages.some(({ path }) => path === "/components/" + framework + slug), slug)
  assert.ok(guides.length >= 54)
})

test("each page has its own heading, title, description, address and content", () => {
  const seen = { title: new Set(), summary: new Set() }
  for (const { path, slug, html, title, framework } of pages) {
    const main = inside(html, "main")
    assert.equal(text(one(main, /<h1>([\s\S]*?)<\/h1>/g)), title, path)
    assert.ok(text(main).length >= 200, path + " has too little text")
    const head = inside(html, "head")
    const name = one(head, /<title>([^<]+)<\/title>/g)
    const summary = one(head, /<meta name="description" content="([^"]+)"/g)
    assert.ok(!seen.title.has(name), path + " repeats the title " + name)
    assert.ok(!seen.summary.has(summary), path + " repeats the description " + summary)
    seen.title.add(name)
    seen.summary.add(summary)
    assert.equal(one(head, /<link rel="canonical" href="([^"]+)"/g), "https://leno.rs" + path)
    assert.doesNotMatch(html, /\{\{[\w.]+\}\}/, path)
    if (framework && slug !== "components")
      assert.ok(text(main).replaceAll(" ", "").includes("lenoadd" + path.split("/").at(-1)), path)
  }
})

test("the home page, the docs and the 404 page each share a full-size image", () => {
  const missing = read("/404.html")
  assert.match(missing, /<meta name="robots" content="noindex"/)
  for (const { path, html, image = "/docs.png" } of [
    ...pages,
    { path: "/", html: home, image: "/social.png" },
    { path: "/404", html: missing, image: "/404.png" },
  ]) {
    const head = inside(html, "head")
    const alt = one(head, /<meta property="og:image:alt" content="([^"]+)"/g)
    assert.equal(one(head, /<meta property="og:image" content="([^"]+)"/g), "https://leno.rs" + image, path)
    assert.equal(one(head, /<meta name="twitter:card" content="([^"]+)"/g), "summary_large_image")
    assert.equal(one(head, /<meta name="twitter:image" content="([^"]+)"/g), "https://leno.rs" + image, path)
    assert.equal(one(head, /<meta name="twitter:image:alt" content="([^"]+)"/g), alt)
  }
  for (const image of ["/social.png", "/docs.png", "/404.png"]) {
    const { status, headers, file } = respond(image)
    assert.equal(status, 200, image)
    assert.equal(headers["Content-Type"], "image/png", image)
    const png = readFileSync(file)
    assert.deepEqual([png.readUInt32BE(16), png.readUInt32BE(20)], [1200, 630], image)
    assert.ok(png.length < 100_000, image)
  }
})

test("every link and asset exists, without a redirect", () => {
  const known = new Map([["/", home], ...pages.map((page) => [page.path, page.html])])
  const missing = read("/404.html")
  for (const [path, html] of [...known, ["/404", missing]]) {
    const ids = [...html.matchAll(/ id="([^"]+)"/g)].map(([, id]) => id)
    assert.equal(new Set(ids).size, ids.length, path + " repeats an id")
    for (const [, url] of html.matchAll(/ (?:href|src)="([^"]+)"/g)) {
      const target = new URL(url.replaceAll("&amp;", "&"), "https://leno.rs" + path)
      if (target.origin !== "https://leno.rs") continue
      const { status, file } = respond(target.pathname)
      assert.equal(status, 200, path + " → " + url)
      if (!target.hash) continue
      const page = known.get(target.pathname) ?? (file.endsWith("404.html") ? missing : undefined)
      const body = page ?? read(file.slice(dist.length))
      assert.ok(
        body.includes(' id="' + decodeURIComponent(target.hash.slice(1)) + '"'),
        path + " → " + url,
      )
    }
  }
})

test("pages allow only their own inline scripts, and only the build with API docs links to them", () => {
  for (const { path, html } of [...pages, { path: "/", html: home }, { path: "/404", html: read("/404.html") }]) {
    const policy = one(html, /<meta http-equiv="Content-Security-Policy" content="([^"]+)"/g)
    assert.ok(html.indexOf(policy) < html.indexOf("<script"), path)
    assert.doesNotMatch(policy, /unsafe-inline/, path)
    assert.doesNotMatch(html, / on\w+="/, path)
    if (!api) assert.doesNotMatch(html, /\/api\//, path)
  }
  assert.equal(existsSync(dist + "/api"), api)
})

test("the sitemap has every page, and llms.txt is a short index that leads to them", () => {
  const places = [...read("/sitemap.xml").matchAll(/<loc>https:\/\/leno\.rs([^<]*)/g)]
  assert.deepEqual(places.map(([, path]) => path).sort(), ["/", ...pages.map(({ path }) => path)].sort())
  assert.match(read("/robots.txt"), /^Sitemap: https:\/\/leno\.rs\/sitemap\.xml$/m)
  const listed = [...read("/llms.txt").matchAll(/\]\(https:\/\/leno\.rs([^)]+)\)/g)]
  const found = new Set()
  for (const [, path] of listed) {
    assert.equal(respond(path).status, 200, path)
    found.add(path.replace(/\.md$/, ""))
    for (const [, link] of read(path).matchAll(/\]\((\/[^)#?]+)/g)) found.add(link)
  }
  assert.deepEqual(pages.map(({ path }) => path).filter((path) => !found.has(path)), [])
  assert.ok(read("/llms.txt").length < 5000)
})

test("agents find the skill, and every page and component it names exists", () => {
  const folder = "/.well-known/agent-skills/"
  const { skills } = JSON.parse(read(folder + "index.json"))
  assert.equal(skills.length, 1)
  const [{ name, description, url, digest }] = skills
  const skill = read(url)
  assert.equal(skill, readFileSync(new URL("../../../skills/" + name + "/SKILL.md", import.meta.url), "utf8"))
  assert.equal(digest, "sha256:" + createHash("sha256").update(skill).digest("hex"))
  assert.ok(description.length <= 1024)
  assert.match(respond(url).headers["Content-Type"], /^text\/plain/)
  assert.ok(read("/llms.txt").includes("https://leno.rs" + url))
  const links = [...skill.matchAll(/https:\/\/leno\.rs([\w/.-]+)/g)].map(([, path]) => path)
  for (const path of links.filter((path) => path !== "/components/"))
    assert.equal(respond(path).status, 200, path)
  const list = skill.match(/\n## Components\n([\s\S]*?)\n## /)[1]
  const named = [...list.matchAll(/`([^`]+)`/g)].map(([, slug]) => slug)
  assert.deepEqual(named.sort(), components.map(({ slug }) => slug).sort())
})

test("structured data names the site, and the list that each page is in", () => {
  const data = (html) => JSON.parse(one(html, /<script type="application\/ld\+json">([\s\S]*?)<\/script>/g))
  assert.deepEqual(data(home)["@graph"][0], { "@type": "WebSite", name: "Leno", url: "https://leno.rs/" })
  for (const { path, html, title, framework } of pages) {
    const parent = framework ? "/components/" + framework : "/docs"
    if (path === parent) continue
    const items = data(html).itemListElement
    assert.deepEqual(items.map(({ item }) => item), ["https://leno.rs" + parent, "https://leno.rs" + path])
    assert.equal(items[1].name, title)
  }
})

test("the host removes slashes, moves short addresses and answers 404", () => {
  const location = (path) => {
    const { status, headers } = respond(path, "?a=1")
    return [status, headers.Location]
  }
  assert.deepEqual(location("/docs/host/"), [307, "/docs/host?a=1"])
  assert.deepEqual(location("/docs/host.html"), [307, "/docs/host?a=1"])
  assert.deepEqual(location("/components/gpui/"), [307, "/components/gpui?a=1"])
  assert.deepEqual(location("/components"), [302, "/components/rune?a=1"])
  assert.deepEqual(location("/docs/"), [307, "/docs?a=1"])
  for (const path of ["/nothing", "/docs/nothing", "/_headers", "/%", "/../package.json"]) {
    const { status, file } = respond(path)
    assert.equal(status, 404, path)
    assert.ok(file.endsWith("/404.html"))
  }
  assert.match(respond("/docs/host").headers["Content-Security-Policy"], /script-src 'self'/)
  assert.match(respond("/docs/host.md").headers["Content-Type"], /^text\/plain/)
})

// Runs `visit` for each page, a few at once. Each worker has its own small in-memory cache.
async function visitAll(page, visit, options, queue = [...pages]) {
  const browser = page.context().browser()
  const work = async () => {
    const tab = await browser.newPage(options)
    for (let item = queue.shift(); item; item = queue.shift()) await visit(tab, item)
  }
  await Promise.all(Array.from({ length: 5 }, work))
}
function watchFailures(server) {
  const failures = []
  server.on("request", (request, response) =>
    response.on("finish", () => {
      if (response.statusCode >= 400) failures.push(response.statusCode + " " + request.url)
    }),
  )
  return failures
}

test("without JavaScript every page shows its text, its code, its image and working links", async (t) => {
  const { page, server } = await setup(t, { javaScriptEnabled: false })
  const failures = watchFailures(server)
  await visitAll(page, async (tab, { path, slug, title, sections, framework }) => {
    await tab.goto("http://leno.localhost" + path)
    assert.equal(await tab.locator("h1").innerText(), title)
    const visible = await tab.evaluate(() => {
      const shown = (selector) =>
        [...document.querySelectorAll(selector)].filter((el) => el.checkVisibility()).length
      return {
        text: document.querySelector("main").innerText.length,
        headings: shown("#guide h2"),
        links: shown("#list a"),
        controls: shown("button, select, input, canvas:not(.preview-host *)"),
        code: shown("#source .line"),
        poster: getComputedStyle(document.querySelector("#first-frame") ?? document.body)
          .backgroundImage,
      }
    })
    assert.ok(visible.text >= 200, path)
    assert.equal(visible.headings, sections.length, path)
    assert.ok(visible.links > 40, path)
    // Previous on the first page and Next on the last are the only buttons, and they are off.
    assert.ok(visible.controls <= 1, path + " shows " + visible.controls + " dead controls")
    if (!framework || slug === "components") return
    assert.ok(visible.code > 5, path + " folds its code")
    assert.match(visible.poster, new RegExp("/posters/" + framework + "/light/"), path)
  }, { javaScriptEnabled: false })
  await page.goto("http://leno.localhost/")
  await page.getByRole("link", { name: "Docs" }).click()
  await page.locator('#guide a[href="/docs/settings"]').first().click()
  await page.locator('#guide footer a[href="/components/rune/input"]').click()
  await page.locator("#gpui-link").click()
  assert.equal(await page.locator('#frameworks [aria-current="page"]').innerText(), "GPUI")
  assert.deepEqual(failures, [])
})

// Each preview starts a renderer, and site.test.mjs opens them all. A few are enough here.
const some = pages.filter(
  ({ framework, slug, demo }, index) => (!framework && !demo) || slug === "components" || index % 8 === 0,
)

test("with JavaScript no page repeats content, breaks a policy or asks for a missing file", async (t) => {
  const { page, server } = await setup(t)
  const failures = watchFailures(server)
  await visitAll(page, async (tab, { path, slug, sections, html, framework, demo }) => {
    const errors = []
    tab.on("pageerror", (error) => errors.push(error.message))
    tab.on("console", (message) => {
      if (message.type() === "error") errors.push(message.text())
    })
    await tab.goto("http://leno.localhost" + path)
    if (demo || (framework && slug !== "components")) await tab.locator(".preview-host.visible").waitFor()
    const ids = await tab
      .locator("#guide h2")
      .evaluateAll((headings) => headings.map((heading) => heading.id))
    assert.deepEqual(ids, sections, path)
    assert.equal(await tab.locator("h1").count(), 1)
    assert.equal(
      await tab.locator(".snippet pre").count(),
      html.match(/<div class="snippet"/g)?.length ?? 0,
      path,
    )
    assert.deepEqual(errors, [], path)
    tab.removeAllListeners()
  }, {}, some)
  assert.deepEqual(failures, [])
})
