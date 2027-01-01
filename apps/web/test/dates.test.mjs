import assert from "node:assert/strict"
import test from "node:test"
import { setup, waitForPreview } from "./browser.mjs"

async function ready(page, slug) {
  await waitForPreview(page, slug)
  await page.locator("#first-frame").waitFor({ state: "hidden" })
}

async function rune(t, slug, options) {
  const { page, errors } = await setup(t, {
    permissions: ["clipboard-read", "clipboard-write"],
    ...options,
  })
  page.setDefaultTimeout(7000)
  await page.goto("http://leno.localhost/components/rune/" + slug)
  await ready(page, slug)
  const tree = page.locator("[data-rune-a11y]")
  const click = async (left, top) => {
    const { x, y } = await page.locator("#rune-preview").boundingBox()
    await page.mouse.click(x + left, y + top)
  }
  const shows = (locator) => locator.first().waitFor({ state: "attached" })
  const gone = (locator) => locator.first().waitFor({ state: "detached" })
  return { page, errors, tree, click, shows, gone }
}

function part(tree, group, name, text) {
  const field = tree.getByRole("group", { name: group, exact: true })
  return field.getByRole("textbox", { name, exact: true }).getByText(text, { exact: true })
}

async function paste(page, text) {
  await page.evaluate((text) => navigator.clipboard.writeText(text), text)
  await page.keyboard.press("ControlOrMeta+v")
}

test("the calendar picks a range, one day or several, and refuses booked days in Rune", async (t) => {
  const { page, errors, tree, click, shows, gone } = await rune(t, "calendar")
  const day = (name) => tree.getByRole("gridcell", { name, exact: true })
  await shows(tree.getByRole("heading", { name: "November 2026" }))
  await shows(day("Thursday, October 22, 2026, unavailable"))
  await click(205, 210)
  await click(237, 242)
  await shows(day("Tuesday, October 6, 2026, start of range"))
  await shows(day("Wednesday, October 14, 2026, end of range"))

  await click(155, 62)
  await shows(tree.getByRole("radio", { name: "One day", checked: true }))
  await gone(day("Wednesday, October 14, 2026, end of range"))

  await click(380, 62)
  await shows(tree.getByRole("checkbox", { name: "Week numbers", checked: true }))
  await click(510, 62)
  await shows(day("Thursday, October 22, 2026"))

  await page.setViewportSize({ width: 320, height: 812 })
  await gone(tree.getByRole("heading", { name: "November 2026" }))
  assert.deepEqual(errors, [])
})

test("a period takes a preset and can be cleared in Rune", async (t) => {
  const { page, errors, tree, click, shows, gone } = await rune(t, "date-picker")
  const period = (name) => tree.getByRole("button", { name: "Period, " + name, exact: true })
  await shows(period("Oct 10, 2026 – Oct 16, 2026"))
  await click(150, 62)
  const popup = tree.getByRole("dialog")
  await shows(popup)
  await page.waitForTimeout(300)
  await click(80, 104)
  await gone(popup)
  await gone(period("Oct 10, 2026 – Oct 16, 2026"))
  await shows(tree.getByRole("button", { name: /^Period, Oct 16, 2026/ }))
  await click(330, 62)
  await gone(tree.getByRole("button", { name: "Clear the period" }))
  assert.deepEqual(errors, [])
})

test("a trip can be typed, pasted and picked, and says why it is refused in Rune", async (t) => {
  const { page, errors, tree, click, shows, gone } = await rune(t, "date-picker")
  await click(380, 62)
  await page.keyboard.type("1019202610212026", { delay: 20 })
  await shows(part(tree, "Arrival", "day", "19"))
  await shows(part(tree, "Departure", "day", "21"))

  await paste(page, "Nov 2 – Nov 5, 2026")
  await shows(part(tree, "Arrival", "month", "November"))
  await shows(part(tree, "Departure", "day", "5"))

  await page.keyboard.press("Alt+ArrowDown")
  const popup = tree.getByRole("dialog")
  await shows(popup)
  await page.keyboard.press("Escape")
  await gone(popup)

  await click(380, 62)
  await page.keyboard.type("10022026", { delay: 20 })
  await page.locator("#reset").focus()
  await shows(tree.getByText("Enter 10/16/2026 or later."))
  assert.deepEqual(errors, [])
})

test("dates and times change with the keyboard in Rune", async (t) => {
  const { page, errors, tree, shows } = await rune(t, "date-input")
  await page.locator("#gpui-link").focus()
  await page.keyboard.press("Tab")
  await page.keyboard.press("ArrowRight")
  await page.keyboard.press("ArrowUp")
  // The field with focus is the browser's own and not in the tree.
  await page.keyboard.press("ArrowRight")
  await shows(part(tree, "Due", "day", "31"))

  await page.goto("http://leno.localhost/components/rune/time-input")
  await ready(page, "time-input")
  await page.locator("#gpui-link").focus()
  await page.keyboard.press("Tab")
  await page.keyboard.type("0730p", { delay: 20 })
  await shows(part(tree, "Remind me at", "hour", "7"))
  await shows(part(tree, "Remind me at", "minute", "30"))
  await page.keyboard.press("ArrowLeft")
  await shows(part(tree, "Remind me at", "AM or PM", "PM"))
  assert.deepEqual(errors, [])
})

test("the wheels loop and skip the hour without pickups in Rune", async (t) => {
  const { page, errors, tree, shows } = await rune(t, "wheel-picker")
  await shows(tree.getByText("Pickup at 10:30 AM"))
  await page.locator("#gpui-link").focus()
  await page.keyboard.press("Tab")
  await page.keyboard.press("ArrowDown")
  await shows(tree.getByText("Pickup at 11:30 AM"))
  await page.keyboard.press("ArrowDown")
  await shows(tree.getByText("Pickup at 1:30 AM"))
  assert.deepEqual(errors, [])
})

test("the map stays usable behind the smallest drawer in Rune", async (t) => {
  const { page, errors, tree, click, shows, gone } = await rune(t, "drawer")
  const drawer = tree.getByRole("dialog", { name: "Places nearby" })
  const sizes = tree.getByRole("slider", { name: "Places nearby" })
  await click(50, 34)
  await shows(drawer)
  await page.waitForTimeout(700)
  const before = await page.locator("#rune-preview").screenshot()
  await click(405, 98)
  await page.waitForTimeout(300)
  assert.ok(!before.equals(await page.locator("#rune-preview").screenshot()))
  assert.equal(await drawer.count(), 1)

  const smallest = Number(await sizes.getAttribute("aria-valuenow"))
  const { x, y, width, height } = await page.locator("#rune-preview").boundingBox()
  const drag = async (from, to) => {
    await page.mouse.move(x + width / 2, y + from)
    await page.mouse.down()
    await page.mouse.move(x + width / 2, y + to, { steps: 8 })
    await page.mouse.up()
    await page.waitForTimeout(700)
  }
  await drag(height - 78, height - 240)
  assert.ok(Number(await sizes.getAttribute("aria-valuenow")) > smallest)
  await drag(height - 234, height - 5)
  await gone(drawer)
  assert.deepEqual(errors, [])
})

test("GPUI takes typed and pasted dates and keeps the map usable", async (t) => {
  const { page, errors } = await setup(t, {
    reducedMotion: "reduce",
    permissions: ["clipboard-read", "clipboard-write"],
  })
  const frame = page.locator("#gpui-preview")
  const show = async (slug) => {
    await page.goto("http://leno.localhost/components/gpui/" + slug)
    await page.locator(`#gpui-preview[data-component="${slug}"]`).waitFor({ timeout: 20000 })
    const { x, y } = await frame.boundingBox()
    return {
      click: (left, top) => page.mouse.click(x + left, y + top),
      // The next picture of this part that differs from the last one.
      change: async (last, [left, top, width, height]) => {
        for (let i = 0; i < 40; i++) {
          const clip = { x: x + left, y: y + top, width, height }
          const image = await page.screenshot({ clip })
          if (!last || !last.equals(image)) return image
          await page.waitForTimeout(50)
        }
        assert.fail(slug + " did not change")
      },
    }
  }
  const field = [370, 48, 220, 26]
  let { click, change } = await show("date-picker")
  let image = await change(null, field)
  await click(380, 62)
  image = await change(image, field)
  await page.keyboard.type("1019202610212026", { delay: 20 })
  image = await change(image, field)
  await page.waitForTimeout(300)
  image = await change(null, field)
  await paste(page, "Nov 2 – Nov 5, 2026")
  await change(image, field)

  ;({ click, change } = await show("drawer"))
  const pin = [350, 84, 110, 28]
  image = await change(null, pin)
  await click(50, 34)
  await page.waitForTimeout(500)
  await click(405, 98)
  await page.mouse.move(0, 0)
  await change(image, pin)
  assert.deepEqual(errors, [])
})
