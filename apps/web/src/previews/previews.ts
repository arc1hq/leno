import type { Framework } from "@/content"
import { mountGpui } from "./gpui-host"
import { runtime } from "./runtime"
import { busy, type Settings, still } from "./settings"

interface RunePreview {
  configure(slug: string, dark: boolean, compact: boolean, disabled: boolean, options: number): void
  reset(): void
}

/** A renderer that draws into its own part of the stage. */
export interface Renderer {
  configure(settings: Settings): void
  reset(): void
}

/** What the stage shows. `slug` is the control that `visible` draws. */
export interface View {
  visible?: Framework
  slug?: string
  ready?: Framework[]
  failed?: Framework[]
}

const frames = () =>
  new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)))

function startRune(canvas: HTMLCanvasElement, Preview: new () => RunePreview): Renderer {
  let slug = ""
  // Rune moves the focus to a text editor of its own, and must not see the canvas lose it.
  function guardEditorHandoff(event: FocusEvent) {
    const editor = event.relatedTarget
    const typing = ["input", "textarea", "canvas"].includes(slug)
    if (typing && editor instanceof HTMLTextAreaElement && editor.tabIndex === -1)
      event.stopImmediatePropagation()
  }
  canvas.addEventListener("focus", guardEditorHandoff, true)
  canvas.addEventListener("blur", guardEditorHandoff, true)
  // Rune opens its menu on a right press but leaves the browser's focus elsewhere.
  canvas.addEventListener("pointerdown", (event) => {
    if (event.button === 2) canvas.focus({ preventScroll: true })
  })
  // The same happens when a button hands its focus on, such as the one in each row to swipe.
  // Rune only keeps the focus once the press is over.
  canvas.addEventListener("pointerup", async () => {
    if (slug !== "swipe-actions") return
    await frames()
    canvas.focus({ preventScroll: true })
  })
  const preview = new Preview()
  return {
    configure(settings) {
      slug = settings.slug
      preview.configure(slug, settings.dark, settings.compact, settings.disabled, settings.options)
    },
    reset: () => preview.reset(),
  }
}

/** Runs one renderer for each framework. Each loads when it is first needed, and then stays. */
export function createPreviews(
  { rune, gpui }: Record<Framework, HTMLElement>,
  show: (view: View) => void,
) {
  const motion = matchMedia("(prefers-reduced-motion: reduce)")
  const latest: Partial<Record<Framework, Settings>> = {}
  const renderers: Partial<Record<Framework, Renderer>> = {}
  const starting: Partial<Record<Framework, Promise<void>>> = {}
  let runeModule: Promise<{ Preview: new () => RunePreview }> | undefined
  let view: View = {}
  let active: Framework | undefined

  function update(change: View) {
    view = { ...view, ...change }
    show(view)
  }

  function draw(name: Framework) {
    const settings = latest[name]!
    const quiet = motion.matches || name !== active
    renderers[name]?.configure({ ...settings, options: settings.options | (quiet ? still : 0) })
  }
  motion.addEventListener("change", () => active && draw(active))

  async function start(name: Framework) {
    if (name === "gpui") renderers.gpui = await mountGpui(gpui, () => latest.gpui!)
    else {
      runeModule ??= runtime("leno")
      const { Preview } = await runeModule
      // The canvas has no size while another page is open, so start when the reader is back.
      if (active !== "rune") {
        delete starting.rune
        return
      }
      renderers.rune = startRune(rune.querySelector("canvas")!, Preview)
    }
    draw(name)
    update({ ready: [...(view.ready ?? []), name] })
    if (name === active) await reveal(name)
  }

  // The picture before stays until the renderer has drawn this one.
  async function reveal(name: Framework) {
    const { slug } = latest[name]!
    if (view.visible === name && view.slug === slug) return
    await frames()
    if (name === active && latest[name]!.slug === slug) update({ visible: name, slug })
  }

  function pause() {
    const previous = active
    active = undefined
    // A spinner would go on in the background.
    if (previous && renderers[previous] && latest[previous]!.options & busy) draw(previous)
  }

  return {
    pause,
    configure(name: Framework, settings: Settings) {
      if (name !== active) pause()
      active = name
      latest[name] = settings
      if (renderers[name]) {
        draw(name)
        void reveal(name)
        return
      }
      starting[name] ??= start(name).catch((error) => {
        console.error(error)
        update({ failed: [...(view.failed ?? []), name] })
      })
    },
    reset: (name: Framework) => renderers[name]?.reset(),
  }
}
