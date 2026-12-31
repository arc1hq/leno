import { test } from "node:test"
import assert from "node:assert/strict"
import { setup } from "./browser.mjs"

async function gallery(t, slug) {
  const { page, errors } = await setup(t)
  await page.emulateMedia({ reducedMotion: "reduce" })
  const focused = async (id) => {
    assert.equal(await page.evaluate(() => document.activeElement.id), id)
  }
  const show = async (slug) => {
    await page.locator('#list a[data-slug="' + slug + '"]').evaluate((link) => link.click())
    await page.locator(`#gpui-preview[data-component="${slug}"]`).waitFor({ timeout: 20000 })
    await page
      .frameLocator("#gpui-preview")
      .locator("canvas")
      .evaluate(
        () => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))),
      )
  }
  const press = async (key, id = "gpui-preview") => {
    await page.keyboard.press(key)
    await focused(id)
  }
  const gate = Promise.withResolvers()
  await page.route(
    (url) => url.pathname.endsWith("/gpui_bg.wasm"),
    async (route) => {
      await gate.promise
      await route.fallback()
    },
  )
  await page.goto("http://leno.localhost/components/gpui/" + slug)
  await page.locator("#gpui-link").focus()
  gate.resolve()
  await show(slug)
  await focused("gpui-link")
  return { page, errors, press, show }
}

test("GPUI waits for keyboard entry and yields focus at both ends of a group", async (t) => {
  const { page, errors, press, show } = await gallery(t, "button-group")
  await press("Tab")
  await press("Tab")
  await press("Tab", "reset")
  await press("Shift+Tab")
  await press("Shift+Tab")
  await press("Shift+Tab", "gpui-link")

  await show("switch")
  await press("Tab")
  await press("Space")
  await press("Tab", "reset")
  await press("Shift+Tab")
  await press("Shift+Tab", "gpui-link")
  await page.frameLocator("#gpui-preview").locator("canvas").click()
  await press("Tab", "reset")

  await page.locator(".props").getByRole("switch", { name: "disabled" }).check()
  await page.locator("#gpui-link").focus()
  await press("Tab", "reset")
  await press("Shift+Tab", "gpui-link")
  assert.deepEqual(errors, [])
})

test("GPUI traps Tab only inside a modal, then restores the preview trigger", async (t) => {
  const { errors, press, show } = await gallery(t, "alert-dialog")
  await press("Tab")
  await press("Enter")
  await press("Tab")
  await press("Tab")
  await press("Shift+Tab")
  await press("Escape")
  await press("Shift+Tab", "gpui-link")

  await show("popover")
  await press("Tab")
  await press("Enter")
  await press("Tab")
  await press("Tab", "reset")
  assert.deepEqual(errors, [])
})

test("GPUI accepts typing after keyboard entry and exits open menus on Tab", async (t) => {
  const { page, errors, press, show } = await gallery(t, "input")
  await press("Tab")
  await page.keyboard.type("Work")
  await page.waitForFunction(
    () => {
      const preview = document.querySelector("#gpui-preview").contentDocument
      return preview.querySelector("textarea").value === "Work"
    },
    null,
    { timeout: 3000 },
  )
  await press("Shift+Tab", "gpui-link")

  for (const slug of ["select", "dropdown"]) {
    await show(slug)
    await press("Tab")
    await press("Enter")
    await press("Shift+Tab", "gpui-link")
  }
  assert.deepEqual(errors, [])
})
