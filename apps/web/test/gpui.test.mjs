import { test } from "node:test"
import assert from "node:assert/strict"
import { components } from "../plugins/catalog.ts"
import { setup } from "./browser.mjs"

test("GPUI reuses one canvas across all controls and loads GPUI example code", async (t) => {
  const { page, errors } = await setup(t)
  const downloads = []
  page.on("request", (request) => {
    const { pathname } = new URL(request.url())
    if (pathname.endsWith(".wasm")) downloads.push(pathname.split("/").at(-1))
  })
  await page.setViewportSize({ width: 320, height: 812 })
  await page.goto("http://leno.localhost/components/gpui")
  await page.locator("#guide a").first().waitFor()
  assert.deepEqual(downloads, [])
  await page.locator("#guide").getByText("Button", { exact: true }).click()
  const frame = page.locator("#gpui-preview")
  await page.locator('#gpui-preview[data-component="button"]').waitFor({ timeout: 20000 })
  const first = await frame.elementHandle()
  const canvas = page.frameLocator("#gpui-preview").locator("canvas")
  await canvas.waitFor()
  for (const { slug } of components) {
    await page.locator('#list a[data-slug="' + slug + '"]').evaluate((link) => link.click())
    await page.locator('#gpui-preview[data-component="' + slug + '"]').waitFor()
    assert.equal(await frame.evaluate((el, first) => el === first, first), true)
    assert.equal(await canvas.count(), 1)
    assert.match(
      await page.locator('#guide .snippet[data-label="Rust"] code').first().innerText(),
      /use crate::ui::/,
    )
    assert.equal(await page.evaluate(() => document.body.scrollWidth), 320)
  }
  await page.locator("#unfold").click()
  await page.locator("#file").selectOption("adapter")
  await page
    .locator("#source code")
    .filter({ hasText: "use gpui::" })
    .waitFor({ state: "attached" })
  assert.deepEqual(downloads, ["gpui_bg.wasm"])
  assert.deepEqual(errors, [])
})

test("GPUI switch commits changes, resets and blocks clicks while disabled", async (t) => {
  const { page, errors } = await setup(t)
  await page.emulateMedia({ reducedMotion: "reduce" })
  await page.goto("http://leno.localhost/components/gpui/switch")
  await page.locator('#gpui-preview[data-component="switch"]').waitFor({ timeout: 20000 })
  const frame = page.locator("#gpui-preview")
  const settled = async () => {
    const { x, y, width, height } = await frame.boundingBox()
    const shot = () =>
      page.screenshot({
        clip: { x: x + width / 2 - 76, y: y + height / 2 - 22, width: 152, height: 44 },
      })
    let last = await shot()
    for (let i = 0; i < 12; i++) {
      const next = await shot()
      if (last.equals(next)) return next
      last = next
    }
    assert.fail("GPUI did not settle")
  }
  const initial = await settled()
  await frame.hover()
  assert.ok(!initial.equals(await settled()), "hover must reach the switch")
  await page.mouse.move(0, 0)
  assert.ok(initial.equals(await settled()), "leaving the iframe must clear the hover")
  await page.frameLocator("#gpui-preview").locator("canvas").click()
  await page.mouse.move(0, 0)
  assert.ok(!initial.equals(await settled()), "switch must toggle")
  await frame.hover()
  await page.locator("#reset").click()
  assert.ok(initial.equals(await settled()), "reset must restore the original value")
  await page.locator("#compact").click()
  await page.locator(".props").getByRole("switch", { name: "disabled" }).check()
  const disabled = await settled()
  assert.ok(!initial.equals(disabled))
  await page.frameLocator("#gpui-preview").locator("canvas").click()
  assert.ok(disabled.equals(await settled()))
  assert.deepEqual(errors, [])
})

test("GPUI retains the desktop arrow over a switch track and label after activation", async (t) => {
  const { page, errors } = await setup(t)
  await page.goto("http://leno.localhost/components/gpui/switch")
  await page.locator('#gpui-preview[data-component="switch"]').waitFor()
  const canvas = page.frameLocator("#gpui-preview").locator("canvas")
  await canvas.click()
  const { width, height } = await canvas.boundingBox()
  for (const offset of [-36, 16, 90]) {
    await canvas.hover({ position: { x: width / 2 + offset, y: height / 2 } })
    const cursor = await canvas.evaluate(async (el) => {
      await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)))
      return getComputedStyle(el).cursor
    })
    assert.ok(["default", "auto"].includes(cursor), cursor)
  }
  assert.deepEqual(errors, [])
})
