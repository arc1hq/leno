import assert from "node:assert/strict"
import test from "node:test"
import { setup, waitForPreview } from "./browser.mjs"

const photo = { name: "trip.png", mimeType: "image/png", buffer: Buffer.alloc(120_000) }
const notes = { name: "notes.txt", mimeType: "text/plain", buffer: Buffer.alloc(40) }

async function open(t, framework, slug, options) {
  const { page, errors } = await setup(t, options)
  page.setDefaultTimeout(10000)
  const requests = []
  page.on("request", (request) => request.method() !== "GET" && requests.push(request.url()))
  await page.goto("http://leno.localhost/components/" + framework + "/" + slug)
  if (framework === "rune") await waitForPreview(page, slug)
  await page.locator("#first-frame").waitFor({ state: "hidden" })
  const stage = page.locator(".stage")
  const tree = page.locator("[data-rune-a11y]")
  const at = async (x, y) => {
    const box = await stage.boundingBox()
    return [box.x + box.width / 2 + x, box.y + y]
  }
  const click = async (x, y) => page.mouse.click(...(await at(x, y)))
  // Nothing in this tree takes the pointer, so click where the element is drawn.
  const press = async (role, name) => {
    const box = await tree.getByRole(role, { name, exact: true }).first().boundingBox()
    await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2)
  }
  const shows = (locator) => locator.first().waitFor({ state: "attached" })
  const gone = (locator) => locator.first().waitFor({ state: "detached" })
  // The stage without the button that resets it, which comes and goes.
  const picture = async () => {
    const { x, y, width, height } = await stage.boundingBox()
    return page.screenshot({ clip: { x, y, width: width - 60, height } })
  }
  const changes = async (before, message) => {
    for (let i = 0; i < 40; i++) {
      if (!before.equals(await picture())) return
      await page.waitForTimeout(100)
    }
    assert.fail(message)
  }
  const drop = (name, type) => {
    const surface =
      framework === "gpui"
        ? page.frameLocator("#gpui-preview").locator("canvas")
        : page.locator("#rune-preview")
    return surface.evaluate(
      (canvas, [name, type]) => {
        const { x, y, width } = canvas.getBoundingClientRect()
        const dataTransfer = new DataTransfer()
        dataTransfer.items.add(new File([new Uint8Array(9000)], name, { type }))
        const place = { clientX: x + width / 2, clientY: y + 100 }
        for (const kind of ["dragenter", "dragover", "drop"])
          canvas.dispatchEvent(
            new DragEvent(kind, { bubbles: true, cancelable: true, dataTransfer, ...place }),
          )
      },
      [name, type],
    )
  }
  return { page, errors, requests, tree, click, press, shows, gone, picture, changes, drop }
}

for (const framework of ["rune", "gpui"]) {
  test("files are picked and dropped, and nothing is uploaded, in " + framework, async (t) => {
    const it = await open(t, framework, "file-input", { reducedMotion: "reduce" })
    const { page, tree } = it
    const first = await it.picture()
    let chooser = page.waitForEvent("filechooser")
    await it.click(0, 100)
    await (await chooser).setFiles([photo, notes])
    await it.changes(first, "the picked file is missing")
    if (framework === "rune") {
      await it.shows(tree.getByRole("button", { name: "Remove trip.png" }))
      await it.shows(tree.getByText("notes.txt: This file type isn’t accepted"))
    }
    await page.locator("#reset").click()
    await page.mouse.move(0, 0)
    await page.waitForTimeout(300)
    const again = await it.picture()
    await it.drop("drop.jpg", "image/jpeg")
    await it.changes(again, "the dropped file is missing")
    if (framework === "rune")
      await it.shows(tree.getByRole("button", { name: "Remove drop.jpg" }))

    await page.goto("http://leno.localhost/components/" + framework + "/composer")
    await page.locator("#first-frame").waitFor({ state: "hidden" })
    chooser = page.waitForEvent("filechooser")
    // The button comes before the file that failed and its advice, at the bottom left.
    await it.click(-218, 346)
    await (await chooser).setFiles([photo])
    if (framework === "rune")
      await it.shows(tree.getByRole("button", { name: "Remove trip.png" }))
    assert.deepEqual(it.requests, [])
    assert.deepEqual(it.errors, [])
  })

  test("the slides play once the reader turns that on in " + framework, async (t) => {
    const { page, errors, picture, changes } = await open(t, framework, "carousel")
    const first = await picture()
    await page.waitForTimeout(3500)
    assert.ok(first.equals(await picture()), "nothing plays at first")
    await page.getByRole("switch", { name: "autoplay" }).click()
    await page.waitForTimeout(600)
    await changes(await picture(), "the slides do not play")
    assert.deepEqual(errors, [])
  })
}

test("a chat takes a mention, answers and stops in Rune", async (t) => {
  const { page, errors, tree, press, shows, gone } = await open(t, "rune", "composer")
  await shows(tree.getByText("Retry or remove tickets.pdf to send."))
  await press("button", "Remove tickets.pdf")
  await gone(tree.getByText("Retry or remove tickets.pdf to send."))
  await press("button", "Remove harbor.jpg")
  // Focus is in the text once the last file is gone.
  await page.keyboard.type("Ask @ka", { delay: 30 })
  await shows(tree.getByRole("option", { name: "Katherine Johnson" }))
  await page.keyboard.press("Enter")
  await page.keyboard.type("please")
  await page.keyboard.press("Enter")
  await shows(tree.getByText("Ask Katherine Johnson please"))
  await shows(tree.getByText(/^The coast/))
  await press("button", "Stop")
  await gone(tree.getByRole("button", { name: "Stop", exact: true }))
  const answer = await tree.getByText(/^The coast/).first().innerText()
  await page.waitForTimeout(500)
  assert.equal(await tree.getByText(/^The coast/).first().innerText(), answer)

  await page.locator('#enter [data-value="adds a line"]').click()
  await press("textbox", "Message")
  await page.keyboard.type("One")
  await page.keyboard.press("Enter")
  await page.keyboard.type("two")
  await page.waitForFunction(() => document.activeElement.value === "One\ntwo")
  assert.deepEqual(errors, [])
})

test("people, commands and tags come from a trigger in Rune", async (t) => {
  const { page, errors, tree, press, shows } = await open(t, "rune", "trigger-menu")
  await press("textbox", "Comment")
  await page.keyboard.type("/assign", { delay: 30 })
  await page.keyboard.press("Enter")
  await shows(tree.getByText("Assigned to you"))
  await page.keyboard.type("@gra", { delay: 30 })
  await page.keyboard.press("Enter")
  await page.waitForFunction(() => document.activeElement.value === "@Grace Hopper ")

  await page.goto("http://leno.localhost/components/rune/token-input")
  await waitForPreview(page, "token-input")
  await press("textbox", "Filter")
  await page.keyboard.press("End")
  await page.keyboard.type("#bug", { delay: 30 })
  await page.keyboard.press("Enter")
  await shows(tree.getByText(/\(tag:design\) \[@Bug\]\(tag:bug\)/))
  assert.deepEqual(errors, [])
})

test("the crop follows its shape and starts again in Rune", async (t) => {
  const { page, errors, tree, press, shows, gone } = await open(t, "rune", "image-cropper")
  await shows(tree.getByText("320 × 320 px"))
  // A cropper without its picture leaves the zoom disabled.
  const zooms = () =>
    tree.getByRole("slider", { name: "Zoom" }).and(tree.locator(":not([aria-disabled=true])"))
  for (const [shape, size] of [
    ["free", "480 × 320 px"],
    ["16:9", "480 × 270 px"],
  ]) {
    await page.locator('#crop [data-value="' + shape + '"]').click()
    await shows(tree.getByText(size))
    await shows(zooms())
  }
  await press("slider", "Zoom")
  await page.keyboard.press("End")
  await gone(tree.getByText("480 × 270 px"))
  await page.locator("#reset").click()
  await shows(tree.getByText("320 × 320 px"))
  await shows(zooms())
  assert.deepEqual(errors, [])
})

test("a search for tags fails once, loads again and can find nothing in Rune", async (t) => {
  const { page, errors, tree, click, shows } = await open(t, "rune", "combobox")
  await click(40, 148)
  await page.keyboard.type("err")
  await shows(tree.getByRole("option", { name: /Could not load tags/ }))
  await page.keyboard.press("ArrowUp")
  await page.keyboard.press("Enter")
  await shows(tree.getByRole("option", { name: "Errors" }))
  await page.keyboard.press("ControlOrMeta+a")
  await page.keyboard.type("zebra")
  await shows(tree.getByText("No tags found"))
  assert.deepEqual(errors, [])
})
