import { four, petal } from "@/ink-shapes"
// Vite makes one file of what a worker needs, and that is all this wants of it.
import pinwheel from "@/pinwheel?worker&url"

const petals = [0, 90, 180, 270].map((angle) => <path key={angle} d={petal} transform={`rotate(${angle} 50 50)`} />)

/** Nothing hydrates this page, so the flower turns by a small script of its own. */
export function NotFound() {
  return (
    <main className="missing" id="content">
      <div>
        <svg viewBox="-90 0 271 100" aria-hidden="true">
          <path d={four} transform="translate(-90)" />
          <path d={four} transform="translate(110)" />
          <g opacity="0">{petals}</g>
          <g opacity="0">{petals}</g>
          <g opacity="0">{petals}</g>
          <g>{petals}</g>
        </svg>
        <button type="button" aria-label="Spin the flower" hidden />
      </div>
      <h1>Page not found</h1>
      <nav>
        <a href="/">Home</a>
        <a href="/docs">Docs</a>
        <a href="/components/rune">Components</a>
      </nav>
      <script type="module" src={pinwheel} />
    </main>
  )
}
