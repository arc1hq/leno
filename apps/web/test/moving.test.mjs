import assert from "node:assert/strict"
import test from "node:test"
import { setup, waitForPreview } from "./browser.mjs"

async function open(t, slug) {
  const { page, errors } = await setup(t, { reducedMotion: "reduce" })
  page.setDefaultTimeout(10000)
  await page.goto("http://leno.localhost/components/rune/" + slug)
  await waitForPreview(page, slug)
  await page.locator("#first-frame").waitFor({ state: "hidden" })
  const tree = page.locator("[data-rune-a11y]")
  const find = (role, name) => tree.getByRole(role, { name })
  const shown = (role, name) => find(role, name).first().waitFor({ state: "attached" })
  return { page, errors, find, shown }
}

/** Presses on one point and lets go over another, with moves in between. */
async function drag(page, [x, y], [right, bottom]) {
  await page.mouse.move(x, y)
  await page.mouse.down()
  for (let step = 1; step <= 8; step++) {
    await page.mouse.move(x + ((right - x) * step) / 8, y + ((bottom - y) * step) / 8)
    await page.evaluate(() => new Promise((resolve) => requestAnimationFrame(resolve)))
  }
  await page.mouse.up()
}

async function centerOf(locator) {
  const { x, y, width, height } = await locator.first().boundingBox()
  return [x + width / 2, y + height / 2]
}

test("a meeting moves to another day, and lunch stays free", async (t) => {
  const { page, errors, find, shown } = await open(t, "week-view")
  const planning = find("option", /^Planning, Monday/)
  const [x, y] = await centerOf(planning)
  const [next] = await centerOf(find("option", /^Report due/))
  await drag(page, [x, y], [next, y])
  await shown("option", "Planning, Tuesday 13 October 09:30 to 10:30")
  const [left, top] = await centerOf(find("option", /^Design review/))
  await drag(page, [left, top], [left, top + 60])
  await shown("group", "That overlaps lunch")
  assert.deepEqual(errors, [])
})

test("a board column takes cards up to its limit, and a vote moves none", async (t) => {
  const { page, errors, find, shown } = await open(t, "board")
  await page.mouse.click(...(await centerOf(find("button", "8 votes"))))
  await shown("button", "9 votes")
  const doing = find("list", /^Doing/)
  assert.equal(await doing.getByRole("listitem").count(), 1)
  for (const name of [/^Dark icons/, /^CSV export/]) {
    const { x, y } = await find("listitem", name).first().boundingBox()
    await drag(page, [x + 8, y + 8], await centerOf(find("listitem", /^Offline sync/)))
    await doing.getByRole("listitem").nth(1).waitFor({ state: "attached" })
  }
  assert.equal(await doing.getByRole("listitem").count(), 2)
  assert.deepEqual(errors, [])
})

test("an archived message comes back with Undo", async (t) => {
  const { page, errors, find, shown } = await open(t, "swipe-actions")
  const rows = find("button", /^Show actions/)
  const count = await rows.count()
  await page.mouse.click(...(await centerOf(rows)))
  await page.keyboard.press("ArrowRight")
  await page.keyboard.press("ArrowRight")
  await page.keyboard.press("Enter")
  await shown("button", "Undo")
  assert.equal(await rows.count(), count - 1)
  await page.mouse.click(...(await centerOf(find("button", "Undo"))))
  await rows.nth(count - 1).waitFor({ state: "attached" })
  assert.deepEqual(errors, [])
})

test("the canvas and the text field on it pass the keyboard to each other", async (t) => {
  const { page, errors, find, shown } = await open(t, "canvas")
  const typing = () => page.locator("textarea:focus").waitFor({ state: "attached" })
  const drawing = () => page.locator("#rune-preview:focus").waitFor({ state: "attached" })
  await page.mouse.click(...(await centerOf(find("option", "Photo"))))
  await drawing()
  for (let round = 0; round < 2; round++) {
    const [x, y] = await centerOf(find("option", "Caption"))
    await page.mouse.click(x, y + 12)
    await typing()
    await page.keyboard.press("End")
    await page.keyboard.type("!")
    await page.mouse.click(...(await centerOf(find("option", "Photo"))))
    await drawing()
  }
  assert.equal(await find("option", "Caption").count(), 1, "typing must not delete the item")
  await page.keyboard.press("Delete")
  await find("option", "Photo").waitFor({ state: "detached" })
  await page.keyboard.press("-")
  await shown("button", /^\d+%, zoom to 100%$/)
  assert.deepEqual(errors, [])
})
