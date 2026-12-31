import { useEffect, useState } from "react"
import * as stylex from "@stylexjs/stylex"
import { Highlighted } from "@/components/snippet"
import { Button } from "@/components/ui/button"
import {
  CodeBlockCopyButton,
  CodeBlockFrameContext,
  CodeBlockHeader,
  CodeBlockRoot,
  CodeBlockViewport,
} from "@/components/ui/code-block"
import { NativeSelect } from "@/components/ui/native-select"
import type { Content } from "@/content"
import { color, space } from "@/theme/tokens.stylex"

const styles = stylex.create({
  bar: { justifyContent: "space-between", paddingInline: space.s2, height: space.s10 },
  viewport: { maxHeight: "min(25rem, 60dvh)" },
  collapsed: { maxHeight: "8rem", overflow: "hidden", userSelect: "none" },
  fold: { display: "flex", justifyContent: "center", paddingBlock: space.s2 },
  fade: {
    position: "absolute",
    inset: 0,
    alignItems: "center",
    backgroundImage: `linear-gradient(to top, ${color.surfaceContainer}, ${color.surfaceContainer} 30%, transparent)`,
  },
})

const values = ["styled", "module", "adapter"]

/** The code of the preview, and of the files behind it. */
export function Source({ content, code }: { content: Content; code: string }) {
  const { preview, body } = content
  const [open, setOpen] = useState(false)
  const [file, setFile] = useState("preview")
  const [loaded, setLoaded] = useState<Record<string, string>>({})
  const source = preview?.sources[values.indexOf(file)]
  useEffect(() => {
    if (!source || loaded[file]) return
    const show = (html: string) => setLoaded((loaded) => ({ ...loaded, [file]: html }))
    source.load().then(
      (module) => show(module.default),
      () => show("Could not load source."),
    )
  }, [source, file, loaded])
  const examples = body.flatMap((node) => {
    const props = node[0] === "pre" ? (node[1] as { label: string; html: string }) : undefined
    return props?.label === "Rust" ? [props.html] : []
  })
  const html = file === "preview" ? code : source ? loaded[file] : examples[Number(file)]
  return (
    <div id="source" className={open ? "open" : ""}>
      <CodeBlockFrameContext value="flush">
        <CodeBlockRoot className="highlights" wrap>
          {open && (
            <CodeBlockHeader xstyle={styles.bar}>
              {preview ? (
                <NativeSelect
                  size="sm"
                  aria-label="Source file"
                  id="file"
                  value={file}
                  onChange={(event) => setFile(event.target.value)}
                >
                  <option value="preview">Live preview</option>
                  {preview.examples.map((label, index) => (
                    <option key={label} value={index}>
                      {label}
                    </option>
                  ))}
                  {preview.sources.map(({ label }, index) => (
                    <option key={label} value={values[index]}>
                      {label}
                    </option>
                  ))}
                </NativeSelect>
              ) : (
                <span>Rust</span>
              )}
              <CodeBlockCopyButton disabled={!html} aria-label="Copy source" />
            </CodeBlockHeader>
          )}
          <CodeBlockViewport
            key={file}
            aria-label="Example source"
            aria-hidden={!open}
            tabIndex={open ? 0 : -1}
            xstyle={open ? styles.viewport : styles.collapsed}
          >
            <Highlighted html={html ?? ""} />
          </CodeBlockViewport>
        </CodeBlockRoot>
      </CodeBlockFrameContext>
      <div {...stylex.props(styles.fold, !open && styles.fade)}>
        <Button
          variant="outline"
          size="sm"
          id="unfold"
          aria-expanded={open}
          onClick={() => setOpen(!open)}
        >
          {open ? "Hide code" : "View code"}
        </Button>
      </div>
    </div>
  )
}
