const far = 1e10

/** How far each pixel of a drawing is from its edge, in pixels: below zero inside. */
export function distances({ data, width, height }: ImageData) {
  const size = width * height
  const outside = new Float64Array(size)
  const inside = new Float64Array(size)
  for (let at = 0; at < size; at++) {
    // The softness of an edge pixel tells where in the pixel the edge is.
    const cover = data[at * 4 + 3]! / 255
    const off = 0.5 - cover
    outside[at] = cover === 1 ? 0 : cover === 0 ? far : Math.max(0, off) ** 2
    inside[at] = cover === 1 ? far : cover === 0 ? 0 : Math.max(0, -off) ** 2
  }
  spread(outside, width, height)
  spread(inside, width, height)
  return Float32Array.from(outside, (value, at) => Math.sqrt(value) - Math.sqrt(inside[at]!))
}

/**
 * The same for one closed curve of `M` and `C` commands on a drawing of 100 by 100, in its units.
 * Measuring the curve itself needs no drawing, and gives smooth edges at any size.
 */
export function curveDistances(path: string, size: number) {
  const numbers = path.match(/[\d.]+/g)!.map(Number)
  const points = [numbers.slice(0, 2)]
  for (let at = 2; at < numbers.length; at += 6) {
    const [x0, y0] = points.at(-1)!
    const [x1, y1, x2, y2, x3, y3] = numbers.slice(at, at + 6)
    for (let step = 1; step <= 16; step++) {
      const t = step / 16
      const [a, b, c, d] = [(1 - t) ** 3, 3 * t * (1 - t) ** 2, 3 * t * t * (1 - t), t ** 3]
      points.push([a * x0! + b * x1! + c * x2! + d * x3!, a * y0! + b * y1! + c * y2! + d * y3!])
    }
  }
  // Plain numbers in flat arrays, because the inner loop runs a million times before the page opens.
  const count = points.length - 1
  const [xs, ys] = [0, 1].map((axis) => Float64Array.from(points, (point) => point[axis]!)) as [Float64Array, Float64Array]
  const field = new Float32Array(size * size)
  for (let row = 0, at = 0; row < size; row++) {
    const y = ((row + 0.5) / size) * 100
    for (let column = 0; column < size; column++, at++) {
      const x = ((column + 0.5) / size) * 100
      let near = far
      let inside = false
      for (let index = 0; index < count; index++) {
        const ax = xs[index]!
        const ay = ys[index]!
        const by = ys[index + 1]!
        const dx = xs[index + 1]! - ax
        const dy = by - ay
        let along = ((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy)
        along = along < 0 ? 0 : along > 1 ? 1 : along
        const offX = x - ax - dx * along
        const offY = y - ay - dy * along
        const off = offX * offX + offY * offY
        if (off < near) near = off
        if (ay > y !== by > y && x < ax + ((y - ay) / dy) * dx) inside = !inside
      }
      field[at] = Math.sqrt(near) * (inside ? -1 : 1)
    }
  }
  return field
}

// The exact squared distance, first along the columns and then along the rows (Felzenszwalb and Huttenlocher).
function spread(grid: Float64Array, width: number, height: number) {
  const longest = Math.max(width, height)
  const values = new Float64Array(longest)
  const bounds = new Float64Array(longest + 1)
  const roots = new Uint16Array(longest)
  const line = (offset: number, stride: number, length: number) => {
    let last = 0
    roots[0] = 0
    bounds[0] = -far
    bounds[1] = far
    for (let at = 0; at < length; at++) values[at] = grid[offset + at * stride]!
    for (let at = 1; at < length; at++) {
      let cross: number
      do {
        const root = roots[last]!
        cross = (values[at]! - values[root]! + at * at - root * root) / (at - root) / 2
      } while (cross <= bounds[last]! && --last > -1)
      last++
      roots[last] = at
      bounds[last] = cross
      bounds[last + 1] = far
    }
    for (let at = 0, part = 0; at < length; at++) {
      while (bounds[part + 1]! < at) part++
      const root = roots[part]!
      grid[offset + at * stride] = values[root]! + (at - root) ** 2
    }
  }
  for (let x = 0; x < width; x++) line(x, width, height)
  for (let y = 0; y < height; y++) line(y * width, 1, width)
}
