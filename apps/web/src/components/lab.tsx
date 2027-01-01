import {
  type ComponentProps,
  type KeyboardEvent,
  type ReactNode,
  useEffect,
  useRef,
  useState,
} from "react"
import * as stylex from "@stylexjs/stylex"
import { ArrowCounterClockwiseIcon } from "@phosphor-icons/react/dist/csr/ArrowCounterClockwise"
import { XIcon } from "@phosphor-icons/react/dist/csr/X"
import { runtime } from "@/previews/runtime"
import { color, leading, line, radius, shadow, space, text } from "@/theme/tokens.stylex"

const styles = stylex.create({
  tray: {
    position: "relative",
    borderRadius: "0.625rem",
    backgroundColor: color.surfaceContainerLowest,
    padding: space.s1,
    marginInline: 0,
    marginBlock: space.s6,
    minWidth: 0,
  },
  stage: {
    position: "relative",
    borderRadius: radius.md,
    backgroundColor: color.surfaceContainer,
    boxShadow: shadow.raised,
    overflow: "clip",
    minHeight: "10rem",
    display: "grid",
    placeItems: "center",
    paddingInline: space.s3,
    paddingBlock: space.s10,
  },
  items: {
    display: "flex",
    alignItems: "center",
    justifyContent: "center",
    flexWrap: "wrap",
    gap: space.s1_5,
    userSelect: "none",
  },
  button: {
    height: space.s8,
    paddingInline: { default: space.s3, "@media (width < 420px)": space.s2 },
    borderRadius: radius.lg,
    fontSize: text.code,
    fontWeight: 500,
    backgroundColor: { default: color.surfaceContainerHighest, ":hover": color.muted },
    boxShadow: shadow.raised,
    position: { default: null, ":focus-visible": "relative" },
    zIndex: { default: null, ":focus-visible": 1 },
  },
  restart: {
    display: "grid",
    placeItems: "center",
    width: space.s6,
    height: space.s6,
    borderRadius: radius.md,
    color: { default: color.mutedForeground, ":hover": color.foreground },
    backgroundColor: { default: null, ":hover": color.muted },
    position: "absolute",
    top: space.s2,
    right: space.s2,
  },
  readout: {
    display: "flex",
    alignItems: "center",
    justifyContent: "space-between",
    flexWrap: "wrap",
    rowGap: space.s1,
    columnGap: space.s3_5,
    paddingBlock: space.s3,
    paddingInline: space.s3,
    paddingBlockEnd: space.s2,
    fontSize: text.sm,
    lineHeight: 1.5,
    color: "var(--sub)",
  },
  panel: {
    position: "relative",
    borderRadius: radius.md,
    backgroundColor: color.surfaceContainer,
    boxShadow: shadow.raised,
    overflow: "clip",
  },
  result: {
    display: "grid",
    alignContent: "center",
    justifyItems: "center",
    rowGap: space.s1_5,
    minHeight: "9rem",
    paddingInline: space.s10,
    paddingBlock: space.s5,
    textAlign: "center",
  },
  answer: {
    fontSize: { default: text.xl2, "@media (width < 420px)": text.lg },
    fontWeight: 500,
    lineHeight: 1.35,
    overflowWrap: "anywhere",
  },
  waiting: { color: color.mutedForeground },
  label: { fontSize: text.xs, lineHeight: leading.xs, fontWeight: 500, color: color.mutedForeground },
  inputs: {
    display: "grid",
    justifyItems: "center",
    rowGap: space.s2,
    minHeight: "4.5rem",
    paddingInline: space.s3,
    paddingBlock: space.s3,
    borderBlockStartWidth: line.hairline,
    borderBlockStartStyle: "solid",
    borderBlockStartColor: color.border,
  },
  output: {
    fontSize: text.base,
    fontWeight: 500,
    lineHeight: 1.6,
    color: color.foreground,
  },
})

/** The behaviors in Rust, compiled for this page. */
interface Exercise {
  hint(): string
  actions(): string[]
  send(index: number): string
}
interface Guide {
  popup(action: number): string
  expanded(index: number): boolean
  focus(index: number, key: string): number | undefined
  pick(index: number, range: boolean): Uint8Array
}
interface Guides {
  Guide: { start(): Guide }
  Exercise: { start(module: string): Exercise | undefined }
}

const withStyle = (name: string, style: stylex.StyleXStyles) =>
  name + " " + stylex.props(style).className

interface FrameProps {
  hint?: string
  output: string
  items?: ReactNode
  toolbar?: string
  children?: ReactNode
}

function Frame({ hint = "\u00a0", output, items, toolbar, children }: FrameProps) {
  return (
    <>
      <div className={withStyle("try", styles.stage)}>
        <div
          className={withStyle("items", styles.items)}
          role={toolbar && "toolbar"}
          aria-label={toolbar}
        >
          {items}
        </div>
        {children}
      </div>
      <div className={withStyle("readout", styles.readout)}>
        <span>{hint}</span>
        <output {...stylex.props(styles.output)}>{output}</output>
      </div>
    </>
  )
}

const Item = (props: ComponentProps<"button">) => (
  <button {...props} {...stylex.props(styles.button)} />
)

const files = ["Report.pdf", "Notes.txt"]
const details = ["Report.pdf · 2 MB", "Notes.txt · 4 KB"]
const actions = { escape: 2, outside: 3, close: 4 }

function PopupLab({ Guide }: Guides) {
  const [model] = useState(() => Guide.start())
  const [open, setOpen] = useState(-1)
  const [output, setOutput] = useState("Closed")
  const buttons = useRef<(HTMLButtonElement | null)[]>([])
  function send(action: number) {
    const reason = model.popup(action)
    const next = files.findIndex((_, index) => model.expanded(index))
    if (next < 0 && action !== actions.outside) buttons.current[open]?.focus()
    setOpen(next)
    setOutput((files[next] ?? "Closed") + " · " + reason)
  }
  useEffect(() => {
    if (open < 0) return
    const onPress = ({ target }: PointerEvent) => {
      if (!(target as Element).closest(".file-details, .items button")) send(actions.outside)
    }
    const onKey = ({ key }: globalThis.KeyboardEvent) => {
      if (key === "Escape") send(actions.escape)
    }
    document.addEventListener("pointerdown", onPress)
    document.addEventListener("keydown", onKey)
    return () => {
      document.removeEventListener("pointerdown", onPress)
      document.removeEventListener("keydown", onKey)
    }
  }, [open])
  return (
    <Frame
      hint="Open a file, switch to the other trigger, then press Escape."
      output={output}
      items={files.map((name, index) => (
        <Item
          key={name}
          ref={(button) => {
            buttons.current[index] = button
          }}
          aria-expanded={index === open}
          aria-controls="file-details"
          onClick={() => send(index)}
        >
          {name}
        </Item>
      ))}
    >
      <div className="file-details" id="file-details" hidden={open < 0}>
        <span>{details[open]}</span>
        <button className="icon" aria-label="Close details" onClick={() => send(actions.close)}>
          <XIcon aria-hidden="true" />
        </button>
      </div>
    </Frame>
  )
}

const formats = ["Bold", "Italic", "Underline"]

function ToolbarLab({ Guide }: Guides) {
  const [model] = useState(() => Guide.start())
  const [stop, setStop] = useState(0)
  const [pressed, setPressed] = useState<number[]>([])
  function onKeyDown(event: KeyboardEvent<HTMLElement>, index: number) {
    if (event.altKey || event.ctrlKey || event.metaKey) return
    const target = model.focus(index, event.key)
    if (target === undefined) return
    event.preventDefault()
    ;(event.currentTarget.parentElement!.children[target] as HTMLElement).focus()
  }
  return (
    <Frame
      hint="Use ← and → to wrap around the toolbar. Space toggles a style."
      output={"Tab stop · " + formats[stop]}
      toolbar="Formatting"
      items={formats.map((name, index) => (
        <Item
          key={name}
          tabIndex={index === stop ? 0 : -1}
          aria-pressed={pressed.includes(index)}
          onClick={(event) => {
            event.currentTarget.focus()
            setPressed(
              pressed.includes(index)
                ? pressed.filter((item) => item !== index)
                : [...pressed, index],
            )
          }}
          onFocus={() => {
            model.focus(index, "")
            setStop(index)
          }}
          onKeyDown={(event) => onKeyDown(event, index)}
        >
          {name}
        </Item>
      ))}
    />
  )
}

function SelectionLab({ Guide }: Guides) {
  const [model] = useState(() => Guide.start())
  const [picks, setPicks] = useState<number[]>([])
  const [output, setOutput] = useState("0 selected")
  return (
    <Frame
      hint="Toggle an item. Shift-click another to select a range, then shorten it."
      output={output}
      items={["Work", "Links", "Settings", "Notes", "Files"].map((name, index) => (
        <Item
          key={name}
          aria-pressed={picks.includes(index)}
          onClick={({ shiftKey }) => {
            const next = [...model.pick(index, shiftKey)]
            setPicks(next)
            setOutput(next.length + " selected · " + (shiftKey ? "Range" : "Press"))
          }}
        >
          {name}
        </Item>
      ))}
    />
  )
}

interface BenchProps {
  hint?: string
  output?: string
  inputs?: ReactNode
  onReset?: () => void
}

// The buttons stand in for a pointer, a key or a clock, so what the logic answers is the main thing.
function Bench({ hint = "\u00a0", output, inputs, onReset }: BenchProps) {
  return (
    <>
      <div className={withStyle("try", styles.panel)}>
        <div {...stylex.props(styles.result)}>
          <span {...stylex.props(styles.label)}>Result</span>
          <output {...stylex.props(styles.answer, !output && styles.waiting)}>
            {output || waiting}
          </output>
        </div>
        <div {...stylex.props(styles.inputs)}>
          <span id="inputs" {...stylex.props(styles.label)}>
            Simulated input
          </span>
          <div className={withStyle("items", styles.items)} role="group" aria-labelledby="inputs">
            {inputs}
          </div>
        </div>
        {onReset && (
          <button
            className={withStyle("restart", styles.restart)}
            aria-label="Reset example"
            title="Reset example"
            onClick={onReset}
          >
            <ArrowCounterClockwiseIcon aria-hidden="true" />
          </button>
        )}
      </div>
      <div className={withStyle("readout", styles.readout)}>{hint}</div>
    </>
  )
}

const waiting = "Nothing sent yet"

function ExerciseLab({ Exercise, module }: Guides & { module: string }) {
  const [model, setModel] = useState(() => Exercise.start(module))
  const [output, setOutput] = useState("")
  if (!model) return <Bench output="Example unavailable" />
  return (
    <Bench
      hint={model.hint()}
      output={output}
      inputs={model.actions().map((name, index) => (
        <Item key={name} onClick={() => setOutput(model.send(index))}>
          {name}
        </Item>
      ))}
      onReset={() => {
        setModel(Exercise.start(module))
        setOutput("")
      }}
    />
  )
}

let guides: Promise<Guides> | undefined

/** A behavior to try, running the same Rust as the guide next to it. */
export default function Lab({ slug, module }: { slug: string; module: string }) {
  const [rust, setRust] = useState<Guides>()
  const [output, setOutput] = useState("")
  useEffect(() => {
    guides ??= runtime<Guides>("guides")
    guides.then(setRust, () => {
      guides = undefined
      setOutput("Example unavailable")
    })
  }, [])
  const Custom = { popup: PopupLab, "roving-focus": ToolbarLab, selection: SelectionLab }[slug]
  return (
    <div className={withStyle("lab", styles.tray)} data-lab={slug}>
      {!rust ? (
        Custom ? <Frame output={output} /> : <Bench output={output} />
      ) : Custom ? (
        <Custom {...rust} />
      ) : (
        <ExerciseLab {...rust} module={module} />
      )}
    </div>
  )
}
