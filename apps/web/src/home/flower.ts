import { Spring } from "@/home/spring"

export const petal = "M47 46C47 20 44 5 29 5C19 5 12 12 12 22C12 35 27 46 47 46Z"
export const most = 8
export const least = 4
// Where the petal points, seen from the middle of the logo.
const axis = -127

const radians = (degrees: number) => (degrees * Math.PI) / 180
const degrees = (radians: number) => (radians * 180) / Math.PI

/** Where a petal is, in units of the drawing and radians. */
export interface Shape {
  x: number
  y: number
  angle: number
  long: number
  wide: number
  outline: boolean
}

/** The logo as four to eight petals on springs. It draws only while something moves. */
export class Flower {
  private petals = Array.from({ length: most }, (_, index) => ({
    grown: new Spring(index < least ? 1 : 0, 210, 13),
    angle: new Spring(index * 90, 120, 13),
    side: new Spring(0, 90, 13),
    x: new Spring(0, 260, 11),
    y: new Spring(0, 260, 11),
    lean: new Spring(0, 160, 18),
  }))
  shapes: Shape[] = []
  /** Called after each change. */
  onDraw?: () => void
  private open = new Spring(0.5, 190, 15)
  private spin = new Spring(0, 60, 10)
  private width = new Spring(1, 140, 16)
  private count = least
  private frame = 0
  private last = 0
  private timers = new Set<ReturnType<typeof setTimeout>>()

  constructor(
    private paths: SVGPathElement[],
    private calm: boolean,
  ) {
    this.draw()
  }

  /** From closed at 0, through the logo at a half, to wide open at 1. */
  setOpen(value: number) {
    this.open.target = value
    this.run()
  }

  /** Turns the petals over one by one. Their other side is an outline. */
  setOutline(outline: boolean) {
    this.petals.forEach(({ side }, index) =>
      this.after(index * 55, () => (side.target = outline ? 1 : 0)),
    )
  }

  setCount(count: number) {
    this.count = count
    this.width.target = least / count + (count - least) * 0.03
    this.petals.forEach(({ grown, angle }, index) => {
      const target = (index * 360) / count
      if (index < count && grown.target === 0) angle.rest(target)
      angle.target = target
      grown.target = index < count ? 1 : 0
    })
    this.run()
  }

  turn(degrees: number) {
    this.spin.target += degrees
    this.run()
  }

  /** Takes all petals away, for `grow` to bring them back. */
  clear() {
    for (const { grown } of this.petals) grown.rest(0)
    this.spin.rest(-90)
    this.draw()
  }

  grow(index: number) {
    this.petals[index]!.grown.target = 1
    this.petals[index]!.grown.velocity = 6
    this.run()
  }

  restore() {
    this.petals.forEach(({ grown }, index) => grown.rest(index < this.count ? 1 : 0))
    this.spin.rest(0)
    this.draw()
  }

  /** Pulls a petal, in units of the drawing. It gives way less the further it goes. */
  pull(index: number, x: number, y: number) {
    const far = Math.hypot(x, y)
    const give = far && (26 * (1 - Math.exp(-far / 40))) / far
    this.petals[index]!.x.target = x * give
    this.petals[index]!.y.target = y * give
    this.run()
  }

  release(index: number) {
    this.pull(index, 0, 0)
  }

  /** The petals nearest to the pointer stretch toward it. `near` goes from 0 to 1. */
  look(angle: number, near: number) {
    const turned = this.spin.target + this.twist(this.open.target)
    for (const petal of this.petals) {
      const off = Math.cos(radians(angle - axis - petal.angle.target - turned))
      petal.lean.target = Math.max(0, off) ** 2 * near * 0.12
    }
    this.run()
  }

  stop() {
    cancelAnimationFrame(this.frame)
    this.frame = 0
    for (const timer of this.timers) clearTimeout(timer)
    this.timers.clear()
  }

  private twist = (open: number) => (open - 0.5) * 200

  private after(ms: number, change: () => void) {
    const timer = setTimeout(() => {
      this.timers.delete(timer)
      change()
      this.run()
    }, ms)
    this.timers.add(timer)
  }

  private springs = () => [
    this.open,
    this.spin,
    this.width,
    ...this.petals.flatMap((petal) => Object.values(petal)),
  ]

  private run() {
    if (this.calm) {
      for (const spring of this.springs()) spring.rest(spring.target)
      this.draw()
      return
    }
    if (this.frame) return
    this.last = performance.now()
    this.frame = requestAnimationFrame(this.tick)
  }

  private tick = (now: number) => {
    const springs = this.springs()
    // Small steps keep the springs from bursting after a slow frame.
    const steps = Math.min(8, Math.max(1, Math.round((now - this.last) / 8)))
    for (let step = 0; step < steps; step++) for (const spring of springs) spring.step(1 / 125)
    this.last = now
    this.draw()
    this.frame = springs.every((spring) => spring.still) ? 0 : requestAnimationFrame(this.tick)
  }

  private draw() {
    const open = this.open.value
    const turned = this.spin.value + this.twist(open)
    const size = 0.5 + open
    this.shapes = this.petals.map(({ grown, angle, side, x, y, lean }, index) => {
      const path = this.paths[index]!
      const scale = Math.max(0, grown.value) * (size > 1 ? 1 + (size - 1) * 0.35 : size) * (1 + lean.value)
      const flat = Math.abs(Math.cos(side.value * Math.PI)) * this.width.value
      // A pulled petal also swings toward the pull.
      const swing = degrees(x.value * 0.006 - y.value * 0.006)
      const turn = angle.value + turned + swing + axis
      const outline = side.value > 0.5
      path.setAttribute(
        "transform",
        `translate(${50 + x.value} ${50 + y.value}) rotate(${turn}) ` +
          `scale(${scale} ${scale * flat}) rotate(${-axis}) translate(-50 -50)`,
      )
      path.toggleAttribute("data-outline", outline)
      return { x: 50 + x.value, y: 50 + y.value, angle: radians(turn), long: scale, wide: scale * flat, outline }
    })
    this.onDraw?.()
  }
}
