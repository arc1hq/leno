import test from "node:test"
import assert from "node:assert/strict"
import { setup, waitForPreview } from "./browser.mjs"
import { components } from "../plugins/catalog.ts"

async function open(t, slug = "dropdown") {
  const { page, errors } = await setup(t)
  page.setDefaultTimeout(4500)
  await page.goto("http://leno.localhost/components/rune/" + slug)
  t.after(() => assert.deepEqual(errors, []))
  return page
}

test("the compressed WASM build mounts every catalog entry in the same canvas", async (t) => {
  const page = await open(t, "button")
  await waitForPreview(page, "button")
  const first = await page.locator("canvas#rune-preview").elementHandle()
  for (const { slug, title } of components) {
    await page.locator('#list a[href="/components/rune/' + slug + '"]').click()
    await page.getByRole("heading", { level: 1, name: title, exact: true }).waitFor()
    await waitForPreview(page, slug)
    await page
      .locator('#guide .snippet[data-label="Rust"] code')
      .first()
      .filter({ hasText: "use crate::ui::" })
      .waitFor()
    await page.locator("#unfold").click()
    if (slug === "dropdown" || slug === "select") {
      const label = slug === "dropdown" ? "Controlled choices" : "Reordering options"
      await page.locator("#file").selectOption({ label })
      assert.match(
        await page.locator("#source code").textContent(),
        slug === "dropdown" ? /accept\(path\)/ : /reconcile\(menu/,
      )
    }
    await page.locator("#file").selectOption("preview")
    assert.ok(
      (await page.locator("#source code").textContent()).includes(
        "pub fn " + slug.replaceAll("-", "_") + "(",
      ),
    )
    await page.locator("#file").selectOption("styled")
    await page
      .locator("#source code")
      .filter({ hasText: /pub (fn|struct|enum) / })
      .waitFor()
    const sections = await page.locator("#guide h2").allTextContents()
    assert.deepEqual(await page.locator(".toc a").allTextContents(), ["Playground", ...sections])
    assert.deepEqual(sections.slice(0, 2), ["Installation", "Usage"])
    assert.deepEqual(sections.slice(-4), ["API reference", "Styling", "Keyboard", "Accessibility"])
    assert.match(
      await page.locator("#guide .snippet code").first().textContent(),
      new RegExp("^leno add " + slug + "( |$)"),
    )
    await page.locator("#unfold").click()
    assert.ok(await first.evaluate((el) => el.isConnected))
  }
})

test("menu selection, size, disabled and reset operate on Rune state", async (t) => {
  const page = await open(t)
  const stage = page.locator("[data-rune-a11y]")
  const canvas = page.locator("#rune-preview")
  const trigger = (name) => stage.getByRole("button", { name: "View, " + name })
  await trigger("List").waitFor({ state: "attached" })
  await canvas.click()
  await stage.getByRole("menuitemradio", { name: "Grid" }).waitFor({ state: "attached" })
  await page.keyboard.press("Home")
  await page.keyboard.press("ArrowDown")
  await page.keyboard.press("Enter")
  await trigger("Grid").waitFor({ state: "attached" })
  await page.locator("#compact").click()
  await page.locator(".props").getByRole("switch", { name: "disabled" }).check()
  await stage.locator('[aria-disabled="true"]').first().waitFor({ state: "attached" })
  await canvas.click()
  assert.equal(await stage.getByRole("menu").count(), 0)
  await page.locator(".props").getByRole("switch", { name: "disabled" }).uncheck()
  await trigger("Grid").waitFor({ state: "attached" })
  await canvas.hover()
  await page.locator("#reset").click()
  await trigger("List").waitFor({ state: "attached" })
  assert.equal(await page.locator("#regular").getAttribute("aria-pressed"), "true")
})

test("Tab passes between the Rune editor, clear action and page controls", async (t) => {
  const page = await open(t, "input")
  await waitForPreview(page, "input")
  const canvas = page.locator("#rune-preview")
  const clear = page.locator("[data-rune-a11y]").getByRole("button", { name: "Clear name" })
  const focused = (selector) => page.locator(selector + ":focus").waitFor({ state: "attached" })
  await canvas.click()
  await focused("textarea")
  await page.keyboard.press("Tab")
  await focused("#reset")
  await page.keyboard.press("Shift+Tab")
  await focused("textarea")
  await page.keyboard.type("Roadmap")
  await clear.waitFor({ state: "attached" })
  await page.keyboard.press("Tab")
  await focused("#rune-preview")
  await page.keyboard.press("Enter")
  await clear.waitFor({ state: "detached" })
  await focused("textarea")
  assert.equal(await page.locator("textarea:focus").inputValue(), "")
  await page.keyboard.press("Shift+Tab")
  await focused("#gpui-link")
  await page.keyboard.press("Tab")
  await focused("textarea")
})

test("mobile search, source, theming and keyboard dismissal", async (t) => {
  const page = await open(t)
  await page.setViewportSize({ width: 375, height: 812 })
  await page.locator("#scheme").click()
  await page.locator("#search").click()
  await page.locator("#search-dialog").getByRole("combobox").fill("popov")
  await page.keyboard.press("Enter")
  await page.getByRole("heading", { name: "Popover" }).waitFor()
  await page.locator("#unfold").click()
  await page.locator("#file").selectOption("adapter")
  await page.locator("#source pre").filter({ hasText: "pub fn new" }).waitFor()
  await page.locator("#unfold").click()
  await page
    .locator("[data-rune-a11y]")
    .getByRole("button", { name: "Sharing options" })
    .waitFor({ state: "attached" })
  await page.locator("#rune-preview").click()
  await page.locator("[data-rune-a11y]").getByRole("dialog").waitFor({ state: "attached" })
  await page.keyboard.press("Escape")
  await page.locator("[data-rune-a11y]").getByRole("dialog").waitFor({ state: "detached" })
  assert.equal(await page.locator("html").getAttribute("data-theme"), "dark")
  assert.equal(await page.evaluate(() => document.body.scrollWidth), 375)
  await page.locator("#menu").click()
  await page.locator('#list a[href="/components/rune/input"]').click()
  await page.locator("[data-rune-a11y]").getByRole("textbox").waitFor({ state: "attached" })
  await page.locator("#rune-preview").click()
  await page.keyboard.type("Gallery")
  await page
    .locator("[data-rune-a11y]")
    .getByRole("button", { name: "Clear name" })
    .waitFor({ state: "attached" })
})

test("small screens keep the last dropdown item inside its panel at both densities", async (t) => {
  const page = await open(t)
  await page.setViewportSize({ width: 320, height: 730 })
  const canvas = page.locator("#rune-preview")
  const stage = page.locator("[data-rune-a11y]")
  await stage.getByRole("button", { name: "View, List" }).waitFor({ state: "attached" })
  for (const size of ["regular", "compact"]) {
    await page.locator("#" + size).click()
    await canvas.click()
    const menu = stage.getByRole("menu")
    const row = menu.getByRole("menuitemradio", { name: "Gallery" })
    await row.waitFor({ state: "attached" })
    const bounds = await canvas.boundingBox()
    const panel = await menu.boundingBox()
    const item = await row.boundingBox()
    assert.ok(item.y + item.height <= panel.y + panel.height + 1)
    assert.ok(panel.y + panel.height <= bounds.y + bounds.height + 1)
    await page.mouse.click(item.x + item.width / 2, item.y + item.height / 2)
    await menu.waitFor({ state: "detached" })
    await stage.getByRole("button", { name: "View, Gallery" }).waitFor({ state: "attached" })
  }
})

test("reading and copying source fits the page across responsive breakpoints", async (t) => {
  const page = await open(t, "input")
  await page.locator("#unfold").click()
  await page.locator("#file").selectOption("adapter")
  await page.locator("#source.open pre").waitFor()
  for (const width of [320, 375, 414, 767, 768, 820, 1024, 1264, 1376, 1536]) {
    await page.setViewportSize({ width, height: 810 })
    const issues = await page.evaluate(() =>
      [
        ...document.querySelectorAll(
          "body, .top, .intro, #guide, #source pre, #source .line, .table-wrap, .props",
        ),
      ]
        .filter((el) => el.scrollWidth > el.clientWidth + 1)
        .map((el) => [el.className || el.tagName, el.scrollWidth, el.clientWidth]),
    )
    assert.deepEqual(
      issues,
      [],
      "Overflow at " + width + "px: " + JSON.stringify(issues.slice(0, 4)),
    )
  }
  await page.evaluate(() => {
    Object.defineProperty(navigator, "clipboard", {
      value: {
        writeText(text) {
          window.copied = text
        },
      },
    })
  })
  await page.locator("#copy-page").click()
  await page.waitForFunction(() => window.copied)
  assert.match(await page.evaluate(() => window.copied), /pub fn input\(/)
  assert.match(await page.evaluate(() => window.copied), /## API reference/)
  await page.locator('#guide footer a[href="/docs/installation"]').click()
  await page.waitForURL("**/docs/installation")
  const manifests = page.locator('#guide pre[aria-label="Cargo.toml"]')
  await manifests.first().waitFor()
  const setup = (await manifests.allTextContents()).join("\n")
  assert.match(setup, /^leno-rune = /m)
  assert.doesNotMatch(setup, /patch/)
})

test("confirmation fits a narrow canvas and handles outside presses, Cancel, and Discard", async (t) => {
  const page = await open(t, "alert-dialog")
  await page.setViewportSize({ width: 320, height: 730 })
  const canvas = page.locator("#rune-preview")
  const stage = page.locator("[data-rune-a11y]")
  const trigger = stage.getByRole("button", { name: "Discard draft" })
  await trigger.waitFor({ state: "attached" })
  for (const size of ["regular", "compact"]) {
    await page.locator("#" + size).click()
    await canvas.click()
    const modal = stage.getByRole("alertdialog")
    await modal.waitFor({ state: "attached" })
    const frame = await canvas.boundingBox()
    const box = await modal.boundingBox()
    assert.ok(box.x >= frame.x + 10 && box.x + box.width <= frame.x + frame.width - 10)
    await canvas.click({ position: { x: 6, y: 6 } })
    assert.equal(await modal.count(), 1)
    await page.keyboard.press("Escape")
    await modal.waitFor({ state: "detached" })
    for (const name of ["Cancel", "Discard"]) {
      await canvas.click()
      const action = modal.getByRole("button", { name, exact: true })
      await action.waitFor({ state: "attached" })
      const button = await action.boundingBox()
      await page.mouse.click(button.x + button.width / 2, button.y + button.height / 2)
      await modal.waitFor({ state: "detached" })
      if (name === "Cancel") await trigger.waitFor({ state: "attached" })
    }
    await stage.getByRole("button", { name: "Restore draft" }).waitFor({ state: "attached" })
    await canvas.click()
    await trigger.waitFor({ state: "attached" })
    await page.locator("#scheme").click()
  }
})

test("choice labels toggle their control while adjacent whitespace stays inert", async (t) => {
  const page = await open(t, "switch")
  const tree = page.locator("[data-rune-a11y]")
  for (const [slug, name] of [
    ["switch", "Auto-save"],
    ["checkbox", "Documents"],
  ]) {
    await page.locator('#list a[data-slug="' + slug + '"]').evaluate((link) => link.click())
    await waitForPreview(page, slug)
    const control = tree.getByRole(slug, { name, exact: true })
    const checked = await control.getAttribute("aria-checked")
    const { x, y, width, height } = await control.boundingBox()
    const label = x + width - 6
    await page.mouse.click(label, y - 4)
    await page.mouse.click(x - 4, y + height / 2)
    assert.equal(await control.getAttribute("aria-checked"), checked)
    await page.mouse.click(label, y + height / 2)
    await control
      .and(tree.locator('[aria-checked="' + (checked === "false") + '"]'))
      .waitFor({ state: "attached" })
  }
})

test("a held Rune switch starts its slide on release in either direction", async (t) => {
  const page = await open(t, "switch")
  await waitForPreview(page, "switch")
  const control = page.locator("[data-rune-a11y]").getByRole("switch", { name: "Auto-save" })
  const { x, y, height } = await control.boundingBox()
  await page.mouse.move(x + 15, y + height / 2)
  for (const on of [false, true]) {
    await page.mouse.down()
    await page.waitForTimeout(250)
    assert.equal(await control.getAttribute("aria-checked"), String(!on))
    const trace = page.locator("#rune-preview").evaluate(
      (canvas, { x, y }) => {
        const rect = canvas.getBoundingClientRect()
        const left = Math.round(x - rect.left)
        const top = Math.round(y - rect.top)
        const ctx = canvas.getContext("2d")
        return new Promise((resolve) => {
          const positions = []
          const start = performance.now()
          function sample() {
            const row = ctx.getImageData(left, top, 32, 1).data
            const thumb = []
            for (let i = 1; i < 31; i++) {
              if (row[4 * i] > 242) thumb.push(i)
            }
            if (thumb.length) positions.push((thumb[0] + thumb.at(-1)) / 2)
            if (performance.now() - start < 400) requestAnimationFrame(sample)
            else resolve(positions)
          }
          sample()
        })
      },
      { x, y: y + height / 2 },
    )
    await page.mouse.up()
    const positions = await trace
    assert.equal(await control.getAttribute("aria-checked"), String(on))
    assert.ok(
      positions.some((p) => p > 11 && p < 20),
      "thumb skipped the middle: " + positions,
    )
    assert.ok(on ? positions.at(-1) > 21 : positions.at(-1) < 10)
  }
})
