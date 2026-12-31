import { type Drop, type Ink, margin } from "@/home/ink"

export interface Box {
  x: number
  y: number
  width: number
  height: number
  radius: number
}

interface Scene {
  ink: Ink
  /** Where the drop at the top edge hangs by now. */
  hanging: { x: number; y: number }
  /** The middle of the logo. */
  middle: { x: number; y: number }
  /** The part of each control that a drop turns into. */
  parts: Box[]
  land: (index: number) => void
  /** Plays with the control. `progress` goes from 0 to 1. */
  play: (index: number, progress: number) => void
  grow: (index: number) => void
  done: () => void
}

const size = 15
const hang = 11
const falling = 0.4
const splash = 0.62
const dripping = 0.96
const swelling = 0.26
const gravity = 3400
const playing = 0.7

const clamp = (value: number) => Math.min(1, Math.max(0, value))
const smooth = (t: number) => t * t * (3 - 2 * t)
const mix = (from: number, to: number, t: number) => from + (to - from) * t
const round = (x: number, y: number, radius: number): Drop => ({
  ...{ x, y, radius },
  width: radius * 2,
  height: radius * 2,
})

/**
 * A drop lets go of the top edge, falls and splashes. The puddle rises into the title, what flies up becomes the logo, and
 * what drips from the title becomes the controls.
 */
export function playIntro({ ink, hanging, middle, parts, land, play, grow, done }: Scene) {
  const { x: left, y: top, width } = ink.origin
  const floor = ink.baseline
  const impact = { x: hanging.x, y: floor }
  // A drop that has hung for a while is ready to fall.
  const swell = 0.14 + 0.24 * clamp((hang - hanging.y) / (hang + size))
  const hit = swell + falling
  const past = new Set<string>()
  const once = (name: string, run: () => void) => {
    if (past.has(name)) return
    past.add(name)
    run()
  }
  Object.assign(ink, { impact, form: 0, spread: 0, ripple: 0 })
  let start = 0
  let frame = 0

  // Up from the splash and over the top, as thrown.
  function thrown(to: { x: number; y: number }, t: number, over: number, radius: number): Drop {
    const at = (t: number) => ({
      x: mix(impact.x, to.x, t),
      y: mix(impact.y, to.y, t) - over * 4 * t * (1 - t),
    })
    const [here, next] = [at(t), at(t + 0.01)]
    const [dx, dy] = [next.x - here.x, next.y - here.y]
    return {
      ...round(here.x, here.y, radius),
      stretch: 1 + Math.min(0.6, Math.hypot(dx, dy) / 12),
      angle: Math.atan2(dy, dx),
    }
  }

  function tick(now: number) {
    start ||= now
    const time = (now - start) / 1000
    const drops: Drop[] = []
    let last = 0

    if (time < swell) {
      // The neck gets thinner until it breaks.
      const t = smooth(time / swell)
      const y = mix(hanging.y, hang + 7, t)
      drops.push({ ...round(impact.x, y, size), stretch: 1 + t * 0.16, angle: Math.PI / 2 })
      drops.push({ ...round(impact.x, -4, 11 * (1 - t * 0.6)), width: 34 })
    } else if (time < hit) {
      const t = (time - swell) / falling
      const y = mix(hang + 7, impact.y, t ** 2)
      drops.push({ ...round(impact.x, y, size), stretch: 1.08 + t * 0.08, angle: Math.PI / 2 })
      // The rest of the neck snaps back.
      const back = 1 - clamp(t / 0.3)
      if (back > 0) drops.push({ ...round(impact.x, -4 - (1 - back) * 6, 6 * back), width: 34 * back })
      // The tail gets longer with the speed.
      const long = 0.55 + t * 0.75
      for (const [behind, radius] of [
        [15, 6.5],
        [25, 3.4],
        [34, 1.6],
      ] as const)
        drops.push(round(impact.x, y - behind * long, radius))
    } else {
      const since = time - hit
      ink.spread = 1 - Math.pow(2, -9 * clamp(since / 0.7))
      ink.ripple = 5 * Math.exp(-since * 3.4)
      ink.form = clamp((since - 0.2) / 1.15)
      once("shake", () => ink.jelly.burst(impact.x - left, impact.y - top, 420, 170))

      // The jet that shoots up from the middle of a splash. The drops of the logo break off its tip.
      const jet = since / 0.42
      if (jet < 1) {
        const tall = 62 * Math.sin(Math.PI * Math.sqrt(jet))
        const wide = mix(9, 5, jet)
        drops.push({ x: impact.x, y: impact.y - tall / 2, width: wide, height: tall + wide, radius: wide / 2 })
        const foot = Math.sin(Math.PI * Math.sqrt(jet))
        drops.push({ x: impact.x, y: impact.y - foot * 5, width: 46 * foot, height: 13 * foot, radius: 6.5 * foot })
      }
      // Crumbs to both sides, which fall back in.
      for (let index = 0; index < 6; index++) {
        const side = index % 2 ? 1 : -1
        const far = Math.floor(index / 2)
        const t = since / (0.34 + far * 0.09)
        const to = { x: impact.x + side * (34 + far * 36 + index * 3), y: impact.y }
        if (t > 0.3 && t < 1) drops.push(thrown(to, t, 26 + far * 22 + index * 2, (5 - far * 1.1) * clamp((t - 0.3) * 8)))
      }
      for (let index = 0; index < 4; index++) {
        const t = (since - 0.08 - index * 0.065) / splash
        if (t > 0 && t < 1) drops.push(thrown(middle, t, 74 - index * 12, 8.5 * clamp(0.5 + t * 3)))
        else if (t >= 1) once("grow" + index, () => grow(index))
      }
    }

    // From the last row up, so that no drip falls past a finished control.
    parts.forEach((part, index) => {
      const leave = hit + dripping + (parts.length - 1 - index) * 0.13
      const free = leave + swelling
      const high = part.y - floor
      // From under the last letters, which end before the controls do.
      const from = Math.min(part.x, left + width - margin - 12 - index * 22)
      const landed = free + Math.sqrt((2 * high) / gravity)
      last = Math.max(last, landed + playing + 0.2)
      if (time < leave) return
      if (time < free) {
        const t = smooth((time - leave) / swelling)
        drops.push({ ...round(from, floor + t * 9 - 6, 8.5 * t), stretch: 1 + t * 0.2, angle: Math.PI / 2 })
      } else if (time < landed) {
        once("drip" + index, () => ink.jelly.push(from - left, floor - top, 0, -260, 22))
        const fallen = clamp((gravity * (time - free) ** 2) / 2 / high)
        const shape = smooth(clamp((fallen - 0.6) / 0.4))
        const across = part.x - from
        const gone = (time - free) / (landed - free)
        drops.push({
          x: from + across * gone,
          y: mix(floor + 3, part.y, fallen),
          width: mix(17, part.width, shape),
          height: mix(17, part.height, shape),
          radius: mix(8.5, part.radius, shape),
          stretch: 1 + Math.sqrt(fallen) * 0.5 * (1 - shape),
          angle: mix(Math.atan2(2 * high * gone, across), Math.PI / 2, shape),
        })
      } else {
        once("land" + index, () => land(index))
        const opacity = 0.99 * (1 - clamp((time - landed) / 0.18))
        if (opacity > 0) drops.push({ ...part, opacity })
        play(index, clamp((time - landed - 0.1) / playing))
      }
    })

    ink.drops = drops
    ink.wake()
    if (time > last) return done()
    frame = requestAnimationFrame(tick)
  }

  tick(performance.now())
  ink.drawNow()

  return () => {
    cancelAnimationFrame(frame)
    Object.assign(ink, { drops: [], form: 1, spread: 0, ripple: 0 })
    ink.wake()
  }
}

/**
 * Throws a drop from a button into the title. It runs through the letters as a wave, and jumps out
 * at the other end into the logo.
 */
export function throwDrop(ink: Ink, from: { x: number; y: number }, to: { x: number; y: number }, land: () => void) {
  const { x: left, y: top, width, height } = ink.origin
  const line = top + height / 2
  const enter = { x: Math.min(from.x, left + width - margin + 3), y: line }
  const leave = { x: Math.max(to.x, left + margin + 14), y: top + margin + 4 }
  const [rising, running, jumping] = [0.26, 0.3, 0.3]
  const start = performance.now()
  let before = start
  let mine: Drop | undefined

  // Small where it goes in and comes out, so that it does not cover the letters.
  const soft = (away: number) => clamp(away / 0.09)
  function show(drop?: Drop) {
    ink.drops = ink.drops.filter((other) => other !== mine)
    if (drop) ink.drops.push(drop)
    mine = drop
    ink.wake()
  }
  function along(a: { x: number; y: number }, b: { x: number; y: number }, t: number, over: number, radius: number) {
    const at = (t: number) => [mix(a.x, b.x, t), mix(a.y, b.y, t) - over * 4 * t * (1 - t)] as const
    const [[x, y], [nextX, nextY]] = [at(t), at(t + 0.02)]
    const [dx, dy] = [nextX - x, nextY - y]
    return { ...round(x, y, radius), stretch: 1 + Math.min(0.45, Math.hypot(dx, dy) / 14), angle: Math.atan2(dy, dx) }
  }
  function tick(now: number) {
    const time = Math.max(0, now - start) / 1000
    const passed = Math.min(0.05, Math.max(0, now - before) / 1000)
    before = now
    if (time < rising) show(along(from, enter, time / rising, 26, 7.5 * soft(rising - time)))
    else if (time < rising + running) {
      if (mine) ink.jelly.burst(enter.x - left, enter.y - top, 260, 40)
      show()
      const x = mix(enter.x, leave.x, (time - rising) / running)
      ink.jelly.push(x - left, height / 2, 0, -13000 * passed, 20)
    } else if (time < rising + running + jumping) {
      if (!mine) ink.jelly.push(leave.x - left, height / 2, 0, 330, 26)
      show(along(leave, to, (time - rising - running) / jumping, 22, 7.5 * soft(time - rising - running)))
    } else {
      show()
      return land()
    }
    requestAnimationFrame(tick)
  }
  tick(start)
}
