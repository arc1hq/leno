import assert from "node:assert/strict"
import test from "node:test"
import { setup, waitForPreview } from "./browser.mjs"

async function chooseVariant(page, name) {
  await page.locator("#variant").click()
  await page.getByRole("option", { name, exact: true }).click()
}

test("playground controls fit a narrow screen and keyboard focus follows the selected segment", async (t) => {
  const { page, errors } = await setup(t)
  page.setDefaultTimeout(7000)
  await page.setViewportSize({ width: 320, height: 812 })
  await page.goto("http://leno.localhost/components/rune/button")
  await waitForPreview(page, "button")
  const props = page.locator(".props")
  const selected = (group) =>
    props.locator(group + ' [aria-pressed="true"]').getAttribute("data-value")
  const focused = () => page.evaluate(() => document.activeElement.dataset.value)
  const size = props.getByRole("group", { name: "Size" })
  assert.equal(
    await props.evaluate((panel) =>
      [...panel.querySelectorAll("button, [role=switch], [role=combobox]")]
        .filter((el) => el.getClientRects().length)
        .every((el) => {
          const { left, right } = el.getBoundingClientRect()
          const bounds = panel.getBoundingClientRect()
          return left >= bounds.left && right <= bounds.right
        }),
    ),
    true,
  )
  await size.getByRole("button", { name: "default" }).focus()
  await page.keyboard.press("ArrowLeft")
  assert.equal(await focused(), "lg")
  await page.keyboard.press("Space")
  assert.equal(await selected("#size"), "lg")
  await page.keyboard.press("Tab")
  assert.equal(await focused(), "none")
  await page.keyboard.press("End")
  await page.keyboard.press("Space")
  assert.equal(await selected("#button-icon"), "end")
  await page.keyboard.press("Tab")
  assert.equal(await page.evaluate(() => document.activeElement.ariaLabel), "loading")
  await page.keyboard.press("Space")
  await chooseVariant(page, "ghost")
  await page.locator("#rune-preview").hover()
  await page.locator("#reset").click()
  assert.equal(await selected("#size"), "default")
  assert.equal(await selected("#button-icon"), "none")
  assert.equal(await page.locator("#variant").innerText(), "default")
  assert.equal(
    await page.locator(".props").getByRole("switch", { name: "loading" }).isChecked(),
    false,
  )

  await page.locator('#list a[data-slug="tabs"]').evaluate((link) => link.click())
  await waitForPreview(page, "tabs")
  assert.equal(await page.locator("#variant").isVisible(), false)
  assert.equal(
    await page.locator(".props").getByRole("switch", { name: "loading" }).isVisible(),
    false,
  )
  await size.getByRole("button", { name: "default" }).focus()
  await page.keyboard.press("ArrowRight")
  assert.equal(await page.evaluate(() => document.activeElement.id), "compact")
  await page.keyboard.press("Shift+Tab")
  await page.keyboard.press("End")
  await page.keyboard.press("Space")
  assert.equal(await selected("#tabs-variant"), "line")
  assert.deepEqual(errors, [])
})

test("button and tab settings configure each WASM preview and its Rust snippet", async (t) => {
  const { page, errors } = await setup(t, { reducedMotion: "reduce" })
  page.setDefaultTimeout(12000)
  await page.goto("http://leno.localhost/components/rune/button")
  await waitForPreview(page, "button")
  await page.locator("#first-frame").waitFor({ state: "hidden" })
  const source = page.locator("#source code")
  const snapshot = async () => {
    await page.mouse.move(0, 0)
    await page.evaluate(
      () => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))),
    )
    const { x, y, width, height } = await page.locator(".stage").boundingBox()
    return page.screenshot({
      clip: { x: x + width / 2 - 120, y: y + height / 2 - 45, width: 240, height: 90 },
    })
  }
  await chooseVariant(page, "destructive")
  await page.locator('#size button[data-value="lg"]').click()
  await page.locator('#button-icon button[data-value="end"]').click()
  for (const name of ["rune", "gpui"]) {
    if (name === "gpui") {
      await page.locator("#gpui-link").click()
      await page.locator('#gpui-preview[data-component="button"]').waitFor()
    }
    const code = await source.textContent()
    assert.ok(code.includes("use crate::ui::"))
    assert.match(code, /ButtonSize::Lg/)
    assert.match(code, /ButtonKind::Danger/)
    assert.match(code, /button_with_trailing_icon/)
    assert.equal(await page.locator("#variant").innerText(), "destructive")
    const normal = await snapshot()
    await page.locator(".props").getByRole("switch", { name: "loading" }).check()
    assert.match(await source.textContent(), /Status::Busy/)
    const busy = await snapshot()
    assert.ok(!normal.equals(busy))
    await page.locator(".props").getByRole("switch", { name: "disabled" }).check()
    assert.match(await source.textContent(), /Status::Disabled/)
    assert.ok(!busy.equals(await snapshot()))
    await page.locator(".props").getByRole("switch", { name: "disabled" }).uncheck()
    await page.locator(".props").getByRole("switch", { name: "loading" }).uncheck()
    await chooseVariant(page, "ghost")
    assert.ok(!normal.equals(await snapshot()))
    await chooseVariant(page, "destructive")
  }
  await page.locator('#list a[data-slug="tabs"]').click()
  await page.locator('#gpui-preview[data-component="tabs"]').waitFor()
  const pill = await snapshot()
  await page.locator('#tabs-variant button[data-value="line"]').click()
  assert.match(await source.textContent(), /TabVariant::Line/)
  assert.ok(!pill.equals(await snapshot()))
  await page.locator("#rune-link").click()
  await waitForPreview(page, "tabs")
  await page.locator("#rune-preview").waitFor()
  assert.match(await source.textContent(), /TabVariant::Line/)
  const line = await snapshot()
  await page.locator('#tabs-variant button[data-value="pill"]').click()
  assert.ok(!line.equals(await snapshot()))
  assert.deepEqual(errors, [])
})

test("vertical tabs follow Up and Down and keep their layout across frameworks", async (t) => {
  const { page, errors } = await setup(t, { reducedMotion: "reduce" })
  page.setDefaultTimeout(10000)
  await page.setViewportSize({ width: 320, height: 812 })
  await page.goto("http://leno.localhost/components/rune/tabs")
  await waitForPreview(page, "tabs")
  await page.locator("#first-frame").waitFor({ state: "hidden" })
  const source = page.locator("#source code")
  const orientation = page.locator("#tabs-orientation")
  await orientation.locator('[data-value="vertical"]').click()
  assert.match(await source.textContent(), /Orientation::Vertical/)
  await page.waitForFunction(() => {
    const [first, second] = document.querySelectorAll('[data-rune-a11y] [role="tab"]')
    const a = first.getBoundingClientRect()
    const b = second.getBoundingClientRect()
    return a.left === b.left && a.bottom <= b.top && a.height > 0
  })
  const tree = page.locator("[data-rune-a11y]")
  const profile = tree.getByRole("tab", { name: "Profile" })
  const { x, y, width, height } = await profile.boundingBox()
  await page.mouse.click(x + width / 2, y + height / 2)
  for (const [key, name] of [
    ["ArrowDown", "Security"],
    ["ArrowUp", "Profile"],
  ]) {
    await page.keyboard.press(key)
    await tree.getByRole("tab", { name, selected: true }).waitFor({ state: "attached" })
  }
  await page.locator('#tabs-variant [data-value="line"]').click()
  await page.locator("#gpui-link").click()
  const frame = page.locator('#gpui-preview[data-component="tabs"]')
  await frame.waitFor()
  assert.equal(
    await orientation.locator('[aria-pressed="true"]').getAttribute("data-value"),
    "vertical",
  )
  assert.match(await source.textContent(), /Orientation::Vertical/)
  assert.match(await source.textContent(), /TabVariant::Line/)
  assert.equal(await page.evaluate(() => document.body.scrollWidth), 320)
  const vertical = await frame.screenshot()
  await orientation.locator('[data-value="horizontal"]').click()
  assert.match(await source.textContent(), /Orientation::Horizontal/)
  await page.evaluate(
    () => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))),
  )
  assert.ok(!vertical.equals(await frame.screenshot()))
  assert.deepEqual(errors, [])
})

test("a text area keeps line breaks and posts from the keyboard in both frameworks", async (t) => {
  const { page, errors } = await setup(t, { reducedMotion: "reduce" })
  page.setDefaultTimeout(12000)
  await page.goto("http://leno.localhost/components/rune/textarea")
  await waitForPreview(page, "textarea")
  await page.locator("#first-frame").waitFor({ state: "hidden" })
  const type = async () => {
    await page.keyboard.type("First")
    await page.keyboard.press("Enter")
    await page.keyboard.type("Second")
  }
  await page.locator("#rune-preview").click()
  await type()
  const editor = page.locator("textarea:focus")
  await page.waitForFunction(() => document.activeElement.value === "First\nSecond")
  await page.keyboard.press("ControlOrMeta+Enter")
  await page.waitForFunction(() => document.activeElement.value === "")
  assert.equal(await editor.count(), 1)

  await page.goto("http://leno.localhost/components/gpui/textarea")
  await page.locator('#gpui-preview[data-component="textarea"]').waitFor({ timeout: 20000 })
  await page.frameLocator("#gpui-preview").locator("canvas").click()
  await type()
  const value = (text) =>
    page.waitForFunction(
      (text) =>
        document.querySelector("#gpui-preview").contentDocument.querySelector("textarea").value ===
        text,
      text,
    )
  await value("First\nSecond")
  await page.keyboard.press("Control+Enter")
  await value("")
  assert.deepEqual(errors, [])
})

test("a slider follows the pointer past its end and steps back from the keyboard", async (t) => {
  const { page, errors } = await setup(t, { reducedMotion: "reduce" })
  page.setDefaultTimeout(12000)
  await page.goto("http://leno.localhost/components/rune/slider")
  await waitForPreview(page, "slider")
  await page.locator("#first-frame").waitFor({ state: "hidden" })
  const thumb = page.locator("[data-rune-a11y]").getByRole("slider").first()
  const value = (expected) =>
    page.waitForFunction(
      (expected) =>
        document.querySelector('[data-rune-a11y] [role="slider"]').ariaValueNow === expected,
      expected,
    )
  const { x, y, width, height } = await thumb.boundingBox()
  await page.mouse.move(x + width / 2, y + height / 2)
  await page.mouse.down()
  await page.mouse.move(x + 600, y + 80, { steps: 5 })
  await value("100")
  await page.mouse.up()
  await page.keyboard.press("ArrowLeft")
  await value("95")
  assert.deepEqual(errors, [])
})

test("disclosures, groups and scroll areas follow the pointer and the keyboard in Rune", async (t) => {
  const { page, errors } = await setup(t, { reducedMotion: "reduce" })
  page.setDefaultTimeout(12000)
  await page.goto("http://leno.localhost/components/rune/accordion")
  await waitForPreview(page, "accordion")
  await page.locator("#first-frame").waitFor({ state: "hidden" })
  const tree = page.locator("[data-rune-a11y]")
  const show = async (slug) => {
    await page.locator('#list a[data-slug="' + slug + '"]').evaluate((link) => link.click())
    await waitForPreview(page, slug)
  }
  const press = async (target) => {
    const { x, y, width, height } = await target.boundingBox()
    await page.mouse.click(x + width / 2, y + height / 2)
  }

  const later = "Can I add people later?"
  await press(tree.getByRole("button", { name: later }))
  await tree.getByRole("button", { name: later, expanded: true }).waitFor({ state: "attached" })
  assert.equal(await tree.getByRole("button", { expanded: true }).count(), 1)
  await page.keyboard.press("Enter")
  await tree.getByRole("button", { name: later, expanded: false }).waitFor({ state: "attached" })
  assert.equal(await tree.getByRole("button", { expanded: true }).count(), 0)

  await show("segmented-control")
  await press(tree.getByRole("radio", { name: "Day" }))
  await tree.getByRole("radio", { name: "Day", checked: true }).waitFor({ state: "attached" })
  await page.keyboard.press("ArrowLeft")
  await tree.getByRole("radio", { name: "Month", checked: true }).waitFor({ state: "attached" })

  await show("toggle")
  await press(tree.getByRole("button", { name: "Bold" }))
  await tree.getByRole("button", { name: "Bold", pressed: false }).waitFor({ state: "attached" })
  await page.keyboard.press("ArrowRight")
  assert.equal(await tree.getByRole("button", { pressed: true }).count(), 0)
  await page.keyboard.press("Space")
  await tree.getByRole("button", { name: "Italic", pressed: true }).waitFor({ state: "attached" })

  await show("scroll-area")
  const last = tree.getByText("Nairobi", { exact: true })
  const area = await tree.getByRole("region", { name: "Cities" }).boundingBox()
  assert.ok((await last.boundingBox()).y > area.y + area.height)
  await page.mouse.click(area.x + 40, area.y + 40)
  await page.keyboard.press("End")
  await page.waitForFunction((bottom) => {
    const item = [...document.querySelectorAll("[data-rune-a11y] p")].at(-1)
    return item.getBoundingClientRect().bottom <= bottom + 1
  }, area.y + area.height)
  assert.deepEqual(errors, [])
})

for (const framework of ["rune", "gpui"]) {
  test("a toast leaves by swipe or from the keyboard in " + framework, async (t) => {
    const { page, errors } = await setup(t, { reducedMotion: "reduce" })
    page.setDefaultTimeout(12000)
    await page.goto("http://leno.localhost/components/" + framework + "/toast")
    if (framework === "gpui")
      await page.locator('#gpui-preview[data-component="toast"]').waitFor()
    else await waitForPreview(page, "toast")
    await page.locator("#first-frame").waitFor({ state: "hidden" })
    const { x, y, width, height } = await page.locator(".stage").boundingBox()
    const corner = { x: x + width - 380, y: y + height - 90, width: 370, height: 80 }
    const settled = async (done) => {
      for (let i = 0; i < 40; i++) {
        if (done(await page.screenshot({ clip: corner }))) return
        await page.waitForTimeout(100)
      }
      assert.fail("The stack did not change")
    }
    await page.mouse.move(x + 5, y + 5)
    const empty = await page.screenshot({ clip: corner })
    const archive = async () => {
      await page.mouse.click(x + width / 2 - 30, y + height / 2)
      await settled((image) => !image.equals(empty))
      await page.waitForTimeout(100)
    }
    await archive()
    const [cardX, cardY] = [x + width - 200, y + height - 45]
    await page.mouse.move(cardX, cardY)
    await page.mouse.down()
    await page.mouse.move(cardX + 90, cardY, { steps: 6 })
    await page.mouse.up()
    await settled((image) => image.equals(empty))
    await archive()
    await page.keyboard.press("F6")
    await page.waitForTimeout(100)
    await page.keyboard.press("Escape")
    await settled((image) => image.equals(empty))
    assert.deepEqual(errors, [])
  })
}

test("search fields rank as you type and leave cleanly from the keyboard in Rune", async (t) => {
  const { page, errors } = await setup(t)
  page.setDefaultTimeout(7000)
  const tree = page.locator("[data-rune-a11y]")
  const names = () =>
    tree
      .getByRole("option")
      .evaluateAll((rows) => rows.map((row) => row.ariaLabel || row.textContent))
  const until = (expected) =>
    page.waitForFunction(
      (text) =>
        [...document.querySelectorAll("[data-rune-a11y] [role=option]")]
          .map((row) => row.ariaLabel || row.textContent)
          .join("|") === text,
      expected.join("|"),
    )
  await page.goto("http://leno.localhost/components/rune/command")
  await waitForPreview(page, "command")
  const press = async (x = 0) => {
    const box = await page.locator("#rune-preview").boundingBox()
    await page.mouse.click(box.x + box.width / 2 + x, box.y + box.height / 2)
  }
  await press()
  await tree.getByRole("dialog").waitFor()
  await page.keyboard.type("ts")
  await until(["Toggle sidebar"])
  await page.keyboard.press("Enter")
  await tree.getByText("Toggle sidebar").waitFor()
  await tree.getByRole("dialog").waitFor({ state: "detached" })
  await page.keyboard.press("Meta+k")
  await tree.getByRole("dialog").waitFor()
  await page.keyboard.press("Escape")
  await tree.getByRole("dialog").waitFor({ state: "detached" })

  await page.goto("http://leno.localhost/components/rune/combobox")
  await waitForPreview(page, "combobox")
  await press(40)
  await page.keyboard.type("se")
  await until(["Security", "Research"])
  await page.keyboard.press("Tab")
  await until([])
  assert.deepEqual(await names(), [])
  assert.deepEqual(errors, [])
})

test("menus, cards and drawers open by pointer and keyboard and give focus back in Rune", async (t) => {
  const { page, errors } = await setup(t)
  page.setDefaultTimeout(7000)
  const tree = page.locator("[data-rune-a11y]")
  const open = async (slug) => {
    await page.goto("http://leno.localhost/components/rune/" + slug)
    await waitForPreview(page, slug)
    const box = await page.locator("#rune-preview").boundingBox()
    return (x, y = 0) => [box.x + box.width / 2 + x, box.y + box.height / 2 + y]
  }
  const item = (name) => tree.getByRole("menuitem", { name, exact: true })
  const menu = tree.getByRole("menu")

  let at = await open("menubar")
  await page.mouse.click(...at(-45))
  await item("Print").waitFor({ state: "attached" })
  await page.mouse.move(...at(0), { steps: 4 })
  await item("Undo").waitFor({ state: "attached" })
  await page.keyboard.press("ArrowRight")
  const sidebar = tree.getByRole("menuitemcheckbox", { name: "Sidebar" })
  assert.equal(await sidebar.getAttribute("aria-checked"), "true")
  await page.keyboard.press("Enter")
  await tree.locator('[role=menuitemcheckbox][aria-checked="false"]').nth(1).waitFor({ state: "attached" })
  await page.keyboard.press("Escape")
  await menu.waitFor({ state: "detached" })

  at = await open("context-menu")
  await page.mouse.click(...at(-40), { button: "right" })
  await menu.waitFor({ state: "attached" })
  await page.keyboard.press("ArrowDown")
  await page.keyboard.press("ArrowDown")
  await page.keyboard.press("Enter")
  await tree.getByRole("status").getByText("Copy").waitFor({ state: "attached" })
  await page.keyboard.press("Shift+F10")
  await menu.waitFor({ state: "attached" })
  await page.keyboard.press("Escape")
  await menu.waitFor({ state: "detached" })

  at = await open("hover-card")
  const card = tree.getByText("Compiler engineer")
  await page.mouse.move(...at(0), { steps: 4 })
  await card.waitFor({ state: "attached" })
  await page.mouse.move(...at(0, 40), { steps: 4 })
  await page.waitForTimeout(500)
  assert.equal(await card.count(), 1)
  await page.mouse.move(...at(250, 130), { steps: 4 })
  await card.waitFor({ state: "detached" })

  await open("drawer")
  const drawer = tree.getByRole("dialog", { name: "Filters" })
  const { x, y, width, height } = await page.locator("#rune-preview").boundingBox()
  await page.mouse.click(x + 120, y + 34)
  await drawer.waitFor({ state: "attached" })
  await page.keyboard.press("Escape")
  await drawer.waitFor({ state: "detached" })
  await page.keyboard.press("Enter")
  await drawer.waitFor({ state: "attached" })
  await page.waitForTimeout(700)
  await page.mouse.move(x + width / 2, y + height - 154)
  await page.mouse.down()
  await page.mouse.move(x + width / 2, y + height - 5, { steps: 8 })
  await page.mouse.up()
  await drawer.waitFor({ state: "detached" })
  assert.deepEqual(errors, [])
})

test("panes, trees, tables and toolbars follow the pointer and the keyboard in Rune", async (t) => {
  const { page, errors } = await setup(t, { permissions: ["clipboard-read", "clipboard-write"] })
  page.setDefaultTimeout(7000)
  const tree = page.locator("[data-rune-a11y]")
  const open = async (slug) => {
    await page.goto("http://leno.localhost/components/rune/" + slug)
    await waitForPreview(page, slug)
    const box = await page.locator("#rune-preview").boundingBox()
    return (x, y = 0) => [box.x + box.width / 2 + x, box.y + box.height / 2 + y]
  }
  const drag = async (from, to) => {
    await page.mouse.move(...from)
    await page.mouse.down()
    await page.mouse.move(...to, { steps: 8 })
    await page.mouse.up()
  }

  let at = await open("resizable")
  const divider = tree.getByRole("slider", { name: "Files" })
  const size = (value) =>
    page.waitForFunction(
      (now) =>
        document.querySelector("[data-rune-a11y] [role=slider]").getAttribute("aria-valuenow") ===
        now,
      String(value),
    )
  await size(90)
  await drag(at(-90), at(10))
  await size(190)
  await page.keyboard.press("ArrowLeft")
  await size(180)
  await page.keyboard.press("Enter")
  await size(0)
  assert.equal(await tree.getByRole("group", { name: "Files" }).count(), 0)
  await page.keyboard.press("Enter")
  await size(180)
  assert.equal(await divider.getAttribute("aria-roledescription"), "divider")

  at = await open("tree")
  const row = (name) => tree.getByRole("treeitem", { name, exact: true })
  assert.equal(await row("main.rs").getAttribute("aria-level"), "2")
  assert.equal(await row("main.rs").getAttribute("aria-selected"), "true")
  await page.mouse.click(...at(-60, -70))
  await row("logo.svg").waitFor({ state: "attached" })
  assert.equal(await row("assets").getAttribute("aria-expanded"), "true")
  await page.keyboard.press("ArrowLeft")
  await row("logo.svg").waitFor({ state: "detached" })

  at = await open("table")
  await drag(at(-120, -20), at(100, 20))
  await page.keyboard.press("Meta+c")
  await page.waitForFunction(async () => (await navigator.clipboard.readText()) !== "")
  assert.equal(
    await page.evaluate(() => navigator.clipboard.readText()),
    "INV-103\tNorthwind\t$380\nINV-102\tHarbor Bakery\t$95",
  )
  await page.keyboard.press("Tab")
  await page.keyboard.press("Enter")
  const first = tree.getByRole("row").nth(1)
  await first.getByRole("gridcell", { name: "INV-100" }).waitFor({ state: "attached" })
  assert.equal(
    await tree.getByRole("columnheader", { name: "Invoice" }).getAttribute("aria-sort"),
    "ascending",
  )

  at = await open("toolbar")
  const button = (name, pressed) =>
    tree.getByRole("button", { name, pressed }).waitFor({ state: "attached" })
  await page.mouse.click(...at(-116))
  await button("Italic", true)
  await page.keyboard.press("ArrowLeft")
  await page.keyboard.press("Space")
  await button("Bold", false)
  await button("Italic", true)
  assert.deepEqual(errors, [])
})
