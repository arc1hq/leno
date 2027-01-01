import assert from "node:assert/strict"
import test from "node:test"
import { mkdir, writeFile } from "node:fs/promises"
import { components } from "../plugins/catalog.ts"
import { setup, waitForPreview } from "./browser.mjs"

// Usage: npm run posters, or POSTERS=button,drawer npm run posters for these alone.
const only = process.env.POSTERS?.split(",")
const wanted = components.filter(({ slug }) => !only || only.includes(slug))

for (const framework of ["rune", "gpui"]) {
  test("capture the first paint for " + framework, async (t) => {
    const { page, errors } = await setup(t, { deviceScaleFactor: 2, reducedMotion: "reduce" })
    await page.route("**/posters/**", (route) => route.fulfill({ status: 204 }))
    const gpui = framework === "gpui"
    const path = "components/" + framework + "/"
    await page.goto("http://leno.localhost/" + path + "button")
    const stage = page.locator(".stage")
    await page.addStyleTag({ content: "#reset { visibility: hidden }" })
    for (const mode of ["light", "dark"]) {
      if (mode === "dark") await page.locator("#scheme").click()
      const dir = new URL("../public/posters/" + framework + "/" + mode + "/", import.meta.url)
      await mkdir(dir, { recursive: true })
      for (const { slug } of wanted) {
        await page.locator('#list a[data-slug="' + slug + '"]').evaluate((link) => link.click())
        if (gpui) await page.locator('#gpui-preview[data-component="' + slug + '"]').waitFor()
        else await waitForPreview(page, slug)
        await page.locator("#first-frame").waitFor({ state: "hidden" })
        await page.mouse.move(0, 0)
        const { x, y, width, height } = await stage.boundingBox()
        // The sizes of #first-frame in tray.css.
        const [w, h] = (await stage.evaluate((el) => el.classList.contains("tall")))
          ? [712, 408]
          : [408, 272]
        const clip = { x: x + (width - w) / 2, y: y + (height - h) / 2, width: w, height: h }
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
