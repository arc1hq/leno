import assert from "node:assert/strict"
import test from "node:test"
import { mkdir, writeFile } from "node:fs/promises"
import { components } from "../plugins/catalog.ts"
import { setup, waitForPreview } from "./browser.mjs"

for (const framework of ["rune", "gpui"]) {
  test("capture the first paint for " + framework, async (t) => {
    const { page, errors } = await setup(t, { deviceScaleFactor: 2, reducedMotion: "reduce" })
    await page.route("**/posters/**", (route) => route.fulfill({ status: 204 }))
    const gpui = framework === "gpui"
    const path = "components/" + framework + "/"
    await page.goto("http://leno.localhost/" + path + "button")
    const stage = page.locator(".stage")
    for (const mode of ["light", "dark"]) {
      if (mode === "dark") await page.locator("#scheme").click()
      const dir = new URL("../public/posters/" + framework + "/" + mode + "/", import.meta.url)
      await mkdir(dir, { recursive: true })
      for (const { slug } of components) {
        await page.locator('#list a[data-slug="' + slug + '"]').evaluate((link) => link.click())
        if (gpui) await page.locator('#gpui-preview[data-component="' + slug + '"]').waitFor()
        else await waitForPreview(page, slug)
        await page.locator("#first-frame").waitFor({ state: "hidden" })
        await page.mouse.move(0, 0)
        const { x, y, width, height } = await stage.boundingBox()
        const clip = { x: x + width / 2 - 204, y: y + height / 2 - 136, width: 408, height: 272 }
        await page.evaluate(
          () =>
            new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))),
        )
        let image = await page.screenshot({ clip })
        for (let i = 0; slug !== "spinner" && slug !== "skeleton"; i++) {
          const next = await page.screenshot({ clip })
          if (next.equals(image)) break
          assert.ok(i < 12, slug + " did not settle")
          image = next
        }
        assert.ok(image.length > 1800, slug + " is blank")
        await writeFile(new URL(slug + ".png", dir), image)
      }
    }
    assert.deepEqual(errors, [])
  })
}
