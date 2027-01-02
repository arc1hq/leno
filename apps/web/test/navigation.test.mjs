import { test } from "node:test"
import assert from "node:assert/strict"
import { readFile } from "node:fs/promises"
import { setup, waitForPreview } from "./browser.mjs"
import { components } from "../plugins/catalog.ts"
import { guides } from "./pages.mjs"

async function open(t, path) {
  const { page, errors } = await setup(t)
  t.after(() => assert.deepEqual(errors, []))
  page.setDefaultTimeout(5000)
  await page.goto("http://leno.localhost/" + path)
  await page.locator("h1:not(:empty)").waitFor()
  return page
}

test("theme switches repaint buttons immediately and preserve interaction transitions", async (t) => {
  const page = await open(t, "docs/host")
  await page.locator("#copy-page").waitFor()
  const result = await page.evaluate(async () => {
    const frame = () => new Promise(requestAnimationFrame)
    const button = document.querySelector("#copy-page")
    const toggle = document.querySelector("#scheme")
    const duration = () => getComputedStyle(button).transitionDuration
    const transitions = () =>
      document
        .getAnimations()
        .filter((animation) => animation instanceof CSSTransition)
        .map((animation) => animation.effect.target.id + " " + animation.transitionProperty)
    await frame()
    await frame()
    const before = duration()
    const light = getComputedStyle(button).backgroundColor
    toggle.click()
    const dark = getComputedStyle(button).backgroundColor
    const running = transitions()
    await frame()
    toggle.click()
    await frame()
    running.push(...transitions())
    await frame()
    return {
      before,
      after: duration(),
      light,
      dark,
      restored: getComputedStyle(button).backgroundColor,
      running,
    }
  })
  assert.deepEqual(result.running, [])
  assert.notEqual(result.dark, result.light)
  assert.equal(result.restored, result.light)
  assert.notEqual(result.before, "0s")
  assert.equal(result.after, result.before)
})

test("the header stays aligned with the sidebar when the document moves at a scroll boundary", async (t) => {
  const page = await open(t, "docs/host")
  const header = page.locator("header")
  const initial = await header.boundingBox()
  assert.equal(initial.y, 0)
  assert.equal((await page.locator("#side").boundingBox()).y, initial.height)
  assert.ok((await page.locator("h1").boundingBox()).y > initial.height)
  await page.evaluate(() => {
    document.body.style.position = "relative"
    document.body.style.top = "48px"
  })
  assert.deepEqual(await header.boundingBox(), initial)
  await page.evaluate(() => window.scrollTo(0, document.body.scrollHeight))
  assert.ok(await page.evaluate(() => scrollY > 0))
  assert.deepEqual(await header.boundingBox(), initial)
})

test("the header links to GitHub where it fits", async (t) => {
  const page = await open(t, "docs/host")
  const link = page.locator("header").getByRole("link", { name: "GitHub", includeHidden: true })
  for (const path of ["docs/host", "components/rune/button"]) {
    await page.goto("http://leno.localhost/" + path)
    assert.equal(await link.getAttribute("href"), "https://github.com/arc1hq/leno")
    for (const width of [1376, 768, 368, 320]) {
      await page.setViewportSize({ width, height: 812 })
      assert.equal(await link.isVisible(), width > 320)
      const overlaps = await page.locator(".top").evaluate((top) => {
        const boxes = [...top.querySelectorAll("a, button")]
          .filter((el) => el.checkVisibility())
          .map((el) => el.getBoundingClientRect())
        return boxes.some((box, i) => box.right > (boxes[i + 1]?.left ?? innerWidth) + 0.5)
      })
      assert.equal(overlaps, false, path + " at " + width)
    }
  }
})

test("Docs and Components have separate indexes, navigation and mobile sidebars", async (t) => {
  const page = await open(t, "docs/" + guides.at(-1).slug)
  const sidebar = page.locator("#list a")
  const slugs = () => sidebar.evaluateAll((links) => links.map((link) => link.dataset.slug))
  assert.deepEqual(
    await slugs(),
    guides.map((item) => item.slug),
  )
  assert.equal(await page.locator("#next").isDisabled(), true)
  await page.setViewportSize({ width: 320, height: 740 })
  await page.locator("#components-nav").click()
  await page.waitForURL("**/components/rune")
  await page.getByRole("heading", { name: "Components", level: 1 }).waitFor()
  assert.equal(await page.locator("#prev").isDisabled(), true)
  assert.equal(await page.locator("#guide a").count(), components.length)
  assert.equal(await page.evaluate(() => document.body.scrollWidth), 320)
  await page.locator("#menu").click()
  assert.deepEqual(await slugs(), ["components", ...components.map((item) => item.slug)])
  await sidebar.getByText("Button", { exact: true }).click()
  await waitForPreview(page, "button")
  await page.locator("#prev").click()
  await page.getByRole("heading", { name: "Components", level: 1 }).waitFor()
  await page.locator("#guide a").getByText("Select", { exact: true }).click()
  await waitForPreview(page, "select")
  await page.reload()
  await waitForPreview(page, "select")
  await page.locator("#docs-nav").click()
  await page.getByRole("heading", { name: "Introduction", level: 1 }).waitFor()
  assert.deepEqual(
    await slugs(),
    guides.map((item) => item.slug),
  )
})

test("the command palette uses a centered desktop panel and fills a phone screen", async (t) => {
  const page = await open(t, "docs")
  await page.locator("#search").click()
  const dialog = page.getByRole("dialog")
  const desktop = await dialog.boundingBox()
  assert.ok(desktop.width <= 512)
  assert.ok(Math.abs(desktop.x + desktop.width / 2 - page.viewportSize().width / 2) < 1)
  await page.setViewportSize({ width: 320, height: 740 })
  await page.waitForFunction(() => {
    const rect = document.querySelector('[role="dialog"]').getBoundingClientRect()
    return rect.width === innerWidth && rect.height === innerHeight
  })
  await dialog.getByRole("button", { name: "Cancel" }).click()
  await dialog.waitFor({ state: "hidden" })
  const content = await page.locator("main").boundingBox()
  assert.equal(content.x, 12)
  assert.equal(content.width, 296)
})

test("page action focus follows the keyboard within each joined group", async (t) => {
  const page = await open(t, "docs/host")
  const trigger = page.getByRole("button", { name: "More page actions" })
  const menu = page.locator("#copy-menu")
  await trigger.click()
  await menu.waitFor()
  await page.keyboard.press("Escape")
  await menu.waitFor({ state: "detached" })
  await page.keyboard.press("Shift+Tab")
  for (const id of ["copy-page", "options", "prev", "next"]) {
    const focused = page.locator(".actions :focus-visible")
    assert.equal(await focused.getAttribute("id"), id)
    const ring = await focused.evaluate((el) => {
      const style = getComputedStyle(el)
      return { color: style.outlineColor, shadow: style.boxShadow }
    })
    assert.equal(ring.color, "rgba(0, 0, 0, 0)", id)
    assert.notEqual(ring.shadow, "none")
    await page.keyboard.press("Tab")
  }
  await trigger.click()
  await menu.waitFor()
  await trigger.click()
  await menu.waitFor({ state: "detached" })
  assert.equal(await page.locator(".actions :focus-visible").count(), 0)
})

test("page actions use the current Markdown, restore focus and stay on screen", async (t) => {
  const page = await open(t, "docs/host")
  const stubClipboard = () =>
    Object.defineProperty(navigator, "clipboard", {
      value: {
        writeText(text) {
          window.copied = text
        },
      },
    })
  await page.addInitScript(stubClipboard)
  await page.evaluate(stubClipboard)
  const trigger = page.getByRole("button", { name: "More page actions" })
  const menu = page.locator("#copy-menu")
  await page.locator("#copy-page").click()
  const host = await readFile(new URL("../dist/client/docs/host.md", import.meta.url), "utf8")
  await page.waitForFunction((text) => window.copied === text, host)
  await trigger.focus()
  await page.keyboard.press("ArrowDown")
  await menu.waitFor()
  const items = menu.getByRole("menuitem")
  assert.deepEqual(await items.allTextContents(), [
    "View as Markdown",
    "Open with ChatGPT",
    "Open with Claude",
    "Copy link",
  ])
  assert.equal(await items.first().getAttribute("href"), "http://leno.localhost/docs/host.md")
  for (const i of [1, 2]) {
    const url = new URL(await items.nth(i).getAttribute("href"))
    assert.ok(decodeURIComponent(url.href).includes("http://leno.localhost/docs/host.md"))
  }
  await page.keyboard.press("End")
  await page.keyboard.press("Enter")
  await menu.waitFor({ state: "detached" })
  assert.equal(await page.evaluate(() => window.copied), page.url())
  assert.equal(await trigger.evaluate((btn) => btn === document.activeElement), true)
  await page.locator("#components-nav").click()
  await page.locator('#guide a[href="/components/rune/dropdown"]').click()
  await waitForPreview(page, "dropdown")
  await page.setViewportSize({ width: 320, height: 650 })
  await trigger.click()
  await menu.waitFor()
  const rect = await menu.boundingBox()
  assert.ok(rect.x >= 0 && rect.x + rect.width <= 320)
  assert.equal(await items.first().getAttribute("href"), "http://leno.localhost/components/rune/dropdown.md")
  await page.keyboard.press("Escape")
  await menu.waitFor({ state: "detached" })
  assert.equal(await trigger.evaluate((btn) => btn === document.activeElement), true)
  await trigger.click()
  await menu.getByText("Copy import").click()
  await menu.waitFor({ state: "detached" })
  assert.equal(
    await page.evaluate(() => window.copied),
    "use leno_rune::overlay;\nuse crate::ui::{Menu, dropdown, dropdown::{Dropdown, Row}, theme};",
  )
})

test("keyboard search follows the ranked result and keeps focus in the input", async (t) => {
  const page = await open(t, "docs")
  assert.equal(await page.getByRole("link", { name: "Leno home" }).innerText(), "leno")
  await page.keyboard.press("Control+k")
  const palette = page.locator("#search-dialog")
  const field = palette.getByRole("combobox")
  await field.pressSequentially("popup")
  await page.locator('#results a[data-highlighted][href="/docs/popup"]').waitFor()
  await page.keyboard.press("ArrowDown")
  assert.equal(await field.evaluate((el) => el === document.activeElement), true)
  await page.keyboard.press("ArrowUp")
  await page.keyboard.press("Enter")
  await page.waitForURL("**/docs/popup")
  await page.keyboard.press("/")
  await palette.locator("input:focus").waitFor()
  await field.fill("no-such-control-xyz")
  await palette
    .getByRole("status")
    .filter({ hasText: /No results/ })
    .waitFor()
  await page.keyboard.press("Escape")
  await palette.waitFor({ state: "hidden" })
})

test("the pointer and the arrow keys move one highlight through the search results", async (t) => {
  const page = await open(t, "components/rune")
  for (const name of ["slider", "tabs"]) {
    await page.locator(`#list a[href="/components/rune/${name}"]`).click()
    await page.waitForURL("**/components/rune/" + name)
    await page.locator("h1").filter({ hasText: new RegExp(name, "i") }).waitFor()
  }
  await page.locator("#search").click()
  const palette = page.locator("#search-dialog")
  const highlighted = (title) =>
    page.waitForFunction((title) => {
      const rows = [...document.querySelectorAll("#results [data-highlighted]")]
      return rows.length === 1 && rows[0].innerText.split("\n")[0] === title
    }, title)
  const row = (name) => palette.locator(`a[href="/components/rune/${name}"]`).last()
  assert.match(await palette.locator("#results").innerText(), /^Recent\nSlider\n/)
  await highlighted("Slider")
  await row("toolbar").hover()
  await highlighted("Toolbar")
  await page.keyboard.press("ArrowDown")
  await highlighted("Toggle")
  await row("tooltip").hover()
  await highlighted("Tooltip")
  await palette.locator("#results").evaluate((el) => el.scrollTo(0, el.scrollHeight))
  await palette.getByRole("combobox").fill("tab")
  await highlighted("Tabs")
  await page.waitForFunction(() => document.querySelector("#results").scrollTop === 0)
  await row("table").hover()
  await highlighted("Table")
  await page.keyboard.press("Enter")
  await page.waitForURL("**/components/rune/table")
})

test("the search in the docs finds components of both frameworks", async (t) => {
  const page = await open(t, "docs")
  await page.locator("#search").click()
  await page.locator("#search-dialog").getByRole("combobox").fill("button")
  const results = page.locator("#results")
  await results.locator('a[href="/components/rune/button"]').waitFor()
  await results.locator('a[href="/components/gpui/button"]').click()
  await page.waitForURL("**/components/gpui/button")
})

test("a search asked for before the page has started opens once it has", async (t) => {
  for (const ask of [
    (page) => page.keyboard.press("Control+k"),
    (page) => page.keyboard.press("/"),
    (page) => page.locator("#search").click(),
  ]) {
    const { page, errors } = await setup(t)
    let start
    const started = new Promise((resolve) => (start = resolve))
    await page.route("**/assets/*.js", async (route) => {
      await started
      await route.continue()
    })
    await page.goto("http://leno.localhost/docs", { waitUntil: "commit" })
    await page.locator("#search").waitFor()
    await ask(page)
    assert.equal(await page.locator("#search-dialog").count(), 0)
    start()
    await page.locator("#search-dialog").getByRole("combobox").waitFor()
    assert.equal(await page.evaluate(() => "early" in window), false)
    assert.deepEqual(errors, [])
  }
})

test("a search asked for while the page is starting opens too", async (t) => {
  const { page, errors } = await setup(t)
  // React stops events on their way up while it starts. This does the same.
  await page.addInitScript(() =>
    document.addEventListener("keydown", (event) => window.early && event.stopPropagation()),
  )
  let start
  const started = new Promise((resolve) => (start = resolve))
  await page.route("**/assets/*.js", async (route) => {
    await started
    await route.continue()
  })
  await page.goto("http://leno.localhost/docs", { waitUntil: "commit" })
  await page.locator("#search").waitFor()
  await page.keyboard.press("Control+k")
  start()
  await page.locator("#search-dialog").getByRole("combobox").waitFor()
  assert.deepEqual(errors, [])
})

test("the page stays on screen while the live example of the next one loads", async (t) => {
  const { page, errors } = await setup(t)
  let start
  const started = new Promise((resolve) => (start = resolve))
  await page.route("**/assets/lab-*.js", async (route) => {
    await started
    await route.continue()
  })
  await page.goto("http://leno.localhost/docs")
  await page.keyboard.press("Control+k")
  const field = page.locator("#search-dialog").getByRole("combobox")
  await field.fill("popup")
  await page.keyboard.press("Enter")
  await page.waitForURL("**/docs/popup")
  await page.keyboard.press("/")
  await page.locator("#search-dialog input:focus").waitFor()
  await page.evaluate(() => {
    window.gone = 0
    const look = () => {
      if (!document.querySelector("#list")?.offsetHeight) window.gone++
      requestAnimationFrame(look)
    }
    look()
  })
  await field.pressSequentially("tree")
  start()
  await page.locator("h1").filter({ hasText: "Popup" }).waitFor()
  await page.locator(".lab").waitFor()
  assert.equal(await page.evaluate(() => window.gone), 0)
  assert.equal(await field.inputValue(), "tree")
  assert.equal(await field.evaluate((el) => el === document.activeElement), true)
  assert.deepEqual(errors, [])
})

test("component headings support links, reloads and scoped search", async (t) => {
  const page = await open(t, "components/rune/tabs#api-reference")
  const heading = page.locator("#api-reference")
  await heading.waitFor()
  assert.ok((await heading.boundingBox()).y < 150)
  await page.reload()
  await heading.waitFor()
  assert.ok((await heading.boundingBox()).y < 150)
  await page.locator("#search").click()
  await page.locator("#search-dialog").getByRole("combobox").fill("tabs keyboard")
  await page.keyboard.press("Enter")
  await page.waitForURL("**/components/rune/tabs#keyboard")
  await page.locator("#keyboard").waitFor()
})

test("framework links preserve the control and load only the selected adapter", async (t) => {
  const page = await open(t, "components/rune/tabs")
  const picker = page.getByRole("navigation", { name: "Framework" })
  const selected = picker.locator('[aria-current="page"]')
  assert.equal(await selected.innerText(), "Rune")
  const previews = []
  page.on("request", (request) => {
    if (request.url().includes(".wasm")) previews.push(new URL(request.url()).pathname)
  })
  await waitForPreview(page, "tabs")
  previews.length = 0
  await picker.getByText("GPUI").click()
  await page.waitForURL("**/components/gpui/tabs")
  await page.locator('#gpui-preview[data-component="tabs"]').waitFor({ timeout: 20000 })
  assert.match(
    await page.locator('#guide .snippet[data-label="Rust"] code').first().textContent(),
    /use crate::ui::/,
  )
  assert.match(await selected.innerText(), /GPUI/)
  assert.equal(await page.locator("#playground").isVisible(), true)
  await page.getByRole("button", { name: "More page actions" }).click()
  const menu = page.locator("#copy-menu")
  await menu.waitFor()
  assert.equal(await menu.getByText("Copy import").count(), 1)
  assert.equal(
    await menu.getByText("View as Markdown").getAttribute("href"),
    "http://leno.localhost/components/gpui/tabs.md",
  )
  await page.keyboard.press("Escape")
  await page.locator("#next").click()
  await page.waitForURL("**/components/gpui/menubar")
  await page.locator('#gpui-preview[data-component="menubar"]').waitFor()
  await page.reload()
  await page.getByRole("heading", { name: "Menubar", level: 1 }).waitFor()
  await page.locator("#components-nav").click()
  await page.locator("#guide").getByText("Button", { exact: true }).click()
  await page.waitForURL("**/components/gpui/button")
  await page.locator("#search").click()
  await page.locator("#search-dialog").getByRole("combobox").fill("popover")
  await page.keyboard.press("Enter")
  await page.waitForURL("**/components/gpui/popover")
  await page.getByRole("heading", { name: "Popover", level: 1 }).waitFor()
  assert.ok(previews.some((url) => url.endsWith("/gpui_bg.wasm")))
  assert.ok(previews.every((url) => !url.endsWith("/leno_bg.wasm")))
  await picker.getByText("Rune").click()
  await waitForPreview(page, "popover")
  await page.locator("#docs-nav").click()
  await page.getByRole("heading", { name: "Introduction", level: 1 }).waitFor()
  assert.equal(await page.locator("#frameworks").isVisible(), false)
})

test("component history keeps the renderer", async (t) => {
  const page = await open(t, "components/rune/switch")
  await waitForPreview(page, "switch")
  const canvas = await page.locator("#rune-preview").elementHandle()
  await page.locator('#list a[data-slug="tabs"]').click()
  await page.waitForURL("**/components/rune/tabs")
  await page.locator('.toc a[href$="#keyboard"]').click()
  await page.waitForURL("**/components/rune/tabs#keyboard")
  await page.goBack()
  await page.waitForURL("**/components/rune/tabs")
  await page.goBack()
  await waitForPreview(page, "switch")
  assert.equal(page.url(), "http://leno.localhost/components/rune/switch")
  await page.goForward()
  await waitForPreview(page, "tabs")
  // The renderer goes on through a page without a preview.
  await page.locator("#docs-nav").click()
  await page.getByRole("heading", { name: "Introduction", level: 1 }).waitFor()
  assert.equal(await page.locator("#playground").isVisible(), false)
  await page.goBack()
  await waitForPreview(page, "tabs")
  await page.locator("#rune-host.visible").waitFor()
  assert.ok(await canvas.evaluate((node) => node.isConnected))
  await page.goto("http://leno.localhost/components/gpui/switch#keyboard")
  await page.locator('#gpui-preview[data-component="switch"]').waitFor()
  await page.locator("#rune-link").click()
  await page.waitForURL("**/components/rune/switch#keyboard")
  await waitForPreview(page, "switch")
})

test("framework changes keep the document, preview instances and navigation in sync", async (t) => {
  const page = await open(t, "components/rune/button-group")
  await waitForPreview(page, "button-group")
  const original = await page.locator("#rune-preview").elementHandle()
  const documents = []
  const downloads = []
  page.on("request", (request) => {
    const { pathname } = new URL(request.url())
    if (pathname.endsWith(".wasm")) downloads.push(pathname.split("/").at(-1))
    if (request.isNavigationRequest() && request.frame() === page.mainFrame())
      documents.push(request.url())
  })
  await page.locator("#compact").click()
  await page.locator("#gpui-link").click()
  const gpui = page.locator('#gpui-preview[data-component="button-group"]')
  await gpui.waitFor({ timeout: 15000 })
  assert.deepEqual(documents, [])
  const frame = await gpui.elementHandle()
  assert.equal(await page.locator("#compact").getAttribute("aria-pressed"), "true")
  assert.equal(await page.locator("#rune-preview").isVisible(), false)
  assert.match(await page.locator('#list [data-slug="input"]').getAttribute("href"), /gpui\/input$/)
  await page.goBack()
  await page.locator("#rune-preview").waitFor()
  assert.equal(
    await original.evaluate((el) => el === document.querySelector("#rune-preview")),
    true,
  )
  assert.equal(await gpui.isVisible(), false)
  await page.locator("#gpui-link").focus()
  await page.keyboard.press("Tab")
  assert.equal(await page.evaluate(() => document.activeElement.id), "rune-preview")
  await page.goForward()
  await gpui.waitFor()
  assert.equal(await frame.evaluate((el) => el === document.querySelector("#gpui-preview")), true)
  await page.locator("#search").click()
  await page.locator("#search-dialog").getByRole("combobox").fill("popover")
  await page.keyboard.press("Enter")
  await page.waitForURL("**/components/gpui/popover")
  await page.locator('#gpui-preview[data-component="popover"]').waitFor()
  await page.locator("#rune-link").click()
  await waitForPreview(page, "popover")
  assert.deepEqual(documents, [])
  assert.deepEqual(downloads, ["gpui_bg.wasm"])
})

test("a slow framework switch keeps the previous frame and cannot take over after switching back", async (t) => {
  const page = await open(t, "components/rune/switch")
  await waitForPreview(page, "switch")
  await page.locator("#first-frame").waitFor({ state: "hidden" })
  const gate = Promise.withResolvers()
  await page.route("**/gpui_bg.wasm", async (route) => {
    await gate.promise
    await route.fallback()
  })
  try {
    await page.locator("#gpui-link").click()
    await page.locator("#gpui-link[aria-current]").waitFor()
    assert.equal(await page.locator("#rune-preview").isVisible(), true)
    assert.equal(await page.locator("#first-frame").isVisible(), false)
    await page.locator("#rune-link").click()
    await page.locator("#rune-link[aria-current]").waitFor()
  } finally {
    gate.resolve()
  }
  await page
    .locator('#gpui-preview[data-component="switch"]')
    .waitFor({ state: "attached", timeout: 15000 })
  assert.equal(await page.locator("#gpui-preview").isVisible(), false)
  assert.equal(await page.locator("#rune-preview").isVisible(), true)
  assert.equal(await page.locator("#preview-error").isVisible(), false)
})

test("an unknown address shows the 404 page with a way back", async (t) => {
  const { page } = await setup(t)
  const response = await page.goto("http://leno.localhost/docs/nothing/here")
  assert.equal(response.status(), 404)
  await page.getByRole("heading", { name: "Page not found", level: 1 }).waitFor()
  const links = page.getByRole("navigation").getByRole("link")
  assert.deepEqual(await links.allTextContents(), ["Home", "Docs", "Components"])
  assert.deepEqual(await links.evaluateAll((items) => items.map((a) => a.pathname)), ["/", "/docs", "/components/rune"])
  await page.getByRole("link", { name: "Docs" }).click()
  await page.getByRole("heading", { name: "Introduction", level: 1 }).waitFor()
})

const flower = (page) => page.locator(".missing g").last().locator("path").first().getAttribute("transform")
// Long enough for it to come to rest.
const settled = (page) => page.clock.runFor(9000)

test("the 404 flower spins by hand, wind, keyboard and links, and comes to rest as the logo", async (t) => {
  const { page } = await setup(t)
  await page.clock.install()
  await page.goto("http://leno.localhost/missing")
  const button = page.getByRole("button", { name: "Spin the flower" })
  await settled(page)
  const rest = await flower(page)
  assert.match(rest, /rotate\(0\)/)
  const { x, y, width } = await button.boundingBox()
  const spun = async (spin) => {
    const before = await flower(page)
    await spin()
    await page.waitForFunction(
      (before) => document.querySelector(".missing g:last-of-type path").getAttribute("transform") !== before,
      before,
    )
  }
  await page.mouse.move(x + width * 0.5, y + width * 0.1)
  await spun(() => page.mouse.move(x + width * 0.9, y + width * 0.6, { steps: 5 }))
  await settled(page)
  assert.equal(await flower(page), rest)
  await spun(() => page.getByRole("link", { name: "Docs" }).hover())
  await settled(page)
  await spun(() => button.press("Enter"))
})

test("with reduced motion the 404 flower only follows the hand", async (t) => {
  const { page } = await setup(t, { reducedMotion: "reduce" })
  await page.goto("http://leno.localhost/missing")
  const button = page.getByRole("button", { name: "Spin the flower" })
  const { x, y, width } = await button.boundingBox()
  const rest = await flower(page)
  await button.press("Enter")
  assert.equal(await flower(page), rest)
  await page.mouse.move(x + width * 0.9, y + width * 0.5)
  await page.mouse.down()
  await page.mouse.move(x + width * 0.8, y + width * 0.8)
  assert.match(await flower(page), /rotate\(45/)
  await page.mouse.up()
  assert.match(await flower(page), /rotate\((0|90)\)/)
})

test("the 404 fits on a small phone without scripts or motion", async (t) => {
  const { page } = await setup(t, {
    javaScriptEnabled: false,
    colorScheme: "dark",
    reducedMotion: "reduce",
    viewport: { width: 320, height: 568 },
  })
  await page.goto("http://leno.localhost/a/deep/missing/path")
  await page.evaluate(() => document.fonts.ready)
  const size = await page.evaluate(() => {
    const root = document.documentElement
    return [root.scrollWidth, root.scrollHeight, document.getAnimations().length]
  })
  assert.deepEqual(size, [320, 568, 0])
  await page.keyboard.press("Tab")
  await page.keyboard.press("Enter")
  await page.waitForURL("http://leno.localhost/")
})
