import { test } from "node:test"
import assert from "node:assert/strict"
import { setup, waitForPreview } from "./browser.mjs"
import { api, guides, own } from "./pages.mjs"

async function open(t, slug = "") {
  const { page, errors } = await setup(t)
  t.after(() => assert.deepEqual(errors, []))
  page.setDefaultTimeout(5000)
  await page.goto("http://leno.localhost/docs" + (slug && "/" + slug))
  return page
}

test("guides only load the small behavior module when needed", async (t) => {
  const { page, errors } = await setup(t)
  const downloads = []
  page.on("request", (request) => {
    const path = new URL(request.url()).pathname
    if (path.endsWith(".wasm")) downloads.push(path.split("/").at(-1))
  })
  await page.goto("http://leno.localhost/docs/host")
  await page.locator("#guide h2").first().waitFor()
  assert.deepEqual(downloads, [])
  for (const slug of ["roving-focus", "selection"]) {
    await page.locator('#list a[data-slug="' + slug + '"]').click()
    await page
      .locator('[data-page="' + slug + '"] .lab button')
      .first()
      .waitFor()
  }
  assert.deepEqual(downloads, ["guides_bg.wasm"])
  downloads.length = 0
  await page.goto("http://leno.localhost/components/rune/tabs")
  await waitForPreview(page, "tabs")
  assert.deepEqual(downloads, ["leno_bg.wasm"])
  assert.deepEqual(errors, [])
})

test("read the core guides, follow section links and open a generated API page", async (t) => {
  const page = await open(t)
  await page.getByRole("heading", { name: "Introduction", level: 1 }).waitFor()
  await page.setViewportSize({ width: 320, height: 800 })
  // A tap before React has taken over the page would be lost.
  await page.waitForFunction(() => Object.keys(document.querySelector("#menu")).some((key) => key.startsWith("__react")))
  for (const guide of guides) {
    await page.locator("#menu").click()
    await page.locator('#list a[data-slug="' + guide.slug + '"]').click()
    await page.getByRole("heading", { name: guide.title, level: 1 }).waitFor()
    assert.equal(await page.locator("#guide h2").count(), guide.sections.length)
    assert.equal(await page.evaluate(() => document.body.scrollWidth), 320)
    if (!guide.module) continue
    assert.ok(await page.locator("#note").isVisible(), guide.slug)
    if (guide.demo) {
      await waitForPreview(page, guide.demo.slug)
      assert.equal(await page.locator("#playground .hint").innerText(), guide.demo.hint)
      assert.equal(await page.locator(".lab, .props, #example").count(), 0, guide.slug)
      continue
    }
    await page.locator(".lab .items button").first().waitFor()
    if (guide.slug.includes("/")) {
      const output = page.locator(".lab output")
      for (const button of await page.locator(".lab .items button").all()) {
        await button.click()
        assert.doesNotMatch(
          await output.innerText(),
          /^(Nothing sent yet|undefined|Example unavailable)?$/,
          guide.slug,
        )
      }
      await page.getByRole("button", { name: "Reset example" }).click()
      assert.equal(await output.innerText(), "Nothing sent yet")
    }
  }
  await page.setViewportSize({ width: 1400, height: 920 })
  await page.locator('#list a[href="/docs/selection"]').click()
  await page.locator(".toc").getByText("Extend a range").click()
  await page.waitForURL("**/docs/selection#extend-a-range")
  await page.reload()
  await page.waitForFunction(
    () => document.getElementById("extend-a-range")?.getBoundingClientRect().top < 155,
  )
  await page.locator('#list a[data-slug="getting-started"]').click()
  await page.locator('#list a[href="/docs/reference"]').click()
  await page.locator("#guide a").getByText("popup_controller", { exact: true }).click()
  const target = api ? "api/leno/behavior/popup_controller/" : "docs/behaviors/popup-controller"
  await page.waitForURL("**/" + target)
  await page.locator("h1").waitFor()
})

test("switch between Rune and a multi-trigger popup with keyboard dismissal", async (t) => {
  const page = await open(t, "../components/rune/dropdown")
  await waitForPreview(page, "dropdown")
  await page.waitForURL("**/components/rune/dropdown")
  await page.locator("#docs-nav").click()
  await page.locator("#search").click()
  await page.locator("#search-dialog").getByRole("combobox").fill("popup")
  await page.keyboard.press("Enter")
  const first = page.getByRole("button", { name: "Report.pdf", exact: true })
  const second = page.getByRole("button", { name: "Notes.txt", exact: true })
  await first.click()
  assert.equal(await first.getAttribute("aria-expanded"), "true")
  await second.click()
  assert.equal(await first.getAttribute("aria-expanded"), "false")
  assert.equal(await second.getAttribute("aria-expanded"), "true")
  await page.keyboard.press("Escape")
  assert.match(await page.locator(".lab output").innerText(), /Closed.*EscapeKey/)
  assert.equal(await second.evaluate((el) => document.activeElement === el), true)
  await first.click()
  await page.locator("h1").click()
  assert.match(await page.locator(".lab output").innerText(), /OutsidePress/)
  await page.locator("#components-nav").click()
  await page.locator('#guide a[href="/components/rune/dropdown"]').click()
  await waitForPreview(page, "dropdown")
  await page.locator("#rune-preview").click()
  await page.getByRole("menuitemradio", { name: "Grid" }).waitFor({ state: "attached" })
})

test("a roving toolbar remembers one stop and Shift selection contracts from its anchor", async (t) => {
  const page = await open(t, "roving-focus")
  const items = page.locator(".items button")
  await items.first().focus()
  await page.keyboard.press("ArrowLeft")
  await page.keyboard.press("Space")
  assert.equal(await items.last().getAttribute("aria-pressed"), "true")
  assert.deepEqual(await items.evaluateAll((els) => els.map((e) => e.tabIndex)), [-1, -1, 0])
  await page.keyboard.press("Home")
  assert.deepEqual(await items.evaluateAll((els) => els.map((e) => e.tabIndex)), [0, -1, -1])
  await page.locator('#list a[href="/docs/selection"]').click()
  await items.getByText("Links").click()
  await items.getByText("Files").click({ modifiers: ["Shift"] })
  const picked = page.locator('.items [aria-pressed="true"]')
  assert.deepEqual(await picked.allTextContents(), ["Links", "Settings", "Notes", "Files"])
  await items.getByText("Settings").click({ modifiers: ["Shift"] })
  assert.deepEqual(await picked.allTextContents(), ["Links", "Settings"])
})

test("the index connects every behavior to its own page and distinguishes Rune components", async (t) => {
  const page = await open(t, "all-behaviors")
  await page.locator("#guide table").first().waitFor()
  const links = await page
    .locator("#guide table a")
    .evaluateAll((items) => items.map((x) => x.pathname))
  assert.deepEqual(
    links,
    own.filter((g) => g.module).map((g) => g.path),
  )
  await page.locator('#guide a[href="/docs/behaviors/listbox"]').click()
  await waitForPreview(page, "listbox")
  await page.locator("#gpui-link").click()
  await page.waitForURL("**/docs/behaviors/listbox?framework=gpui")
  await page.locator('#gpui-host.visible #gpui-preview[data-component="listbox"]').waitFor({ timeout: 20000 })
  assert.deepEqual(
    await page.locator("#note a").evaluateAll((links) => links.map((link) => link.pathname)),
    ["/components/rune/listbox", "/components/gpui/listbox"],
  )
  await page.locator(".toc").getByText("Keep focus in a search field").click()
  await page.waitForURL("**/docs/behaviors/listbox?framework=gpui#keep-focus-in-a-search-field")
  await page.reload()
  await page.waitForFunction(
    () =>
      document.getElementById("keep-focus-in-a-search-field")?.getBoundingClientRect().top <
      155,
  )
  await page.locator("#search").click()
  await page.locator("#search-dialog").getByRole("combobox").fill("listbox")
  const listbox = page.locator('#results a[href="/docs/behaviors/listbox"]')
  assert.equal(
    await listbox.locator("small").textContent(),
    await page.locator("#description").textContent(),
  )
  await page.keyboard.press("Escape")
  await page.locator("#components-nav").click()
  await page.locator("#search").click()
  await page.locator("#search-dialog").getByRole("combobox").fill("select")
  await page.locator('#results a[href="/components/rune/select"]').click()
  await waitForPreview(page, "select")
  await page.locator("#docs-nav").click()
  await page.locator('#list a[data-slug="all-behaviors"]').click()
  await page.locator('#list a[href="/docs/behaviors/focus-recovery"]').click()
  await page.locator(".lab .items button").first().click()
  assert.equal(await page.locator(".lab output").innerText(), "Focus previous chip")
  await page.locator(".lab .items button").last().click()
  assert.equal(await page.locator(".lab output").innerText(), "Keep external focus")
})

test("highlighted Rust wraps, switches theme and copies the original lines", async (t) => {
  const page = await open(t, "behaviors/listbox")
  await page.setViewportSize({ width: 320, height: 840 })
  const block = page.locator(".snippet").first()
  const pre = block.locator("pre")
  const viewport = block.locator('[data-slot="code-block-viewport"]')
  const text = await pre.textContent()
  assert.match(text, /use leno::behavior::\{\n    collection::\{Collection, Item\},/)
  const token = block.locator(".line span").first()
  const color = await token.evaluate((el) => getComputedStyle(el).color)
  await page.locator("#scheme").click()
  assert.notEqual(await token.evaluate((el) => getComputedStyle(el).color), color)
  const wrap = block.getByRole("button", { name: "Soft wrap" })
  await wrap.click()
  assert.equal(await viewport.evaluate((el) => el.clientWidth === el.scrollWidth), true)
  assert.equal(await wrap.getAttribute("aria-pressed"), "true")
  await page.evaluate(() =>
    Object.defineProperty(navigator, "clipboard", {
      value: {
        async writeText(text) {
          window.copied = text
        },
      },
    }),
  )
  await block.getByRole("button", { name: "Copy code" }).click()
  assert.equal(await page.evaluate(() => window.copied), text)
  await wrap.click()
  assert.equal(await viewport.evaluate((el) => el.clientWidth < el.scrollWidth), true)
})

test("theme settings drive both renderers and the copyable Rust without changing the docs scheme", async (t) => {
  const { page, errors } = await setup(t, {
    viewport: { width: 320, height: 900 },
    reducedMotion: "reduce",
  })
  page.setDefaultTimeout(20000)
  await page.goto("http://leno.localhost/docs/styling")
  await waitForPreview(page, "button")
  await page.locator("#rune-host.visible").waitFor()
  const choose = (key, value) => page.locator(`#theme-${key} [data-value="${value}"]`).click()
  const source = page.locator("#source code")
  const capture = async () => {
    await page.mouse.move(0, 0)
    await page.evaluate(
      () => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))),
    )
    return page.locator(".stage").screenshot()
  }
  await choose("scheme", "dark")
  await choose("density", "compact")
  for (const name of ["Rune", "GPUI"]) {
    if (name === "GPUI") {
      assert.equal(await page.locator(".props").getByText("framework").count(), 0)
      await page.locator("#gpui-link").click()
      await page.waitForURL("**/docs/styling?framework=gpui")
      await page.locator('#gpui-host.visible #gpui-preview[data-component="button"]').waitFor()
    }
    await choose("radius", "0")
    const square = await capture()
    await choose("radius", "12")
    assert.ok(!square.equals(await capture()), name)
    const code = await source.textContent()
    assert.ok(code.includes("use crate::ui::"))
    assert.match(code, /theme\(true\)/)
    assert.match(code, /Density::Compact/)
    assert.match(code, /Radii \{ md: 12.0, lg: 12.0, ..RADIUS \}/)
    assert.equal(await page.locator("html").getAttribute("data-theme"), "light")
  }
  await page.locator("#gpui-link").focus()
  await page.keyboard.press("Tab")
  assert.equal(await page.evaluate(() => document.activeElement.id), "gpui-preview")
  await page.keyboard.press("Shift+Tab")
  assert.equal(await page.evaluate(() => document.activeElement.id), "gpui-link")
  await choose("component", "input")
  await page.locator('#gpui-preview[data-component="input"]').waitFor()
  await page.locator("#rune-link").click()
  await waitForPreview(page, "input")
  await choose("component", "select")
  await waitForPreview(page, "select")
  await page.locator(".stage").hover()
  await page.locator("#reset").click()
  await waitForPreview(page, "button")
  assert.match(await source.textContent(), /theme\(false\)/)
  assert.match(await source.textContent(), /Density::Regular/)
  assert.doesNotMatch(await source.textContent(), /md:/)
  assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), 320)
  await page.goto("http://leno.localhost/docs/gpui-settings")
  await page.locator('[data-page="gpui-settings"]').waitFor()
  assert.equal(await page.locator("#playground").isVisible(), false)
  assert.equal(await page.locator("#frameworks").isVisible(), false)
  assert.equal(
    await page.locator("#guide footer a").first().getAttribute("href"),
    "/components/gpui/input",
  )
  const block = page.locator(".snippet").first()
  const copy = await block.getByRole("button", { name: "Copy code" }).boundingBox()
  assert.ok(copy.y + copy.height <= (await block.locator("pre").boundingBox()).y)
  assert.deepEqual(errors, [])
})
