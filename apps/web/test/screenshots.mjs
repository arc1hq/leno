import assert from "node:assert/strict"
import test from "node:test"
import { existsSync } from "node:fs"
import { mkdir, readFile, writeFile } from "node:fs/promises"
import { components } from "../plugins/catalog.ts"
import { setup, waitForPreview } from "./browser.mjs"

// Usage: npm run screenshots, or SCREENSHOTS=button,drawer npm run screenshots for these alone.
const only = process.env.SCREENSHOTS?.split(",")
const wanted = components.filter(({ slug }) => !only || only.includes(slug))

// These never hold still, even with reduced motion, so their images are kept for a person to check.
const moving = ["skeleton", "spinner"]
// These open under the pointer and close when it leaves.
const hovered = ["tooltip", "hover-card"]
// Uploads move on in these, unless the reader wants less motion.
const uploads = ["composer", "file-input"]
// These scroll sideways on a narrow screen.
const wide = ["week-view", "board"]
const opens = ({ slug, group }) =>
  group === "Overlays" || ["select", "command", "toast", "menubar"].includes(slug)

async function capture(canvas, path, slug) {
  if (moving.includes(slug)) return canvas.screenshot({ path })
  let last = await canvas.screenshot()
  for (let attempt = 0; attempt < 24; attempt++) {
    const image = await canvas.screenshot({ path })
    if (last.equals(image)) return image
    last = image
  }
  assert.fail("Preview did not settle for " + path)
}

async function openPreview(page, canvas, slug) {
  const { x, y, width, height } = await canvas.boundingBox()
  if (slug === "toast") return page.mouse.click(x + width / 2 - 30, y + height / 2)
  if (slug === "menubar") return page.mouse.click(x + width / 2 - 45, y + height / 2)
  // The map of the drawer has its buttons at the top left.
  if (slug === "drawer") return page.mouse.click(x + 120, y + 34)
  if (slug === "context-menu") return canvas.click({ button: "right" })
  if (!hovered.includes(slug)) return canvas.click()
  const closed = await canvas.screenshot()
  await page.mouse.move(x + width / 2 - 30, y + height / 2)
  await page.waitForTimeout(1200)
  assert.ok(!closed.equals(await canvas.screenshot()), slug + " did not open")
}

async function compare(canvas, image, name) {
  const file = new URL("./baselines/" + name + ".png", import.meta.url)
  const update = process.env.UPDATE_SCREENSHOTS
  if (update === "1" || (update === "new" && !existsSync(file))) {
    await mkdir(new URL(".", file), { recursive: true })
    await writeFile(file, image)
    return
  }
  const expected = await readFile(file)
  if (image.equals(expected)) return
  const result = await canvas.evaluate(
    async (_, sources) => {
      const [a, b] = await Promise.all(
        sources.map(async (data) => {
          const blob = new Blob([Uint8Array.from(atob(data), (c) => c.charCodeAt(0))], {
            type: "image/png",
          })
          return createImageBitmap(blob)
        }),
      )
      if (a.width !== b.width || a.height !== b.height) return "canvas dimensions changed"
      const ctx = new OffscreenCanvas(a.width, a.height).getContext("2d", {
        willReadFrequently: true,
      })
      const pixels = (bitmap) => {
        ctx.clearRect(0, 0, a.width, a.height)
        ctx.drawImage(bitmap, 0, 0)
        return ctx.getImageData(0, 0, a.width, a.height).data
      }
      const left = pixels(a)
      const right = pixels(b)
      let changed = 0
      for (let i = 0; i < left.length; i += 4) {
        for (let channel = i; channel < i + 4; channel++) {
          if (Math.abs(left[channel] - right[channel]) > 12) {
            changed++
            break
          }
        }
      }
      return changed > 32 ? changed + " pixels changed" : null
    },
    [expected.toString("base64"), image.toString("base64")],
  )
  assert.equal(
    result,
    null,
    name + " · " + result + ". Inspect target/web-screenshots/" + name + ".png",
  )
}

for (const [variant, width, dark] of [
  ["desktop", 1376, false],
  ["mobile", 320, false],
  ["compact-dark", 375, true],
]) {
  test("GPUI preview bounds and screenshots on " + variant, async (t) => {
    const { page, errors } = await setup(t, { reducedMotion: "reduce" })
    const directory = "../../target/web-screenshots/gpui/" + variant
    const frame = page.locator("#gpui-preview")
    const canvas = page.frameLocator("#gpui-preview").locator("canvas")
    await page.setViewportSize({ width, height: width > 768 ? 940 : 812 })
    await page.goto("http://leno.localhost/components/gpui/button")
    if (dark) await page.locator("#scheme").click()
    for (const { slug, group } of wanted) {
      // A pointer that rests where the next trigger appears opens it too early.
      await page.mouse.move(0, 0)
      await page.locator('#list a[data-slug="' + slug + '"]').evaluate((link) => link.click())
      await page.locator('#gpui-preview[data-component="' + slug + '"]').waitFor()
      if (dark) await page.locator("#compact").click()
      await canvas.evaluate(
        () => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))),
      )
      const overlay = opens({ slug, group })
      const closed = overlay ? await frame.screenshot() : null
      if (overlay) await openPreview(page, canvas, slug)
      if (!hovered.includes(slug)) await page.mouse.move(0, 0)
      const image = await capture(frame, directory + "/" + slug + ".png", slug)
      assert.equal(await page.evaluate(() => document.body.scrollWidth), width, slug)
      const { width: w, height: h } = await frame.boundingBox()
      const viewport = await canvas.evaluate((el) => [el.clientWidth, el.clientHeight])
      assert.deepEqual(viewport, [Math.round(w), Math.round(h)], slug)
      if (!moving.includes(slug)) await compare(frame, image, "gpui/" + variant + "/" + slug)
      if (overlay) {
        assert.ok(!closed.equals(image), slug + " did not open")
        await page.keyboard.press("Escape")
      }
    }
    assert.deepEqual(errors, [])
  })

  test("Rune preview bounds and screenshots on " + variant, async (t) => {
    const { page, errors } = await setup(t)
    const directory = "../../target/web-screenshots/" + variant
    const canvas = page.locator("#rune-preview")
    const tree = page.locator("[data-rune-a11y]")
    page.setDefaultTimeout(6000)
    await page.setViewportSize({ width, height: width > 768 ? 940 : 812 })
    await page.goto("http://leno.localhost/components/rune/button")
    if (dark) await page.locator("#scheme").click()
    await tree.getByRole("button").waitFor({ state: "attached" })
    for (const { slug, group } of wanted) {
      // A pointer that rests where the next trigger appears opens it too early.
      await page.mouse.move(0, 0)
      await page.emulateMedia({ reducedMotion: uploads.includes(slug) ? "reduce" : null })
      await page.locator('#list a[data-slug="' + slug + '"]').evaluate((link) => link.click())
      await page
        .locator('#guide .snippet[data-label="Rust"] code')
        .first()
        .filter({ hasText: "use crate::ui::" })
        .waitFor()
      await waitForPreview(page, slug)
      if (dark) await page.locator("#compact").click()
      const overlay = opens({ slug, group })
      if (overlay) {
        await openPreview(page, canvas, slug)
      }
      // Rune's DOM mirror leaves out tooltips. Their text is the trigger's description.
      if (overlay && slug !== "tooltip") {
        await tree
          .locator('[role="listbox"],[role="menu"],[role="dialog"],[role="alertdialog"],section,[aria-label="Grace Hopper"]:not(button)')
          .first()
          .waitFor({ state: "attached" })
      }
      if (!hovered.includes(slug)) await page.mouse.move(0, 0)
      await page.evaluate(() => document.fonts.ready)
      const image = await capture(canvas, directory + "/" + slug + ".png", slug)
      const overflow = await tree.evaluate((root, sideways) => {
        const stage = root.getBoundingClientRect()
        return [...root.querySelectorAll("*")]
          .filter((el) => {
            const b = el.getBoundingClientRect()
            const scrollContent = el.closest("[data-rune-scroll-content]")

            return (
              b.width > 0 &&
              b.height > 0 &&
              ((!(sideways && scrollContent) && (b.x < stage.x - 1 || b.right > stage.right + 1)) ||
                (!scrollContent && (b.y < stage.y - 1 || b.bottom > stage.bottom + 1)))
            )
          })
          .map((el) => el.getAttribute("role") || el.tagName)
      }, wide.includes(slug))
      assert.deepEqual(overflow, [], slug + " exceeds its canvas")
      assert.equal(await page.evaluate(() => document.body.scrollWidth), width, slug)
      if (!moving.includes(slug)) await compare(canvas, image, variant + "/" + slug)
      if (overlay) {
        await page.screenshot({ path: directory + "/" + slug + "-page.png" })
        await page.keyboard.press("Escape")
      }
    }
    assert.deepEqual(errors, [])
  })
}
