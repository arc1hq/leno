import { test } from "node:test"
import assert from "node:assert/strict"
import { setup, waitForPreview } from "./browser.mjs"

for (const framework of ["rune", "gpui"]) {
  test(framework + " shows the current first frame during a slow WASM download", async (t) => {
    const { page, errors } = await setup(t)
    page.setDefaultTimeout(12000)
    const gate = Promise.withResolvers()
    const downloads = []
    await page.route(
      (url) => url.pathname.endsWith(".wasm"),
      async (route) => {
        downloads.push(route.request().url().split("/").at(-1))
        await gate.promise
        await route.fallback()
      },
    )
    const gpui = framework === "gpui"
    const path = "components/" + framework + "/"
    try {
      await page.goto("http://leno.localhost/" + path + "switch", { waitUntil: "domcontentloaded" })
      const poster = page.locator("#first-frame")
      await poster.waitFor()
      async function check(mode, slug) {
        const url = await poster.evaluate((el) => getComputedStyle(el).backgroundImage)
        assert.ok(url.endsWith("/posters/" + framework + "/" + mode + "/" + slug + '.png")'), url)
        assert.equal(await page.locator(".stage").innerText(), "")
        await poster.evaluate(async (el) => {
          const img = new Image()
          img.src = getComputedStyle(el).backgroundImage.slice(5, -2)
          await img.decode()
        })
      }
      await check("light", "switch")
      await page.locator("#scheme").click()
      await page.locator('#list a[data-slug="tabs"]').click()
      await page.getByRole("heading", { name: "Tabs", level: 1 }).waitFor()
      await check("dark", "tabs")
    } finally {
      gate.resolve()
    }
    if (gpui) await page.locator('#gpui-preview[data-component="tabs"]').waitFor()
    else await waitForPreview(page, "tabs")
    await page.locator("#first-frame").waitFor({ state: "hidden" })
    assert.deepEqual(downloads, [gpui ? "gpui_bg.wasm" : "leno_bg.wasm"])
    assert.deepEqual(errors, [])
  })
}

const pause = (ms) => new Promise((resolve) => setTimeout(resolve, ms))
const requestsOf = (server) => {
  const paths = []
  server.on("request", ({ url }) => paths.push(url))
  return paths
}
// The file with the content of a page has the name of the page.
const contentOf = (paths, name) => paths.filter((path) => path.startsWith("/assets/" + name + "-"))
async function loadsOnce(paths, name) {
  for (let tries = 0; tries < 100 && !contentOf(paths, name).length; tries++) await pause(50)
  await pause(300)
  assert.equal(contentOf(paths, name).length, 1)
}
const wasmOf = (paths) => paths.filter((path) => path.endsWith(".wasm"))

test("links in view load their page once, and never a preview", async (t) => {
  const { page, server, errors } = await setup(t)
  const requests = requestsOf(server)
  await page.goto("http://leno.localhost/docs/host")
  await loadsOnce(requests, "compose")
  // Links below the fold wait until they are seen.
  assert.equal(contentOf(requests, "connect").length, 0)
  await page.locator('#list a[href="/docs/behaviors/connect"]').scrollIntoViewIfNeeded()
  await loadsOnce(requests, "connect")
  await page.locator('#list a[href="/docs/behaviors/connect"]').hover()
  requests.length = 0
  await page.locator('#guide footer a[href="/docs/compose"]').click()
  await page.locator('[data-page="compose"]').waitFor()
  assert.ok(requests.every((path) => path !== "/docs/compose"), String(requests))
  assert.equal(contentOf(requests, "compose").length, 0)
  await page.goto("http://leno.localhost/components/rune")
  await page.locator("#guide a").first().hover()
  await pause(700)
  assert.deepEqual(wasmOf(requests), [])
  assert.deepEqual(errors, [])
})

for (const connection of [{ saveData: true }, { effectiveType: "2g" }]) {
  test("nothing is loaded early with " + JSON.stringify(connection), async (t) => {
    const { page, server, errors } = await setup(t)
    const requests = requestsOf(server)
    await page.addInitScript(
      (value) => Object.defineProperty(navigator, "connection", { value }),
      connection,
    )
    await page.goto("http://leno.localhost/components/rune")
    await page.locator("#guide a").first().hover()
    await pause(700)
    assert.equal(contentOf(requests, "button").length, 0)
    assert.deepEqual(wasmOf(requests), [])
    // A click still opens the page.
    await page.locator("#guide a").first().click()
    await waitForPreview(page, "button")
    assert.deepEqual(errors, [])
  })
}
