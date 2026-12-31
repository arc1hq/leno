import { type MouseEvent, type PointerEvent, type ReactNode, useEffect, useLayoutEffect, useRef, useState } from "react"
import * as stylex from "@stylexjs/stylex"
import { ArrowCounterClockwiseIcon } from "@phosphor-icons/react/dist/csr/ArrowCounterClockwise"
import { PageLink } from "@/components/page-link"
import { Button } from "@/components/ui/button"
import { Slider } from "@/components/ui/slider"
import { Switch } from "@/components/ui/switch"
import { componentPath, type Framework, frameworks, repository } from "@/content"
import { Flower, least, most, petal } from "@/home/flower"
import { Ink } from "@/home/ink"
import { Install } from "@/home/install"
import { type Box, playIntro, throwDrop } from "@/home/intro"
import { markSeen, playsIntro, reveal, waitScript } from "@/home/visit"
import { takeEarlySearch } from "@/lib/early"
import { toggleTheme, useDark } from "@/lib/theme"
import { color, duration, ease, leading, radius, shadow, space, text } from "@/theme/tokens.stylex"

const phone = "@media (width < 30rem)"
const narrow = "@media (width < 23rem)"
const calm = "@media (prefers-reduced-motion: reduce)"

const styles = stylex.create({
  stage: {
    position: "relative",
    display: "flex",
    flexDirection: "column",
    boxSizing: "border-box",
    minHeight: "100svh",
    marginBlockStart: "calc(-1 * var(--header))",
    paddingInline: space.s6,
    paddingBlock: space.s10,
    overflow: "clip",
    fontSize: { default: "0.9375rem", [phone]: text.sm },
    lineHeight: leading.base,
    letterSpacing: "-0.006em",
  },
  column: { width: "100%", maxWidth: "27rem", marginInline: "auto", marginBlock: "auto" },
  locked: { pointerEvents: "none" },
  flower: {
    display: "block",
    width: { default: "10rem", [phone]: "8rem" },
    height: { default: "10rem", [phone]: "8rem" },
    marginInlineStart: "-0.5rem",
    overflow: "visible",
    fill: color.foreground,
    touchAction: "none",
    userSelect: "none",
  },
  petal: { cursor: { default: "grab", ":active": "grabbing" } },
  title: {
    marginBlockStart: space.s8,
    color: color.foreground,
    fontSize: "var(--title)",
    fontWeight: 600,
    letterSpacing: "-0.043em",
    lineHeight: 1.1,
    whiteSpace: "nowrap",
    wordSpacing: "0.03em",
    width: "fit-content",
    cursor: { default: "grab", ":active": "grabbing" },
    touchAction: "pan-y",
    userSelect: "none",
  },
  list: { margin: 0, marginBlockStart: space.s6 },
  row: {
    display: "grid",
    gridTemplateColumns: { default: "6.5rem minmax(0, 1fr) auto", [phone]: "5.25rem minmax(0, 1fr) auto" },
    alignItems: "center",
    columnGap: space.s2,
    minHeight: space.s10,
  },
  term: { fontWeight: 500 },
  value: {
    display: { default: null, [narrow]: "none" },
    gridColumnStart: 2,
    margin: 0,
    color: color.mutedForeground,
  },
  control: { display: "flex", gridColumnStart: 3, justifyContent: "flex-end", margin: 0 },
  slider: { width: "6.5rem" },
  fades: {
    transitionProperty: "opacity, translate",
    transitionDuration: duration.stack,
    transitionTimingFunction: ease.decelerate,
  },
  snaps: { transitionProperty: "opacity", transitionDuration: duration.color },
  hidden: { opacity: 0, transitionDuration: "0s" },
  aside: { translate: "10px 0" },
  below: { translate: "0 6px" },
  picker: {
    position: "relative",
    display: "grid",
    gridTemplateColumns: "1fr 1fr",
    borderRadius: radius.lg,
    padding: space.s0_5,
    backgroundColor: color.well,
    boxShadow: { default: shadow.well, ":has(:focus-visible)": shadow.ring },
  },
  pill: {
    position: "absolute",
    insetBlock: space.s0_5,
    insetInlineStart: space.s0_5,
    width: `calc(50% - ${space.s0_5})`,
    borderRadius: radius.md,
    backgroundColor: `light-dark(${color.surface}, ${color.secondary})`,
    boxShadow: shadow.wellKey,
    transitionProperty: "translate",
    transitionDuration: { default: duration.slide, [calm]: "0s" },
    transitionTimingFunction: ease.spring,
  },
  moved: { translate: "100% 0" },
  choice: {
    position: "relative",
    display: "grid",
    placeItems: "center",
    height: space.s6,
    paddingInline: space.s2_5,
    color: { default: color.mutedForeground, ":hover": color.foreground },
    fontSize: text.compact,
    fontWeight: 500,
    cursor: "pointer",
    transitionProperty: "color",
    transitionDuration: duration.color,
  },
  chosen: { color: color.foreground },
  radio: { position: "absolute", inset: 0, margin: 0, opacity: 0, cursor: "pointer" },
  add: {
    transitionProperty: "scale",
    transitionDuration: duration.fade,
  },
  pressed: { scale: 0.92 },
  links: { display: "flex", columnGap: space.s5, marginBlockStart: space.s6 },
  end: { marginInlineStart: "auto" },
  link: {
    color: color.foreground,
    textDecorationLine: "underline",
    textDecorationColor: {
      default: `color-mix(in oklab, ${color.mutedForeground} 50%, transparent)`,
      ":hover": color.foreground,
    },
    textUnderlineOffset: "4px",
    transitionProperty: "text-decoration-color",
    transitionDuration: duration.color,
  },
  canvas: { position: "absolute", inset: 0, width: "100%", height: "100%", pointerEvents: "none" },
  corner: { position: "absolute", insetBlockEnd: space.s4, insetInlineEnd: space.s4 },
})

const parts = ["[data-slot=slider-thumb]", "[data-part=pill]", "[data-part=add]", "[data-slot=switch-thumb]"]

/** What the opening does with the controls. Nothing outside of them changes. */
interface Demo {
  landed: number
  renderer: Framework
  pressed: boolean
  flipped: boolean
}
const waiting: Demo = { landed: 0, renderer: "rune", pressed: false, flipped: false }

export function Home() {
  const stage = useRef<HTMLElement>(null)
  const logo = useRef<SVGSVGElement>(null)
  const title = useRef<HTMLHeadingElement>(null)
  const canvas = useRef<HTMLCanvasElement>(null)
  const drip = useRef<HTMLSpanElement>(null)
  const hanging = useRef<{ x: number; y: number }>(null)
  const flower = useRef<Flower>(null)
  const ink = useRef<Ink>(null)
  const grip = useRef<{ x: number; y: number; far: boolean }>(null)
  const before = useRef<{ x: number; y: number }>(null)
  const held = useRef<{ index: number; x: number; y: number; far: boolean }>(null)
  const dark = useDark()
  const [open, setOpen] = useState(50)
  const [renderer, setRenderer] = useState<Framework>("rune")
  const [demo, setDemo] = useState<Demo>()
  const [inked, setInked] = useState(false)

  useLayoutEffect(() => {
    const still = matchMedia("(prefers-reduced-motion: reduce)").matches
    const made = new Flower([...logo.current!.querySelectorAll("path")], still)
    flower.current = made
    const plays = playsIntro()
    if (plays) setDemo(waiting)
    reveal()
    let gone = false
    async function pour() {
      // The letters are drawn from the font, so it has to be here.
      const { fontWeight, fontFamily } = getComputedStyle(title.current!)
      const font = document.fonts.load(`${fontWeight} 40px ${fontFamily}`).catch(() => {})
      const poured = await Ink.create(stage.current!, canvas.current!, title.current!, logo.current!, font)
      if (gone) return poured?.stop()
      if (!poured) return finish()
      ink.current = poured
      made.onDraw = () => poured.setShapes(made.shapes)
      made.onDraw()
      const { x, y, width, height } = drip.current!.getBoundingClientRect()
      hanging.current = { x: x + width / 2, y: y + height / 2 }
      setInked(true)
    }
    if (!still) void pour()
    // Without its canvas, the page shows the same title and logo as plain elements.
    const dry = () => {
      setInked(false)
      finish()
    }
    canvas.current!.addEventListener("webglcontextlost", dry)
    return () => {
      gone = true
      made.stop()
      ink.current?.stop()
    }
  }, [])

  useEffect(() => ink.current?.wake(), [dark])

  // There is no search here, so a key press must not open it on the next page.
  useEffect(() => void takeEarlySearch(), [])

  function finish() {
    markSeen()
    flower.current!.restore()
    setOpen(50)
    flower.current!.setOpen(0.5)
    setDemo(undefined)
  }

  const playing = demo !== undefined
  // The opening can be skipped from the start, also while the font still loads.
  useLayoutEffect(() => {
    if (!playing) return
    const root = stage.current!
    flower.current!.clear()
    const onKeyDown = ({ key }: KeyboardEvent) => key === "Escape" && finish()
    addEventListener("keydown", onKeyDown)
    addEventListener("resize", finish)
    root.addEventListener("skip", finish)
    return () => {
      removeEventListener("keydown", onKeyDown)
      removeEventListener("resize", finish)
      root.removeEventListener("skip", finish)
    }
  }, [playing])

  useLayoutEffect(() => {
    if (!playing || !inked) return
    const made = flower.current!
    const poured = ink.current!
    const root = stage.current!
    poured.form = 0
    const change = (part: Partial<Demo>) => setDemo((demo) => demo && { ...demo, ...part })
    let stop = () => {
      poured.form = 1
      poured.wake()
    }
    // The slider places its thumb after the first layout.
    const frame = requestAnimationFrame(() => {
      const { left, top } = root.getBoundingClientRect()
      const boxOf = (element: Element): Box => {
        const { x, y, width, height } = element.getBoundingClientRect()
        const radius = Math.min(parseFloat(getComputedStyle(element).borderRadius) || 0, height / 2)
        return { x: x - left + width / 2, y: y - top + height / 2, width, height, radius }
      }
      const { x, y, width: wide } = poured.origin
      const hangs = hanging.current
      hanging.current = null
      stop = playIntro({
        ink: poured,
        // The first time the drop is there already, as an element. Later ones start above the edge.
        hanging: hangs?.x ? { x: hangs.x - left, y: hangs.y - top } : { x: x + wide * 0.42, y: -16 },
        middle: boxOf(logo.current!),
        parts: parts.map((part) => boxOf(root.querySelector(part)!)),
        // The first row lands last, and brings the links.
        land: (index) =>
          setDemo((demo) => demo && { ...demo, landed: demo.landed | (1 << index) | (index ? 0 : 16) }),
        play(index, progress) {
          const middle = progress > 0.3 && progress < 0.72
          if (index === 0) setOpen(50 + 46 * Math.sin(progress * 2 * Math.PI) * (1 - progress * 0.4))
          if (index === 1) change({ renderer: middle ? "gpui" : "rune" })
          if (index === 2) change({ pressed: middle })
          if (index === 3) change({ flipped: middle })
        },
        grow(index) {
          made.grow(index)
          made.turn(index === 3 ? 90 : 0)
        },
        done() {
          markSeen()
          setOpen(50)
          setDemo(undefined)
        },
      })
    })
    return () => {
      cancelAnimationFrame(frame)
      stop()
    }
  }, [playing, inked])

  const count = useRef(least)
  function replay() {
    setRenderer("rune")
    flower.current!.setOutline(false)
    flower.current!.setCount(least)
    count.current = least
    setDemo(waiting)
  }

  function add(event: MouseEvent<HTMLElement>) {
    count.current = count.current === most ? least : count.current + 1
    const next = count.current
    const land = () => {
      flower.current!.setCount(next)
      flower.current!.turn(360 / (most - least + 1))
    }
    if (!ink.current || !inked) return land()
    const { left, top } = stage.current!.getBoundingClientRect()
    const middleOf = (element: Element) => {
      const { x, y, width, height } = element.getBoundingClientRect()
      return { x: x - left + width / 2, y: y - top + height / 2 }
    }
    const button = middleOf(event.currentTarget)
    // From the top edge of the button, clear of its label.
    button.y -= event.currentTarget.clientHeight / 2 + 2
    throwDrop(ink.current, button, middleOf(logo.current!), land)
  }

  function shake(move: (jelly: Ink["jelly"]) => void) {
    if (!ink.current) return
    move(ink.current.jelly)
    ink.current.wake()
  }
  /** Where the pointer is on the sheet of the title. */
  function onSheet(event: PointerEvent) {
    const { left, top } = stage.current!.getBoundingClientRect()
    const { x, y } = ink.current?.origin ?? { x: 0, y: 0 }
    return { x: event.clientX - left - x, y: event.clientY - top - y }
  }
  function onGrab(event: PointerEvent<HTMLElement>) {
    if (playing || !ink.current) return
    event.currentTarget.setPointerCapture(event.pointerId)
    const at = onSheet(event)
    grip.current = { ...at, far: false }
    shake((jelly) => jelly.hold(at.x, at.y))
  }
  function onLetGo() {
    const hold = grip.current
    if (!hold) return
    grip.current = null
    shake((jelly) => {
      jelly.release()
      if (!hold.far) jelly.burst(hold.x, hold.y, 900)
    })
  }

  function scale() {
    return 100 / logo.current!.clientWidth
  }
  function onPointerDown(event: PointerEvent<SVGSVGElement>) {
    const index = [...event.currentTarget.children].indexOf(event.target as Element)
    if (index < 0 || playing) return
    event.currentTarget.setPointerCapture(event.pointerId)
    held.current = { index, x: event.clientX, y: event.clientY, far: false }
  }
  function onPointerMove(event: PointerEvent<HTMLElement>) {
    if (playing) return
    const hold = held.current
    if (hold) {
      const [x, y] = [event.clientX - hold.x, event.clientY - hold.y]
      hold.far ||= Math.hypot(x, y) > 4
      return flower.current!.pull(hold.index, x * scale(), y * scale())
    }
    const at = onSheet(event)
    const grabbed = grip.current
    if (grabbed) {
      const [x, y] = [at.x - grabbed.x, at.y - grabbed.y]
      grabbed.far ||= Math.hypot(x, y) > 4
      return shake((jelly) => jelly.drag(x, y))
    }
    if (event.pointerType === "touch") return
    // A passing pointer takes the letters along a little.
    const from = before.current ?? at
    before.current = at
    const [dx, dy] = [at.x - from.x, at.y - from.y]
    const sheet = ink.current?.origin ?? { width: 0, height: 0 }
    if (at.x > 0 && at.x < sheet.width && at.y > 0 && at.y < sheet.height && Math.hypot(dx, dy) < 120)
      shake((jelly) => jelly.push(at.x, at.y, dx * 9, dy * 9, 22))
    const { left, top, width } = logo.current!.getBoundingClientRect()
    const [x, y] = [event.clientX - left - width / 2, event.clientY - top - width / 2]
    const near = Math.max(0, 1 - Math.max(0, Math.hypot(x, y) - width / 2) / 260)
    flower.current!.look((Math.atan2(y, x) * 180) / Math.PI, near)
  }
  function onPointerUp() {
    const hold = held.current
    if (!hold) return
    held.current = null
    flower.current!.release(hold.index)
    if (!hold.far) flower.current!.turn(90)
  }

  function shows(index: number) {
    return !demo || (demo.landed & (1 << index)) > 0
  }
  const shown = demo?.renderer ?? renderer
  const row = (index: number, term: string, value: string, control: ReactNode) => {
    const on = shows(index)
    return (
      <div {...stylex.props(styles.row)}>
        <dt {...stylex.props(styles.term, styles.fades, !on && styles.hidden, !on && styles.aside)}>{term}</dt>
        <dd {...stylex.props(styles.value, styles.fades, !on && styles.hidden, !on && styles.aside)}>{value}</dd>
        <dd {...stylex.props(styles.control, styles.snaps, !on && styles.hidden)}>{control}</dd>
      </div>
    )
  }
  const started = shows(3)
  const ended = shows(4)

  return (
    <main ref={stage} data-ink={inked ? "" : undefined} onPointerMove={onPointerMove} {...withClass("home", styles.stage)}>
      <script dangerouslySetInnerHTML={{ __html: waitScript }} />
      <div {...stylex.props(styles.column, playing && styles.locked)}>
        <svg
          ref={logo}
          data-flower=""
          viewBox="0 0 100 100"
          aria-hidden="true"
          onPointerDown={onPointerDown}
          onPointerUp={onPointerUp}
          onPointerCancel={onPointerUp}
          {...stylex.props(styles.flower)}
        >
          {Array.from({ length: most }, (_, index) => (
            <path
              key={index}
              d={petal}
              transform={index < least ? `rotate(${index * 90} 50 50)` : "scale(0)"}
              {...stylex.props(styles.petal)}
            />
          ))}
        </svg>
        <h1
          ref={title}
          onPointerDown={onGrab}
          onPointerUp={onLetGo}
          onPointerCancel={onLetGo}
          {...stylex.props(styles.title, playing && !inked && styles.hidden)}
        >
          Leno is a UI SDK for Rust
        </h1>
        <Install typed={playing && started} xstyle={[styles.snaps, !started && styles.hidden]} />
        <dl {...stylex.props(styles.list)}>
          {row(
            0,
            "Behaviors",
            "For any renderer",
            <Slider
              aria-label="Open the petals"
              value={open}
              onValueChange={(value) => {
                setOpen(value)
                flower.current!.setOpen(value / 100)
              }}
              xstyle={styles.slider}
            />,
          )}
          {row(
            1,
            "Bindings",
            "For Rune and GPUI",
            <div role="radiogroup" aria-label="Framework" {...stylex.props(styles.picker)}>
              <span data-part="pill" {...stylex.props(styles.pill, shown === "gpui" && styles.moved)} />
              {(["rune", "gpui"] as const).map((name) => (
                <label key={name} {...stylex.props(styles.choice, shown === name && styles.chosen)}>
                  <input
                    type="radio"
                    name="renderer"
                    checked={shown === name}
                    onChange={() => {
                      setRenderer(name)
                      flower.current!.setOutline(name === "gpui")
                    }}
                    {...stylex.props(styles.radio)}
                  />
                  {frameworks[name]}
                </label>
              ))}
            </div>,
          )}
          {row(
            2,
            "Components",
            "Copied into your app",
            <Button
              size="sm"
              data-part="add"
              aria-label="Add a petal"
              onClick={add}
              xstyle={[styles.add, demo?.pressed && styles.pressed]}
            >
              Add
            </Button>,
          )}
          {row(
            3,
            "Theme",
            "For light and dark",
            <Switch aria-label="Dark theme" checked={demo?.flipped ? !dark : dark} onCheckedChange={toggleTheme} />,
          )}
        </dl>
        <nav {...stylex.props(styles.links, styles.fades, !ended && styles.hidden, !ended && styles.below)}>
          <PageLink href="/docs" {...stylex.props(styles.link)}>
            Docs
          </PageLink>
          <PageLink href={componentPath(renderer, "components")} {...stylex.props(styles.link)}>
            Components
          </PageLink>
          <a href={repository} {...stylex.props(styles.link, styles.end)}>
            GitHub
          </a>
        </nav>
      </div>
      <span ref={drip} data-drip={playing && !inked ? "on" : ""} aria-hidden="true" />
      <canvas ref={canvas} aria-hidden="true" {...stylex.props(styles.canvas)} />
      <div {...stylex.props(styles.corner)}>
        {playing && (
          <Button variant="ghost" size="sm" onClick={() => stage.current!.dispatchEvent(new Event("skip"))}>
            Skip
          </Button>
        )}
        {!playing && inked && (
          <Button variant="ghost" size="icon-sm" id="replay" aria-label="Replay" title="Replay" onClick={replay}>
            <ArrowCounterClockwiseIcon aria-hidden="true" />
          </Button>
        )}
      </div>
    </main>
  )
}

function withClass(name: string, style: stylex.StyleXStyles) {
  const props = stylex.props(style)
  return { ...props, className: name + " " + props.className }
}
