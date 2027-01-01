import { useLayoutEffect, useRef } from "react"
import * as stylex from "@stylexjs/stylex"
import { ArrowLeftIcon } from "@phosphor-icons/react/dist/csr/ArrowLeft"
import { PageLink } from "@/components/page-link"
import {
  SidebarProvider,
  SidebarGroup,
  SidebarGroupLabel,
  SidebarGroupContent,
  SidebarMenu,
  SidebarMenuItem,
  SidebarMenuButton,
  sidebarStyles,
} from "@/components/ui/sidebar"
import type { Page } from "@/content"
import { siblings } from "@/lib/pages"
import { color, leading, space, text } from "@/theme/tokens.stylex"

const styles = stylex.create({
  wrapper: { display: "contents" },
  label: {
    height: space.s7,
    paddingInline: space.s3,
    fontSize: text.xs,
    lineHeight: leading.xs,
    fontWeight: 500,
    color: color.mutedForeground,
  },
  group: { paddingBlock: space.s0, paddingBlockStart: space.s3 },
  menu: { rowGap: space.s0 },
  row: { paddingInline: space.s3, color: color.foreground },
})

/** The one way from the docs to the pages about the logic alone, and back. */
function Crossing({ page, onNavigate }: { page?: Page; onNavigate?: () => void }) {
  const [slug, href, title] = page?.section
    ? ["getting-started", "/docs", "Back to docs"]
    : ["all-behaviors", "/docs/all-behaviors", "Build your own"]
  return (
    <SidebarGroup xstyle={styles.group}>
      {!page?.section && <SidebarGroupLabel xstyle={styles.label}>Advanced</SidebarGroupLabel>}
      <SidebarGroupContent>
        <SidebarMenu xstyle={styles.menu}>
          <SidebarMenuItem>
            <SidebarMenuButton
              render={<PageLink href={href} />}
              data-slug={slug}
              onClick={onNavigate}
              xstyle={styles.row}
            >
              {page?.section && <ArrowLeftIcon aria-hidden="true" />}
              <span {...stylex.props(sidebarStyles.truncate)}>{title}</span>
            </SidebarMenuButton>
          </SidebarMenuItem>
        </SidebarMenu>
      </SidebarGroupContent>
    </SidebarGroup>
  )
}

interface SidebarProps {
  page?: Page
  open?: boolean
  onNavigate?: () => void
}

export function Sidebar({ page, open, onNavigate }: SidebarProps) {
  const side = useRef<HTMLElement>(null)
  useLayoutEffect(() => {
    const panel = side.current!
    const { top, bottom } = panel.getBoundingClientRect()
    const link = panel.querySelector("[aria-current]")?.getBoundingClientRect()
    if (link && (link.bottom > bottom || link.top < top)) panel.scrollTop += link.top - top - 80
  }, [page?.path])
  const groups = Map.groupBy(siblings(page), (item) => item.group)
  return (
    <aside
      id="side"
      ref={side}
      className={open ? "open" : undefined}
      aria-label={page?.framework ? "Components" : page?.section ? "Build your own" : "Documentation"}
    >
      <div id="list">
        <SidebarProvider xstyle={styles.wrapper}>
          {page?.section && <Crossing page={page} onNavigate={onNavigate} />}
          {[...groups].map(([label, items]) => (
            <SidebarGroup key={label} xstyle={styles.group}>
              <SidebarGroupLabel xstyle={styles.label}>{label}</SidebarGroupLabel>
              <SidebarGroupContent>
                <SidebarMenu xstyle={styles.menu}>
                  {items.map((item) => (
                    <SidebarMenuItem key={item.slug}>
                      <SidebarMenuButton
                        render={<PageLink href={item.path} />}
                        data-slug={item.slug}
                        isActive={item === page}
                        onClick={onNavigate}
                        xstyle={styles.row}
                      >
                        <span {...stylex.props(sidebarStyles.truncate)}>{item.title}</span>
                      </SidebarMenuButton>
                    </SidebarMenuItem>
                  ))}
                </SidebarMenu>
              </SidebarGroupContent>
            </SidebarGroup>
          ))}
          {page && !page.framework && !page.section && (
            <Crossing page={page} onNavigate={onNavigate} />
          )}
        </SidebarProvider>
      </div>
    </aside>
  )
}
