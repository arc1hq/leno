import type { ReactNode } from "react"
import * as stylex from "@stylexjs/stylex"
import { CommandIcon } from "@phosphor-icons/react/dist/csr/Command"
import { GithubLogoIcon } from "@phosphor-icons/react/dist/csr/GithubLogo"
import { MagnifyingGlassIcon } from "@phosphor-icons/react/dist/csr/MagnifyingGlass"
import { MoonIcon } from "@phosphor-icons/react/dist/csr/Moon"
import { SidebarSimpleIcon } from "@phosphor-icons/react/dist/csr/SidebarSimple"
import { SunIcon } from "@phosphor-icons/react/dist/csr/Sun"
import { PageLink } from "@/components/page-link"
import { Button, buttonStyles } from "@/components/ui/button"
import { Kbd } from "@/components/ui/kbd"
import { componentPath, type Page, repository } from "@/content"
import { toggleTheme, useDark } from "@/lib/theme"
import { color, space } from "@/theme/tokens.stylex"

const styles = stylex.create({
  wordmark: {
    columnGap: space.s1_5,
    color: color.foreground,
    fontSize: "1.5rem",
    fontWeight: 670,
    letterSpacing: "-0.065em",
    lineHeight: 1,
    paddingBlockEnd: space.s0_5,
  },
  mark: {
    width: space.s6,
    height: space.s6,
    flexShrink: 0,
    backgroundColor: "currentColor",
    maskImage: 'url("/mark.svg")',
    maskRepeat: "no-repeat",
    maskSize: "contain",
    marginBlockStart: space.s0_5,
  },
})

export const searchLabel = (page: Page) =>
  page.framework ? "Search components" : "Search documentation"

interface MenuButtonProps {
  expanded: boolean
  toggle: () => void
}

export function MenuButton({ expanded, toggle }: MenuButtonProps) {
  return (
    <Button
      variant="ghost"
      size="icon-sm"
      id="menu"
      aria-label="Toggle sidebar"
      aria-controls="side"
      aria-expanded={expanded}
      onClick={toggle}
    >
      <SidebarSimpleIcon weight="fill" aria-hidden="true" />
    </Button>
  )
}

export function SearchButton({ page, search }: { page: Page; search: () => void }) {
  return (
    <Button
      variant="outline"
      size="sm"
      iconPosition="start"
      id="search"
      aria-keyshortcuts="Meta+K Control+K /"
      aria-label={searchLabel(page)}
      onClick={search}
    >
      <MagnifyingGlassIcon aria-hidden="true" />
      <span>{page.framework ? "Search components…" : "Search docs…"}</span>
      <Kbd className="for-mac">
        <CommandIcon aria-hidden="true" />K
      </Kbd>
      <Kbd className="for-others">Ctrl K</Kbd>
    </Button>
  )
}

export function GithubLink() {
  const { className, style } = stylex.props(
    buttonStyles.base,
    buttonStyles.variants.ghost,
    buttonStyles.sizes["icon-sm"],
  )
  return (
    <a id="github" href={repository} aria-label="GitHub" title="GitHub" className={"arene-icons " + className} style={style}>
      <GithubLogoIcon aria-hidden="true" />
    </a>
  )
}

export function ThemeButton() {
  const dark = useDark()
  return (
    <Button
      variant="ghost"
      size="icon-sm"
      id="scheme"
      aria-label="Switch theme"
      title={dark ? "Switch to light mode" : "Switch to dark mode"}
      onClick={toggleTheme}
    >
      <MoonIcon data-icon="moon" aria-hidden="true" />
      <SunIcon data-icon="sun" aria-hidden="true" />
    </Button>
  )
}

export function SiteHeader({ page, menu, children }: { page?: Page; menu?: ReactNode; children?: ReactNode }) {
  const area = page && (page.framework ? "components" : "docs")
  const link = (name: string, href: string, title: string) => (
    <PageLink
      id={name + "-nav"}
      href={href}
      className={area === name ? "active" : undefined}
      aria-current={area === name ? "page" : undefined}
    >
      {title}
    </PageLink>
  )
  return (
    <header>
      <div className="top">
        <div className="brand-rail">
          <PageLink href="/" aria-label="Leno home" {...stylex.props(styles.wordmark)}>
            <span aria-hidden="true" {...stylex.props(styles.mark)} />
            leno
          </PageLink>
          {menu}
        </div>
        <nav>
          {link("docs", "/docs", "Docs")}
          {link("components", componentPath(page?.framework ?? "rune", "components"), "Components")}
        </nav>
        {children}
      </div>
    </header>
  )
}
