import { test } from "node:test"
import assert from "node:assert/strict"
import { setup } from "./browser.mjs"

const url = "http://leno.localhost/"

async function open(t, options) {
  const { page, errors } = await setup(t, options)
  t.after(() => assert.deepEqual(errors, []))
  page.setDefaultTimeout(8000)
  await page.goto(url)
  return page
}
const petals = (page) =>
  page.locator("[data-flower] path").evaluateAll((paths) =>
    paths
      .filter((path) => path.getBoundingClientRect().width > 5)
      .map((path) => (path.hasAttribute("data-outline") ? "line" : "full")),
  )
const until = async (page, expected) => {
  for (let tries = 0; tries < 60; tries++) {
    if ((await petals(page)).join() === expected.join()) return
    await page.waitForTimeout(50)
  }
  assert.deepEqual(await petals(page), expected)
}
const four = Array(4).fill("full")

test("the opening builds the page once per browser, and can be skipped and replayed", async (t) => {
  const page = await open(t)
  const skip = page.getByRole("button", { name: "Skip" })
  const replay = page.getByRole("button", { name: "Replay" })
  await skip.waitFor()
  await replay.waitFor()
  await until(page, four)
  await page.reload()
  await replay.waitFor()
  assert.equal(await skip.count(), 0)
  await until(page, four)
  const tab = await page.context().newPage()
  await tab.goto(url)
  await tab.getByRole("button", { name: "Replay" }).waitFor()
  assert.equal(await tab.getByRole("button", { name: "Skip" }).count(), 0)
  await tab.close()
  await replay.click()
  await skip.click()
  await replay.waitFor()
  await until(page, four)
  assert.equal(await page.getByRole("heading", { level: 1 }).innerText(), "Leno is a UI SDK for Rust")
  await page.waitForFunction(() =>
    document.querySelector('main a[href="/docs"]').checkVisibility({ opacityProperty: true }),
  )
})

test("the page is complete at once with less motion, and without JavaScript", async (t) => {
  for (const options of [{ reducedMotion: "reduce" }, { javaScriptEnabled: false }]) {
    const page = await open(t, options)
    assert.equal(await page.getByRole("button", { name: "Skip" }).count(), 0)
    assert.ok(await page.getByRole("link", { name: "Docs" }).isVisible())
    const source = page.getByRole("link", { name: "GitHub" })
    assert.equal(await source.getAttribute("href"), "https://github.com/arc1hq/leno")
    assert.ok(await page.getByText("For any renderer").isVisible())
    if (options.reducedMotion) assert.deepEqual(await petals(page), four)
    else {
      // The command can still be read, but nothing offers to copy it.
      assert.equal(await page.locator("button:visible:not([data-part=install]), input:visible").count(), 0)
      assert.equal(await page.locator("[data-part=install] svg:visible").count(), 0)
    }
    assert.ok(await page.getByText("cargo install leno-cli").isVisible())
  }
})

test("each control changes the logo, and a pulled petal springs back", async (t) => {
  const page = await open(t, { viewport: { width: 1000, height: 720 } })
  await page.keyboard.press("Escape")
  await page.getByRole("button", { name: "Replay" }).waitFor()
  assert.equal(await page.evaluate(() => document.documentElement.scrollHeight), 720)
  const width = () => page.locator("[data-flower] path").first().evaluate((path) => path.getBoundingClientRect().width)
  const rest = await width()
  await page.getByRole("slider").focus()
  await page.keyboard.press("Home")
  await page.waitForFunction(
    (rest) => document.querySelector("[data-flower] path").getBoundingClientRect().width < rest * 0.7,
    rest,
  )
  await page.getByRole("radio", { name: "GPUI" }).check()
  await until(page, Array(4).fill("line"))
  assert.equal(await page.getByRole("link", { name: "Components" }).getAttribute("href"), "/components/gpui")
  await page.getByRole("radio", { name: "Rune" }).check()
  await page.keyboard.press("Shift+Tab")
  await page.keyboard.press("End")
  const add = page.getByRole("button", { name: "Add a petal" })
  for (let count = 5; count <= 8; count++) await add.click()
  await until(page, Array(8).fill("full"))
  await add.click()
  await until(page, four)
  await page.getByRole("switch").click()
  assert.equal(await page.locator("html").getAttribute("data-theme"), "dark")

  await page.waitForTimeout(1500)
  const middle = () =>
    page.locator("[data-flower] path").first().evaluate((path) => {
      const { x, y, width, height } = path.getBoundingClientRect()
      return { x: x + width / 2, y: y + height / 2 }
    })
  const from = await middle()
  await page.mouse.move(from.x, from.y)
  await page.mouse.down()
  await page.mouse.move(from.x + 60, from.y, { steps: 4 })
  await page.waitForTimeout(500)
  const pulled = await middle()
  assert.ok(pulled.x > from.x + 15, "moved " + (pulled.x - from.x))
  await page.mouse.up()
  await page.mouse.move(5, 700)
  await page.waitForTimeout(1500)
  assert.ok(Math.abs((await middle()).x - from.x) < 3)
})

test("the home page leads into the site without a reload and without opening the search", async (t) => {
  const page = await open(t, { viewport: { width: 320, height: 720 }, reducedMotion: "reduce" })
  await page.getByRole("switch").waitFor()
  assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), 320)
  await page.evaluate(() => (window.same = true))
  await page.keyboard.press("/")
  for (const name of ["Docs", "Components"]) {
    await page.getByRole("link", { name, exact: true }).click()
    await page.locator("#list").waitFor({ state: "attached" })
    assert.equal(await page.locator("#search-dialog").count(), 0)
    await page.getByRole("link", { name: "Leno home" }).click()
    await page.getByRole("switch").waitFor()
  }
  assert.equal(await page.evaluate(() => window.same), true)
})

const letters = async (page) => {
  const { x, y, width, height } = await page.locator("h1").boundingBox()
  const clip = { x: x - 10, y: y - 30, width: width + 20, height: height + 60 }
  return (await page.screenshot({ clip })).toString("base64")
}

test("the title can be pulled and splashed, and comes to rest as it was", async (t) => {
  const page = await open(t, { viewport: { width: 1000, height: 720 } })
  await page.getByRole("button", { name: "Skip" }).waitFor()
  await page.keyboard.press("Escape")
  await page.getByRole("button", { name: "Replay" }).waitFor()
  await page.mouse.move(5, 700)
  await page.waitForTimeout(2500)
  const rest = await letters(page)
  assert.equal(await letters(page), rest)
  const { x, y, width, height } = await page.locator("h1").boundingBox()
  const [middle, line] = [x + width / 2, y + height / 2]
  await page.mouse.move(middle, line)
  await page.mouse.down()
  await page.mouse.move(middle + 20, line - 60, { steps: 5 })
  await page.waitForTimeout(400)
  assert.notEqual(await letters(page), rest)
  await page.mouse.up()
  await page.mouse.click(middle, line)
  await page.waitForTimeout(60)
  assert.notEqual(await letters(page), rest)
  await page.mouse.move(5, 700)
  for (let tries = 0; tries < 60 && (await letters(page)) !== rest; tries++) await page.waitForTimeout(150)
  assert.equal(await letters(page), rest)
  // The slider and the framework change the logo only.
  await page.getByRole("slider").press("Home")
  await page.getByRole("radio", { name: "GPUI" }).check()
  await until(page, Array(4).fill("line"))
  await page.mouse.move(5, 700)
  for (let tries = 0; tries < 60 && (await letters(page)) !== rest; tries++) await page.waitForTimeout(150)
  assert.equal(await letters(page), rest)
  // A new size draws the letters again.
  await page.setViewportSize({ width: 360, height: 720 })
  await page.waitForTimeout(300)
  const ratio = await page.locator("canvas").evaluate((canvas) => canvas.width / canvas.clientWidth)
  assert.equal(ratio, 1)
})

test("without WebGL the page shows the same title and logo as plain elements", async (t) => {
  const page = await open(t, { args: ["--disable-3d-apis"] })
  await page.getByText("For any renderer").waitFor()
  await until(page, four)
  assert.equal(await page.locator("[data-ink]").count(), 0)
  assert.equal(await page.getByRole("button", { name: /Replay|Skip/ }).count(), 0)
  const color = await page.locator("h1").evaluate((title) => getComputedStyle(title).color)
  assert.doesNotMatch(color, /^rgba\(.*, 0\)$|transparent/)
  assert.ok(await page.getByText("For any renderer").isVisible())
})

test("a drop hangs from the top edge before any script has loaded", async (t) => {
  const { page } = await setup(t, {})
  let arrive
  const late = new Promise((resolve) => (arrive = resolve))
  await page.route(/\.js$/, async (route) => {
    await late
    await route.fallback()
  })
  await page.goto(url, { waitUntil: "commit" })
  const drop = page.locator("[data-drip]")
  await drop.waitFor()
  const title = await page.locator("h1").boundingBox()
  const { x, width } = await drop.boundingBox()
  assert.ok(x > title.x && x + width < title.x + title.width)
  assert.equal(await page.locator("h1").isVisible(), false)
  arrive()
  await page.getByRole("button", { name: "Replay" }).waitFor()
  assert.equal(await drop.isVisible(), false)
  assert.ok(await page.locator("h1").isVisible())
})

test("the opening can be skipped before the font is there", async (t) => {
  const { page, errors } = await setup(t, {})
  let arrive
  const late = new Promise((resolve) => (arrive = resolve))
  await page.route(/\.woff2/, async (route) => {
    await late
    await route.fallback()
  })
  await page.goto(url, { waitUntil: "commit" })
  await page.getByRole("button", { name: "Skip" }).waitFor()
  assert.deepEqual(await petals(page), [])
  await page.keyboard.press("Escape")
  await until(page, four)
  arrive()
  await page.locator("[data-ink]").waitFor()
  await page.getByRole("button", { name: "Replay" }).waitFor()
  assert.equal(await page.getByRole("button", { name: "Skip" }).count(), 0)
  assert.deepEqual(errors, [])
})

test("a click on the install command copies it", async (t) => {
  const page = await open(t, { permissions: ["clipboard-read", "clipboard-write"] })
  await page.getByRole("button", { name: "Replay" }).waitFor()
  await page.getByRole("button", { name: "Copy “cargo install leno-cli”" }).click()
  await page.getByText("Copied", { exact: true }).waitFor()
  assert.equal(await page.evaluate(() => navigator.clipboard.readText()), "cargo install leno-cli")
})
