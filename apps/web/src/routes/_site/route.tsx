import { useEffect, useMemo, useState } from "react"
import { createFileRoute, Outlet, useHydrated, useLocation } from "@tanstack/react-router"
import { Description, Note } from "@/components/article"
import { FrameworkPicker } from "@/components/framework-picker"
import { NotFound } from "@/components/not-found"
import { PageActions } from "@/components/page-actions"
import { Playground } from "@/components/playground"
import type { Search as SearchDialog } from "@/components/search"
import { Sidebar } from "@/components/sidebar"
import {
  GithubLink,
  MenuButton,
  SearchButton,
  searchLabel,
  SiteHeader,
  ThemeButton,
} from "@/components/site-header"
import { Toc } from "@/components/toc"
import type { Page } from "@/content"
import { useNotice } from "@/lib/clipboard"
import { useContent } from "@/lib/content"
import { takeEarlySearch } from "@/lib/early"
import { useMedia } from "@/lib/media"
import { hasPreview, useCurrentPage } from "@/lib/pages"
import { rememberPage } from "@/lib/recent"

export const Route = createFileRoute("/_site")({
  component: function Site() {
    const page = useCurrentPage()
    return page ? <SiteLayout page={page} /> : <NotFound />
  },
})

// The preview is part of the layout, so it goes on running while the page around it changes.
function SiteLayout({ page }: { page: Page }) {
  const { description, note, sections } = useContent(page.path)
  const { notice, notify, copy } = useNotice()
  const hydrated = useHydrated()
  const query = useLocation({ select: ({ search }) => search.framework })
  const framework = page.framework ?? ((hydrated && query) || "rune")
  const playable = hasPreview(page)
  const [played, setPlayed] = useState(playable ? page : undefined)
  if (playable && played !== page) setPlayed(page)
  const headings = useMemo(
    () => (playable ? [{ id: "playground", label: "Playground" }, ...sections] : sections),
    [playable, sections],
  )

  const phone = useMedia("(width < 48rem)")
  const [open, setOpen] = useState(false)
  const [collapsed, setCollapsed] = useState(false)
  const toggleSidebar = () => (phone ? setOpen(!open) : setCollapsed(!collapsed))
  useEffect(() => {
    document.body.classList.toggle("collapsed", collapsed)
  }, [collapsed])

  useEffect(() => rememberPage(page.path), [page.path])

  const [Search, setSearch] = useState<typeof SearchDialog>()
  const [searching, setSearching] = useState(false)
  async function toggleSearch() {
    if (searching) return setSearching(false)
    try {
      const { Search } = await import("@/components/search")
      setSearch(() => Search)
      setOpen(false)
      setSearching(true)
    } catch {
      notify("Could not load the search. Reload to retry.")
    }
  }

  useEffect(() => {
    function onKeyDown(event: KeyboardEvent) {
      if (event.defaultPrevented || event.isComposing) return
      if (event.key === "Escape" && !searching) setOpen(false)
      if (event.altKey || event.shiftKey) return
      const chord = event.metaKey || event.ctrlKey
      const target = event.target as HTMLElement
      const editable = target.isContentEditable || target.matches("input, textarea, select")
      const slash = event.key === "/" && !editable && !searching
      if (chord ? event.key.toLowerCase() === "k" : slash) {
        event.preventDefault()
        void toggleSearch()
      } else if (chord && event.key.toLowerCase() === "b" && !editable) {
        event.preventDefault()
        toggleSidebar()
      }
    }
    document.addEventListener("keydown", onKeyDown)
    return () => document.removeEventListener("keydown", onKeyDown)
  })

  useEffect(() => {
    if (takeEarlySearch()) void toggleSearch()
  }, [])

  return (
    <>
      <a
        className="skip"
        href="#content"
        onClick={(event) => {
          event.preventDefault()
          document.getElementById(playable ? "playground" : "guide")?.focus()
        }}
      >
        Skip to content
      </a>
      <SiteHeader
        page={page}
        menu={<MenuButton expanded={phone ? open : !collapsed} toggle={toggleSidebar} />}
      >
        <SearchButton page={page} search={toggleSearch} />
        <GithubLink />
        <ThemeButton />
      </SiteHeader>
      <div className="shell">
        <button id="scrim" hidden={!open} aria-label="Dismiss navigation" onClick={() => setOpen(false)} />
        <Sidebar page={page} open={open} onNavigate={() => setOpen(false)} />
        <main id="content">
          <div className="intro">
            <h1>{page.title}</h1>
            <Description nodes={description} />
            <div className="actions" id="page-actions">
              <PageActions page={page} copy={copy} />
            </div>
          </div>
          {note && <Note node={note} />}
          {(page.framework || playable) && (
            <FrameworkPicker page={page} current={framework} sections={headings} />
          )}
          {played && <Playground page={played} framework={framework} hidden={!playable} />}
          <Outlet />
        </main>
        <Toc sections={headings} />
      </div>
      {Search && searching && (
        <Search page={page} copy={copy} label={searchLabel(page)} close={() => setSearching(false)} />
      )}
      <div id="notice" role="status" hidden={!notice}>
        {notice}
      </div>
    </>
  )
}
