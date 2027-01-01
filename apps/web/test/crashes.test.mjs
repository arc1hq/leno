import assert from "node:assert/strict"
import test from "node:test"
import { components } from "../plugins/catalog.ts"
import { setup, waitForPreview } from "./browser.mjs"

// A panic in a renderer only shows in a browser, as an error on the page. Press and type all over.
const keys = ["ArrowDown", "ArrowRight", "Enter", "a", "Backspace", "Escape", "Escape"]
const groups = 4

for (const kit of ["rune", "gpui"]) {
  for (let group = 0; group < groups; group++) {
    const wanted = components.filter((_, at) => at % groups === group)
    test(`presses and keys crash no preview in ${kit}, part ${group + 1}`, async (t) => {
      const { page, errors } = await setup(t, { reducedMotion: "reduce" })
      await page.setViewportSize({ width: group % 2 ? 320 : 1376, height: 940 })
      await page.goto(`http://leno.localhost/components/${kit}/button`)
      const stage = page.locator(`#${kit}-preview`)
      for (const { slug } of wanted) {
        await page.locator(`#list a[data-slug="${slug}"]`).evaluate((link) => link.click())
        if (kit === "gpui") await page.locator(`#gpui-preview[data-component="${slug}"]`).waitFor()
        else await waitForPreview(page, slug)
        const { x, y, width, height } = await stage.boundingBox()
        for (const down of [0.18, 0.5, 0.8]) {
          for (const across of [0.15, 0.4, 0.6, 0.85]) {
            await page.mouse.click(x + width * across, y + height * down)
            await page.waitForTimeout(40)
          }
          for (const key of keys) await page.keyboard.press(key)
        }
        await page.waitForTimeout(60)
        assert.deepEqual(errors, [], slug)
      }
    })
  }
}
