import { bindFiles, type Files } from "./gpui-files"
import { bindFocus, bindWindow, type Focus } from "./gpui-focus"
import type { Configure } from "./gpui-host"
import { asset, runtime } from "./runtime"

// The web platform of GPUI focuses its hidden text area as soon as it creates it.
document.body.inert = true

interface Gpui extends Files, Focus {
  start(...fonts: Uint8Array[]): void
  configure: Configure
}

async function font(weight: string) {
  const response = await fetch(asset("gpui", "Inter-" + weight + ".ttf"))
  if (!response.ok) throw Error("Missing font " + weight)
  return new Uint8Array(await response.arrayBuffer())
}

const paint = () => new Promise(requestAnimationFrame)

async function prepare() {
  const [module, ...fonts] = await Promise.all([
    runtime<Gpui>("gpui"),
    ...["Regular", "Medium", "SemiBold"].map(font),
  ])
  window.mountPreview = async (selection) => {
    module.start(...fonts)
    const deadline = performance.now() + 15000
    while (!module.configure(...selection())) {
      if (performance.now() > deadline) throw Error("GPUI graphics initialization timed out")
      await paint()
    }
    bindFocus(module)
    bindFiles(module)
    // GPUI keeps the hover when the pointer leaves the frame, so tell it where the pointer went.
    const canvas = document.querySelector("canvas")!
    canvas.addEventListener("pointerleave", (event) => {
      if (event.pointerType !== "touch" && !event.buttons)
        canvas.dispatchEvent(new PointerEvent("pointermove", event))
    })
    let slug = ""
    const look = bindWindow(() => slug === "carousel")
    return (...args) => {
      const drawn = module.configure(...args)
      slug = args[0]
      look()
      return drawn
    }
  }
}

prepare().then(window.parent.lenoFrame!.ready, window.parent.lenoFrame!.failed)
