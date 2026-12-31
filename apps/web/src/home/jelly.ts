export const columns = 56
export const rows = 12

const home = 110
const tension = 2000
const damping = 5.5
const reach = 34

/** A sheet of springs under the title. The letters move with it. */
export class Jelly {
  /** How far each point is from its place, as x and y in turn. */
  readonly moved = new Float32Array(columns * rows * 2)
  private speed = new Float32Array(columns * rows * 2)
  private held?: { x: number; y: number; dx: number; dy: number }

  constructor(
    public width: number,
    public height: number,
  ) {}

  /** Gives the points around a place a push. */
  push(x: number, y: number, dx: number, dy: number, radius = reach) {
    this.each((at, px, py) => {
      const near = Math.exp(-((px - x) ** 2 + (py - y) ** 2) / (2 * radius ** 2))
      this.speed[at]! += dx * near
      this.speed[at + 1]! += dy * near
    })
  }

  /** Throws everything around a place outward. */
  burst(x: number, y: number, force: number, radius = 90) {
    this.each((at, px, py) => {
      const [dx, dy] = [px - x, py - y]
      const far = Math.hypot(dx, dy) || 1
      const near = Math.exp(-((far / radius) ** 2)) * force
      this.speed[at]! += (dx / far) * near
      this.speed[at + 1]! += (dy / far) * near
    })
  }

  hold(x: number, y: number) {
    this.held = { x, y, dx: 0, dy: 0 }
  }

  drag(dx: number, dy: number) {
    if (!this.held) return
    // Ink gives way less the further it is pulled.
    const far = Math.hypot(dx, dy) || 1
    const give = (76 * (1 - Math.exp(-far / 76))) / far
    Object.assign(this.held, { dx: dx * give, dy: dy * give })
  }

  release() {
    this.held = undefined
  }

  get grabbed() {
    return this.held !== undefined
  }

  /** Returns whether anything still moves. */
  step(seconds: number) {
    const steps = Math.min(8, Math.max(1, Math.round(seconds * 240)))
    const time = 1 / 240
    for (let step = 0; step < steps; step++) this.advance(time)
    let most = 0
    for (let at = 0; at < this.moved.length; at++)
      most = Math.max(most, Math.abs(this.moved[at]!), Math.abs(this.speed[at]!) / 20)
    if (most > 0.02 || this.held) return true
    this.moved.fill(0)
    this.speed.fill(0)
    return false
  }

  private advance(time: number) {
    const { moved, speed, held } = this
    const wide = columns * 2
    for (let row = 0; row < rows; row++)
      for (let column = 0; column < columns; column++)
        for (let axis = 0; axis < 2; axis++) {
          const at = (row * columns + column) * 2 + axis
          const here = moved[at]!
          let pull = 0
          if (column > 0) pull += moved[at - 2]! - here
          if (column < columns - 1) pull += moved[at + 2]! - here
          if (row > 0) pull += moved[at - wide]! - here
          if (row < rows - 1) pull += moved[at + wide]! - here
          speed[at]! += (pull * tension - here * home - speed[at]! * damping) * time
        }
    for (let at = 0; at < moved.length; at++) moved[at]! += speed[at]! * time
    if (!held) return
    this.each((at, px, py) => {
      const near = Math.exp(-((px - held.x) ** 2 + (py - held.y) ** 2) / (2 * 24 ** 2))
      moved[at]! += (held.dx - moved[at]!) * near * 0.6
      moved[at + 1]! += (held.dy - moved[at + 1]!) * near * 0.6
    })
  }

  private each(visit: (at: number, x: number, y: number) => void) {
    for (let row = 0; row < rows; row++)
      for (let column = 0; column < columns; column++)
        visit(
          (row * columns + column) * 2,
          ((column + 0.5) / columns) * this.width,
          ((row + 0.5) / rows) * this.height,
        )
  }
}
