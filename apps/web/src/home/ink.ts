import { curveDistances, distances } from "@/home/distance"
import { most, petal, type Shape } from "@/home/flower"
import { columns, Jelly, rows } from "@/home/jelly"

/** A rounded box of ink. It is stretched along `angle`, and only melts into the rest while it is opaque. */
export interface Drop {
  x: number
  y: number
  width: number
  height: number
  radius: number
  stretch?: number
  angle?: number
  opacity?: number
}

const drops = 20
/** The room around the title that its letters can be pulled into. */
export const margin = 60
// How far around the letters their distances are known.
const near = 8
const fine = 3
const petalPixels = 160
// Only the tiles that ink can reach are drawn, because each pixel costs a lot.
const tile = 40

const vertex = `#version 300 es
in vec2 corner;
uniform vec2 size;
uniform float ratio;
void main() { gl_Position = vec4(corner * ratio / size * vec2(2, -2) + vec2(-1, 1), 0, 1); }`

// Everything is a distance in CSS pixels to the edge of the ink. That lets shapes melt, grow and turn into outlines.
const fragment = `#version 300 es
precision highp float;
uniform vec2 size;
uniform float ratio, time, form, spread, ripple, unit;
uniform vec3 color;
uniform vec4 title, press;
uniform vec2 impact;
uniform sampler2D letters, jelly, leaf;
uniform vec4 petals[${most}], sides[${most}];
uniform vec4 boxes[${drops}], looks[${drops}];
uniform float stretches[${drops}];
out vec4 ink;

vec2 turn(vec2 p, vec2 t) { return vec2(p.x * t.x - p.y * t.y, p.x * t.y + p.y * t.x); }
float box(vec2 p, vec2 half_, float r) {
  vec2 q = abs(p) - half_ + r;
  return length(max(q, 0.)) + min(max(q.x, q.y), 0.) - r;
}
float melt(float a, float b, float k) {
  float h = max(k - abs(a - b), 0.) / k;
  return min(a, b) - h * h * k * .25;
}
// Melted and squeezed shapes are not quite true distances, so this looks at how fast they change.
float cover(float d) { return clamp(.5 - d / max(length(vec2(dFdx(d), dFdy(d))), .2 / ratio), 0., 1.); }
float outline(float d, float w, float on) { return mix(d, abs(d + w) - w, on); }

float letter(vec2 p) {
  vec2 at = p - texture(jelly, clamp((p - title.xy) / title.zw, 0., 1.)).xy - press.xy;
  vec2 held = clamp(at, vec2(0), press.zw);
  return texture(letters, held / press.zw).r + length(at - held);
}

float word(vec2 p) {
  if (form >= 1.) return letter(p);
  if (spread <= 0.) return 1e3;
  // The letters stand up out of the puddle, from the splash outward, and overshoot. The puddle drains into them.
  float t = clamp(form * 1.9 - abs(p.x - impact.x) / title.z * 1.35, 0., 1.);
  float tall = 1. - exp(-5.5 * t) * cos(t * 10.5);
  tall = mix(tall, 1., smoothstep(.75, 1., t));
  float drained = smoothstep(0., .5, t);
  float wave = (sin(p.x * .07 - time * 16.) + sin(p.x * .031 + time * 11.) * .7) * ripple;
  float high = mix(5. + 9. * (1. - spread), -3., drained);
  // Thick in the middle and thin at its ends, as a puddle seen from the side.
  float wide = max(12., spread * (press.z * .5 + 6.));
  float middle = mix(impact.x, press.x + press.z * .5, spread);
  float off = (p.x - middle) / wide;
  float thick = high * (.45 + .55 * sqrt(max(0., 1. - off * off)));
  float d = box(p - vec2(middle, impact.y + wave), vec2(wide, max(thick, .01)), max(thick, .01)) - min(high, 0.);
  if (tall < .02) return d;
  vec2 q = vec2(p.x, impact.y + (p.y - impact.y) / tall);
  return melt(letter(q) * min(tall, 1.), d, 1. + 11. * (1. - drained) * smoothstep(.02, .45, tall));
}

float flower(vec2 p) {
  float d = 1e3;
  for (int i = 0; i < ${most}; i++) {
    vec4 side = sides[i];
    if (side.z <= 0.) continue;
    if (distance(p, petals[i].xy) * side.x > unit * .75 + 24. * side.x) continue;
    vec2 q = turn(p - petals[i].xy, vec2(petals[i].z, -petals[i].w)) * side.xy;
    q = turn(q, vec2(${Math.cos((-127 * Math.PI) / 180)}, ${Math.sin((-127 * Math.PI) / 180)})) / unit + .5;
    vec2 held = clamp(q, 0., 1.);
    float one = (texture(leaf, held).r + length(q - held) * 100.) * side.z;
    d = min(d, outline(one, 2.6, side.w));
  }
  return d;
}

void main() {
  vec2 p = vec2(gl_FragCoord.x, size.y - gl_FragCoord.y) / ratio;
  // Past this distance nothing shows or melts, so shapes further away can be left out.
  float d = min(min(word(p), flower(p)), 24.);
  float faded = 0.;
  for (int i = 0; i < ${drops}; i++) {
    vec4 look = looks[i];
    if (look.w <= 0.) continue;
    float s = stretches[i];
    vec2 q = turn(p - boxes[i].xy, vec2(look.y, -look.z));
    q = turn(q * vec2(1. / s, s), look.yz);
    float one = box(q, boxes[i].zw, look.x) / s;
    if (look.w < 1.) faded = max(faded, cover(one) * look.w);
    else d = melt(d, one, 15.);
  }
  float a = max(cover(d), faded);
  ink = vec4(color * a, a);
}`

type Place = { left: number; top: number }

/** Draws the title, the logo and loose drops as one liquid. Null where the browser has no WebGL 2. */
export class Ink {
  static async create(
    stage: HTMLElement,
    canvas: HTMLCanvasElement,
    title: HTMLElement,
    logo: Element,
    font: Promise<unknown>,
  ) {
    const gl = canvas.getContext("webgl2", { alpha: true, antialias: false, premultipliedAlpha: true })
    if (!gl) return null
    try {
      const program = compile(gl)
      // The browser compiles on the side while the font loads.
      await font
      const side = gl.getExtension("KHR_parallel_shader_compile")
      while (side && !gl.isContextLost() && !gl.getProgramParameter(program, side.COMPLETION_STATUS_KHR))
        await new Promise((resolve) => setTimeout(resolve, 4))
      if (!gl.getProgramParameter(program, gl.LINK_STATUS)) throw Error(gl.getProgramInfoLog(program) ?? "program")
      return new Ink(stage, canvas, title, logo, gl, program)
    } catch (error) {
      console.warn(error)
      return null
    }
  }

  readonly jelly = new Jelly(1, 1)
  drops: Drop[] = []
  /** From nothing at 0, over a puddle, to the letters at 1. */
  form = 1
  spread = 0
  ripple = 0
  impact = { x: 0, y: 0 }
  private shapes: Shape[] = []
  private box = { x: 0, y: 0, width: 1, height: 1 }
  private press = { x: 0, y: 0, width: 1, height: 1 }
  private tiles = new Uint8Array(0)
  private moves = false
  private middle = { x: 0, y: 0, unit: 1 }
  private frame = 0
  private last = 0
  private spots = new Map<string, WebGLUniformLocation | null>()
  private textures: WebGLTexture[]
  private watcher: ResizeObserver

  private constructor(
    private stage: HTMLElement,
    private canvas: HTMLCanvasElement,
    private title: HTMLElement,
    private logo: Element,
    private gl: WebGL2RenderingContext,
    private program: WebGLProgram,
  ) {
    gl.useProgram(this.program)
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer())
    gl.enableVertexAttribArray(0)
    gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0)
    this.textures = ["letters", "jelly", "leaf"].map((name, unit) => {
      const texture = gl.createTexture()
      gl.activeTexture(gl.TEXTURE0 + unit)
      gl.bindTexture(gl.TEXTURE_2D, texture)
      for (const side of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T])
        gl.texParameteri(gl.TEXTURE_2D, side, gl.CLAMP_TO_EDGE)
      for (const filter of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER])
        gl.texParameteri(gl.TEXTURE_2D, filter, gl.LINEAR)
      gl.uniform1i(this.spot(name), unit)
      return texture
    })
    gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1)
    this.pressLeaf()
    this.measure()
    this.watcher = new ResizeObserver(() => this.measure())
    this.watcher.observe(stage)
    this.watcher.observe(title)
  }

  /** The line that the letters stand on. */
  baseline = 0
  /** The place of the title, where the jelly starts. */
  get origin() {
    return this.box
  }

  setShapes(shapes: Shape[]) {
    this.shapes = shapes
    this.wake()
  }

  wake = () => {
    if (this.frame) return
    this.last = performance.now()
    this.frame = requestAnimationFrame(this.tick)
  }

  stop() {
    cancelAnimationFrame(this.frame)
    this.frame = -1
    this.watcher.disconnect()
    for (const texture of this.textures) this.gl.deleteTexture(texture)
    this.gl.deleteProgram(this.program)
  }

  private tick = (now: number) => {
    const seconds = Math.min(0.05, (now - this.last) / 1000)
    this.last = now
    this.moves = this.jelly.step(seconds)
    this.draw(now / 1000)
    this.frame = this.moves || this.form < 1 ? requestAnimationFrame(this.tick) : 0
  }

  /** Draws in this very frame, for taking over from an element without a gap. */
  drawNow() {
    this.draw(performance.now() / 1000)
  }

  private draw(time: number) {
    const { gl, canvas, box, middle } = this
    const ratio = canvas.width / this.stage.clientWidth
    gl.viewport(0, 0, canvas.width, canvas.height)
    gl.activeTexture(gl.TEXTURE1)
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RG16F, columns, rows, 0, gl.RG, gl.FLOAT, this.jelly.moved)
    const [red, green, blue] = this.color()
    gl.uniform3f(this.spot("color"), red, green, blue)
    gl.uniform2f(this.spot("size"), canvas.width, canvas.height)
    gl.uniform4f(this.spot("title"), box.x, box.y, box.width, box.height)
    const { press } = this
    gl.uniform4f(this.spot("press"), press.x, press.y, press.width, press.height)
    gl.uniform2f(this.spot("impact"), this.impact.x, this.impact.y)
    const { form, spread, ripple } = this
    const plain = { ratio, form, spread, ripple, time: time % 1000, unit: middle.unit * 100 }
    for (const [name, value] of Object.entries(plain)) gl.uniform1f(this.spot(name), value)

    const petals = new Float32Array(most * 4)
    const sides = new Float32Array(most * 4)
    this.shapes.forEach(({ x, y, angle, long, wide, outline }, index) => {
      const small = Math.min(long, wide)
      if (small < 0.004) return
      petals.set([middle.x + (x - 50) * middle.unit, middle.y + (y - 50) * middle.unit], index * 4)
      petals.set([Math.cos(angle), Math.sin(angle)], index * 4 + 2)
      sides.set([1 / long, 1 / wide, small * middle.unit, outline ? 1 : 0], index * 4)
    })
    gl.uniform4fv(this.spot("petals"), petals)
    gl.uniform4fv(this.spot("sides"), sides)

    const boxes = new Float32Array(drops * 4)
    const looks = new Float32Array(drops * 4)
    const stretches = new Float32Array(drops).fill(1)
    this.drops.slice(0, drops).forEach((drop, index) => {
      const { x, y, width, height, radius, stretch = 1, angle = 0, opacity = 1 } = drop
      boxes.set([x, y, width / 2, height / 2], index * 4)
      looks.set([radius, Math.cos(angle), Math.sin(angle), width > 0 ? opacity : 0], index * 4)
      stretches[index] = stretch
    })
    gl.uniform4fv(this.spot("boxes"), boxes)
    gl.uniform4fv(this.spot("looks"), looks)
    gl.uniform1fv(this.spot("stretches"), stretches)
    const corners = this.lay()
    gl.bufferData(gl.ARRAY_BUFFER, corners, gl.STREAM_DRAW)
    gl.clear(gl.COLOR_BUFFER_BIT)
    gl.drawArrays(gl.TRIANGLES, 0, corners.length / 2)
  }

  // Two triangles for each run of tiles that ink can reach.
  private lay() {
    const across = Math.ceil(this.stage.clientWidth / tile)
    const down = Math.ceil(this.stage.clientHeight / tile)
    if (this.tiles.length !== across * down) this.tiles = new Uint8Array(across * down)
    const { tiles, box, press, middle } = this
    tiles.fill(0)
    const mark = (x: number, y: number, wide: number, high: number) => {
      const [left, right] = [Math.floor((x - wide) / tile), Math.floor((x + wide) / tile)]
      const [top, bottom] = [Math.floor((y - high) / tile), Math.floor((y + high) / tile)]
      for (let row = Math.max(0, top); row <= Math.min(down - 1, bottom); row++)
        tiles.fill(1, row * across + Math.max(0, left), row * across + Math.max(0, Math.min(across, right + 1)))
    }
    if (this.form >= 1 || this.spread > 0) {
      const free = this.moves || this.form < 1
      const place = free ? box : press
      const [wide, high] = [place.width / 2 + (free ? 20 : 0), place.height / 2 + (free ? 20 : 0)]
      mark(place.x + place.width / 2, place.y + place.height / 2, wide, high)
    }
    for (const { x, y, long, wide } of this.shapes) {
      if (Math.min(long, wide) < 0.004) continue
      const reach = Math.max(long, wide) * middle.unit * 62 + 4
      mark(middle.x + (x - 50) * middle.unit, middle.y + (y - 50) * middle.unit, reach, reach)
    }
    for (const { x, y, width, height, stretch = 1 } of this.drops) {
      const reach = (Math.max(width, height) / 2) * Math.max(stretch, 1 / stretch) + 16
      mark(x, y, reach, reach)
    }
    const corners: number[] = []
    for (let row = 0; row < down; row++)
      for (let from = 0; from < across; from++) {
        if (!tiles[row * across + from]) continue
        let to = from
        while (to < across && tiles[row * across + to]) to++
        const [left, right, top, bottom] = [from * tile, to * tile, row * tile, (row + 1) * tile]
        corners.push(left, top, right, top, left, bottom, left, bottom, right, top, right, bottom)
        from = to
      }
    return new Float32Array(corners)
  }

  // The page names its colors in any space. A pixel of a canvas has them in sRGB.
  private color = () => {
    const name = getComputedStyle(this.stage).color
    if (this.known.name !== name) {
      const brush = new OffscreenCanvas(1, 1).getContext("2d")!
      brush.fillStyle = name
      brush.fillRect(0, 0, 1, 1)
      const [red, green, blue] = brush.getImageData(0, 0, 1, 1).data
      this.known = { name, rgb: [red! / 255, green! / 255, blue! / 255] }
    }
    return this.known.rgb
  }
  private known: { name: string; rgb: [number, number, number] } = { name: "", rgb: [0, 0, 0] }

  private measure() {
    const { stage, canvas, title, logo } = this
    const ratio = Math.min(2, Math.max(1, devicePixelRatio))
    canvas.width = Math.round(stage.clientWidth * ratio)
    canvas.height = Math.round(stage.clientHeight * ratio)
    const from = stage.getBoundingClientRect()
    const mark = logo.getBoundingClientRect()
    const unit = mark.width / 100
    this.middle = { x: mark.x - from.x + unit * 50, y: mark.y - from.y + unit * 50, unit }
    this.pressTitle(title, from)
    this.wake()
  }

  // Draws each letter where the browser has put it, so spacing and kerning are the same.
  private pressTitle(title: HTMLElement, from: Place) {
    const text = title.firstChild as Text
    const range = document.createRange()
    range.selectNodeContents(title)
    const { left, top, width, height } = range.getBoundingClientRect()
    const box = {
      x: left - from.left - margin,
      y: top - from.top - margin,
      width: width + margin * 2,
      height: height + margin * 2,
    }
    const brush = new OffscreenCanvas(
      Math.ceil((width + near * 2) * fine),
      Math.ceil((height + near * 2) * fine),
    ).getContext("2d", { willReadFrequently: true })!
    const { fontWeight, fontSize, fontFamily } = getComputedStyle(title)
    brush.scale(fine, fine)
    brush.font = `${fontWeight} ${fontSize} ${fontFamily}`
    const ascent = brush.measureText("L").fontBoundingBoxAscent
    for (let at = 0; at < text.length; at++) {
      range.setStart(text, at)
      range.setEnd(text, at + 1)
      const letter = range.getBoundingClientRect()
      brush.fillText(text.data[at]!, letter.left - left + near, letter.top - top + near + ascent)
    }
    const { width: across, height: down } = brush.canvas
    this.baseline = box.y + margin + ascent
    this.box = box
    this.press = {
      x: box.x + margin - near,
      y: box.y + margin - near,
      width: across / fine,
      height: down / fine,
    }
    this.jelly.width = this.box.width
    this.jelly.height = this.box.height
    this.upload(0, distances(brush.getImageData(0, 0, across, down)), across, down, 1 / fine)
  }

  // One petal, in units of the drawing.
  private pressLeaf() {
    this.upload(2, curveDistances(petal, petalPixels), petalPixels, petalPixels, 1)
  }

  private upload(unit: number, field: Float32Array, width: number, height: number, scale: number) {
    const { gl } = this
    gl.activeTexture(gl.TEXTURE0 + unit)
    const data = field.map((value) => value * scale)
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.R16F, width, height, 0, gl.RED, gl.FLOAT, data)
  }

  private spot(name: string) {
    if (!this.spots.has(name)) this.spots.set(name, this.gl.getUniformLocation(this.program, name))
    return this.spots.get(name)!
  }
}

function compile(gl: WebGL2RenderingContext) {
  const program = gl.createProgram()
  for (const [type, source] of [
    [gl.VERTEX_SHADER, vertex],
    [gl.FRAGMENT_SHADER, fragment],
  ] as const) {
    const shader = gl.createShader(type)!
    gl.shaderSource(shader, source)
    gl.compileShader(shader)
    gl.attachShader(program, shader)
  }
  gl.bindAttribLocation(program, 0, "corner")
  gl.linkProgram(program)
  return program
}
