import { test } from "node:test"
import assert from "node:assert/strict"
import { setup, waitForPreview } from "./browser.mjs"

async function opener(t, options) {
  const { page, errors } = await setup(t, { reducedMotion: "reduce", ...options })
  page.setDefaultTimeout(10000)
  const tree = page.locator("[data-rune-a11y]")
  const open = async (slug) => {
    await page.goto("http://leno.localhost/components/rune/" + slug)
    await waitForPreview(page, slug)
    await page.locator("#first-frame").waitFor({ state: "hidden" })
  }
  // Nothing in this tree takes the pointer, so click where the element is drawn.
  const press = async (role, name, clickCount = 1) => {
    const box = await tree.getByRole(role, { name, exact: true }).first().boundingBox()
    await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2, { clickCount })
  }
  const shows = (text) => tree.getByText(text, { exact: true }).first().waitFor({ state: "attached" })
  return { page, errors, tree, open, press, shows }
}

test("a score, a color and a title change by pointer and by typing in Rune", async (t) => {
  const { page, errors, tree, open, press, shows } = await opener(t)
  await open("rating")
  await shows("Great")
  const stars = tree.getByRole("slider", { name: "Your rating" })
  const { x, y, width, height } = await stars.boundingBox()
  await page.mouse.click(x + width * 0.27, y + height / 2)
  await shows("Fair")
  await page.keyboard.press("End")
  await shows("Excellent")
  assert.equal(await stars.getAttribute("aria-valuenow"), "5")

  await open("color-picker")
  await press("radio", "Green")
  await tree.getByRole("radio", { name: "Green", checked: true }).waitFor({ state: "attached" })
  await press("button", "Color value")
  await page.keyboard.press("ControlOrMeta+a")
  await page.keyboard.type("oklch(0.6231 0.188 259.81)")
  await page.keyboard.press("Enter")
  await page.waitForFunction(() => document.activeElement.value === "#3b82f6")
  await page.keyboard.press("ControlOrMeta+a")
  await page.keyboard.type("blurple")
  await page.keyboard.press("Enter")
  await shows("Enter a color, such as #3b82f6")

  await open("editable")
  await press("button", "Title", 2)
  await page.waitForFunction(() => document.activeElement.value === "Garden plan")
  await page.keyboard.press("ControlOrMeta+a")
  await page.keyboard.press("Backspace")
  await page.keyboard.press("Enter")
  await page.waitForFunction(() => document.activeElement.getAttribute("aria-invalid") === "true")
  await page.keyboard.type("Roof plan")
  await page.keyboard.press("Enter")
  await page.waitForFunction(() => document.activeElement.id === "rune-preview")
  await press("button", "Title", 2)
  await page.waitForFunction(() => document.activeElement.value === "Roof plan")
  assert.deepEqual(errors, [])
})

test("pages, steps and a parcel move on, also at phone width, in Rune", async (t) => {
  const { page, errors, tree, open, press, shows } = await opener(t)
  await open("pagination")
  await shows("INV-380")
  await press("button", "Page 24")
  await shows("INV-308")

  await open("timeline")
  await press("button", "Confirm delivery")
  await tree.getByRole("listitem", { name: "Delivered" }).waitFor({ state: "attached" })

  await open("stepper")
  const places = () =>
    tree.getByRole("button", { name: /^(Name|Link)$/ }).evaluateAll((items) =>
      items.map((item) => {
        const { left, top } = item.getBoundingClientRect()
        return [left, top]
      }),
    )
  const [name, link] = await places()
  assert.ok(name[1] === link[1] && name[0] < link[0], "the steps start in a row")
  await page.locator('#stepper-orientation [data-value="vertical"]').click()
  await page.waitForFunction(() => {
    const steps = [...document.querySelectorAll("[data-rune-a11y] button")]
    const [a, b] = ["Name", "Link"].map((name) =>
      steps.find((step) => step.textContent === name)?.getBoundingClientRect(),
    )
    return a && b && a.left === b.left && a.bottom <= b.top
  })
  await press("button", "Next")
  await press("button", "Finish")
  await shows("This link is taken. Next picks a free one.")

  await page.setViewportSize({ width: 360, height: 812 })
  await open("pagination")
  await shows("Page 6 of 24")
  await press("button", "Next")
  await shows("Page 7 of 24")
  await shows("INV-376")
  assert.deepEqual(errors, [])
})
