import { Spring } from "@/home/spring"

// The logo looks the same after each quarter turn.
const quarter = 90
// Where the petal points, seen from the middle.
const axis = -127
const fastest = 2400
const step = 1 / 250

const clamp = (value: number, most: number) => Math.max(-most, Math.min(most, value))

/** Turns the flower in the 404. It draws only while something moves. */
class Pinwheel {
  private angle = 0
  private speed = 0
  private held = false
  // The petals trail behind the middle, each a little differently.
  private petals = [900, 760, 1050, 680].map((stiffness) => new Spring(0, stiffness, 15))
  private wind = new Spring(0, 120, 9)
  private frame = 0
  private last = 0
  private blades: SVGPathElement[][]
  private trails: SVGGElement[]
  private sides: SVGPathElement[]

  /** `calm` leaves only the turning by hand. */
  constructor(
    svg: SVGSVGElement,
    private calm: () => boolean,
  ) {
    const layers = [...svg.querySelectorAll("g")]
    this.blades = layers.map((layer) => [...layer.querySelectorAll("path")])
    this.trails = layers.slice(0, -1)
    this.sides = [...svg.querySelectorAll<SVGPathElement>(":scope > path")]
  }

  /** Adds speed in degrees per second, in the direction it already turns. */
  push(speed: number) {
    this.blow(this.speed < 0 ? -speed : speed)
  }

  blow(speed: number) {
    if (this.calm()) return
    this.speed = clamp(this.speed + speed, fastest)
    this.run()
  }

  hold() {
    this.held = true
    this.speed = 0
  }

  /** Follows the hand by an angle that took some seconds. */
  drag(angle: number, seconds: number) {
    this.angle += angle
    this.speed += (clamp(angle / Math.max(seconds, 0.004), fastest) - this.speed) * 0.4
    this.run()
  }

  /** `idle` is the time since the hand last moved. */
  release(idle: number) {
    this.held = false
    if (idle > 0.08) this.speed = 0
    this.run()
  }

  private run() {
    if (this.calm()) {
      if (!this.held) this.angle = Math.round(this.angle / quarter) * quarter
      this.speed = 0
      this.wind.rest(0)
      for (const petal of this.petals) petal.rest(this.angle)
      this.draw()
      return
    }
    if (this.frame) return
    this.last = performance.now()
    this.frame = requestAnimationFrame(this.tick)
  }

  private tick = (now: number) => {
    const steps = Math.min(16, Math.max(1, Math.round((now - this.last) / 1000 / step)))
    for (let index = 0; index < steps; index++) this.move()
    this.last = now
    const off = this.angle - Math.round(this.angle / quarter) * quarter
    const still =
      !this.held &&
      Math.abs(this.speed) < 0.5 &&
      Math.abs(off) < 0.05 &&
      [...this.petals, this.wind].every(({ value, target, velocity }) => Math.abs(target - value) < 0.05 && Math.abs(velocity) < 0.5)
    if (still) {
      this.angle = this.speed = 0
      this.wind.rest(0)
      for (const petal of this.petals) petal.rest(0)
    }
    this.draw()
    this.frame = still ? 0 : requestAnimationFrame(this.tick)
  }

  private move() {
    // A still hand holds it still.
    if (this.held) this.speed *= 1 - 12 * step
    else {
      this.angle += this.speed * step
      this.speed -= this.speed * 0.9 * step
      // Once slow, it swings into the nearest place where it is the logo again.
      if (Math.abs(this.speed) < 230) {
        const off = this.angle - Math.round(this.angle / quarter) * quarter
        this.speed -= (off * 75 + this.speed * 3.2) * step
      }
    }
    for (const petal of this.petals) {
      petal.target = this.angle
      petal.step(step)
    }
    this.wind.target = Math.min(1, Math.abs(this.speed) / 1500)
    this.wind.step(step)
  }

  private draw() {
    const wind = this.wind.value
    const blur = Math.min(1, Math.abs(this.speed) / 900)
    const size = `rotate(${axis}) scale(${1 + wind * 0.1} ${1 - wind * 0.3}) rotate(${-axis}) translate(-50 -50)`
    this.blades.forEach((blades, layer) => {
      // The last layer is the flower, the others are where it was a moment ago.
      const behind = (this.blades.length - 1 - layer) * clamp(this.speed * 0.013, 17)
      blades.forEach((blade, index) =>
        blade.setAttribute(
          "transform",
          `translate(50 50) rotate(${this.petals[index]!.value - behind + index * quarter}) ${size}`,
        ),
      )
    })
    this.trails.forEach((trail, index) => trail.setAttribute("opacity", String(blur * (index + 1) * 0.13)))
    // The digits give way to the wind.
    this.sides.forEach((side, index) => {
      const way = index ? 1 : -1
      const foot = index ? 163 : -38
      side.setAttribute("transform", `translate(${way * wind * 9}) rotate(${way * wind * 9} ${foot} 94) translate(${index ? 110 : -90})`)
    })
  }
}

const main = document.querySelector(".missing")!
const button = main.querySelector("button")!
const still = matchMedia("(prefers-reduced-motion: reduce)")
const wheel = new Pinwheel(main.querySelector("svg")!, () => still.matches)
const hand = { angle: 0, time: 0, moved: 0, down: false }

// The turn around the middle since the last event, in degrees.
const turn = (event: PointerEvent) => {
  const box = button.getBoundingClientRect()
  const x = event.clientX - box.left - box.width / 2
  const y = event.clientY - box.top - box.height / 2
  const angle = (Math.atan2(y, x) * 180) / Math.PI
  const seconds = (event.timeStamp - hand.time) / 1000
  // Close to the middle a small move is a large turn.
  const near = Math.hypot(x, y) < box.width * 0.1
  const change = near ? 0 : ((angle - hand.angle + 540) % 360) - 180
  hand.angle = angle
  hand.time = event.timeStamp
  return { change, seconds }
}
const release = (event: PointerEvent) => {
  if (hand.down) wheel.release((event.timeStamp - hand.time) / 1000)
  hand.down = false
}

button.hidden = false
button.addEventListener("pointerenter", turn)
button.addEventListener("pointerdown", (event) => {
  if (event.button) return
  button.setPointerCapture(event.pointerId)
  turn(event)
  hand.moved = 0
  hand.down = true
  wheel.hold()
})
button.addEventListener("pointermove", (event) => {
  const { change, seconds } = turn(event)
  hand.moved += Math.abs(change)
  if (hand.down) wheel.drag(change, seconds)
  else if (event.pointerType === "mouse") wheel.blow(change * 3)
})
button.addEventListener("pointerup", release)
button.addEventListener("pointercancel", release)
button.addEventListener("click", (event) => {
  // A drag ends with a click too. The keyboard's has no count.
  if (event.detail === 0 || hand.moved < 4) wheel.push(1100)
})
for (const link of main.querySelectorAll("a"))
  for (const type of ["pointerenter", "focus"]) link.addEventListener(type, () => wheel.push(420))
wheel.push(1300)
