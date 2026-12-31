import { useEffect, useState } from "react"
import { Link } from "@tanstack/react-router"
import type { Section } from "@/content"

// The last heading that has passed the top of the window, or the last one at the end of the page.
function sectionInView(sections: Section[]) {
  const page = document.documentElement
  if (scrollY > 0 && innerHeight + scrollY >= page.scrollHeight - 3) return sections.at(-1)
  const passed = sections.findLast(
    ({ id }) => (document.getElementById(id)?.getBoundingClientRect().top ?? Infinity) < 152,
  )
  return passed ?? sections[0]
}

export function Toc({ sections }: { sections: Section[] }) {
  const [active, setActive] = useState<string>()
  useEffect(() => {
    const update = () => setActive(sectionInView(sections)?.id)
    update()
    window.addEventListener("scroll", update, { passive: true })
    return () => window.removeEventListener("scroll", update)
  }, [sections])
  return (
    <aside className="toc" aria-label="On this page">
      <strong>On this page</strong>
      {sections.map(({ id, label }) => (
        <Link
          key={id}
          to="."
          search
          hash={id}
          activeOptions={{ includeHash: true }}
          activeProps={{}}
          className={id === active ? "selected" : undefined}
        >
          {label}
        </Link>
      ))}
    </aside>
  )
}
