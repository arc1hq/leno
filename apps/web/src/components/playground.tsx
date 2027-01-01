import { useEffect, useRef, useState } from "react"
import { ArrowCounterClockwiseIcon } from "@phosphor-icons/react/dist/csr/ArrowCounterClockwise"
import { Controls } from "@/components/controls"
import { Source } from "@/components/source"
import type { Framework, Page } from "@/content"
import { useContent } from "@/lib/content"
import { useDark } from "@/lib/theme"
import { createPreviews, type View } from "@/previews/previews"
import { codeOf, initial, type Settings, settingsOf } from "@/previews/settings"

interface StageProps {
  framework: Framework
  settings: Settings
  hidden: boolean
  scheme?: string
  onReset: () => void
}

// What these open, or show side by side, needs a taller stage.
const tall = ["calendar", "composer", "date-picker", "drawer", "file-input", "image-cropper"]

// The canvas and the frame stay in the page, so a renderer goes on when the reader opens another
// component. A picture is there from the start, until the renderer has drawn the control.
function Stage({ framework, settings, hidden, scheme, onReset }: StageProps) {
  const rune = useRef<HTMLDivElement>(null)
  const gpui = useRef<HTMLDivElement>(null)
  const previews = useRef<ReturnType<typeof createPreviews>>(null)
  const [view, setView] = useState<View>({})
  const { slug } = settings
  useEffect(() => {
    previews.current ??= createPreviews({ rune: rune.current!, gpui: gpui.current! }, setView)
    if (hidden) previews.current.pause()
    else previews.current.configure(framework, settings)
  }, [framework, hidden, ...Object.values(settings)])

  const failed = view.failed?.includes(framework)
  const drawn = view.ready?.includes(framework) || view.slug === slug
  const host = (name: Framework) => ({
    id: name + "-host",
    className: "preview-host" + (view.visible === name ? " visible" : ""),
    inert: view.visible !== name || framework !== name,
  })
  const poster = (scheme: string) => `url(/posters/${framework}/${scheme}/${slug}.png)`
  return (
    <div className={tall.includes(slug) ? "stage tall" : "stage"}>
      <div {...host("rune")} ref={rune}>
        <canvas id="rune-preview" aria-label="Rune preview" tabIndex={0} />
      </div>
      <div {...host("gpui")} ref={gpui} />
      <div
        id="first-frame"
        aria-hidden="true"
        hidden={drawn || failed}
        data-scheme={scheme}
        style={{ "--light": poster("light"), "--dark": poster("dark") } as React.CSSProperties}
      />
      <div id="preview-error" role="status" hidden={!failed}>
        {failed &&
          (framework === "gpui"
            ? "Preview unavailable. Check WebGPU or WebGL 2 support, or view the code below."
            : "Preview unavailable. Reload to retry or choose View code.")}
      </div>
      <div className="stage-tools">
        <button
          className="icon"
          id="reset"
          aria-label="Reset preview"
          title="Reset preview"
          onClick={() => {
            previews.current?.reset(framework)
            onReset()
          }}
        >
          <ArrowCounterClockwiseIcon aria-hidden="true" />
        </button>
      </div>
    </div>
  )
}

interface PlaygroundProps {
  page: Page
  framework: Framework
  hidden: boolean
}

export function Playground({ page, framework, hidden }: PlaygroundProps) {
  const content = useContent(page.path)
  const dark = useDark()
  const [chosen, setChosen] = useState({ slug: page.slug, choices: initial })
  // The other framework keeps the choices, and another component starts over.
  const choices = chosen.slug === page.slug ? chosen.choices : initial
  const settings = settingsOf(page, choices, dark)
  return (
    <div id="component" hidden={hidden}>
      <section id="playground" aria-label="Playground" tabIndex={-1}>
        <Stage
          framework={framework}
          settings={settings}
          hidden={hidden}
          scheme={choices.scheme}
          onReset={() => setChosen({ slug: page.slug, choices: initial })}
        />
        {page.demo ? (
          <p className="hint">{page.demo.hint}</p>
        ) : (
          <>
            <div className="props">
              <Controls
                key={page.slug}
                slug={page.slug}
                choices={choices}
                choose={(change) => setChosen({ slug: page.slug, choices: { ...choices, ...change } })}
                dark={dark}
              />
            </div>
            <div id="example">
              <Source key={page.path} content={content} code={codeOf(content, choices, settings)} />
            </div>
          </>
        )}
      </section>
    </div>
  )
}
