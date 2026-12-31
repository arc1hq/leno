import script from "./gpui-frame.ts?worker&url"
import type { Renderer } from "./previews"
import type { Settings } from "./settings"

export type Arguments = [slug: string, flags: number, options: number]
export type Configure = (...args: Arguments) => boolean
declare global {
  interface Window {
    /** Set by the frame once its WebAssembly is there. */
    mountPreview?: (selection: () => Arguments) => Promise<Configure>
    lenoFrame?: { ready(): void; failed(error: unknown): void }
  }
}

function argumentsOf({ slug, dark, compact, disabled, options }: Settings, reset = false): Arguments {
  const flags = [dark, compact, disabled, reset].reduce((bits, on, index) => bits | (Number(on) << index), 0)
  return [slug, flags, options]
}

/** GPUI draws in a frame, because it takes over the page it runs in. */
export async function mountGpui(host: HTMLElement, current: () => Settings): Promise<Renderer> {
  const frame = document.createElement("iframe")
  frame.id = "gpui-preview"
  frame.title = "GPUI preview"
  // Vite serves files by their full name. The host leaves the ending out.
  frame.src = import.meta.env.DEV ? "/gpui.html" : "/gpui"
  frame.addEventListener("load", () => {
    const element = frame.contentDocument!.createElement("script")
    element.type = "module"
    element.src = script
    frame.contentDocument!.body.append(element)
  })
  host.append(frame)
  await new Promise<void>((ready, failed) => {
    window.lenoFrame = { ready, failed }
  })
  const configure = await frame.contentWindow!.mountPreview!(() => argumentsOf(current()))
  let last = current()
  frame.dataset.component = last.slug
  return {
    configure(settings) {
      last = settings
      configure(...argumentsOf(settings))
      frame.dataset.component = settings.slug
    },
    reset: () => configure(...argumentsOf(last, true)),
  }
}
