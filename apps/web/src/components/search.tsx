import { type ReactNode, useLayoutEffect, useMemo, useRef, useState } from "react"
import * as stylex from "@stylexjs/stylex"
import { ClipboardTextIcon } from "@phosphor-icons/react/dist/csr/ClipboardText"
import { GithubLogoIcon } from "@phosphor-icons/react/dist/csr/GithubLogo"
import { MoonIcon } from "@phosphor-icons/react/dist/csr/Moon"
import { SunIcon } from "@phosphor-icons/react/dist/csr/Sun"
import index from "virtual:search"
import { Icon } from "@/components/icon"
import { fetchMarkdown } from "@/components/page-actions"
import { PageLink } from "@/components/page-link"
import {
  Command,
  CommandDialog,
  CommandEmpty,
  CommandGroup,
  CommandInput,
  CommandItem,
  CommandList,
} from "@/components/ui/command"
import { DialogClose } from "@/components/ui/dialog"
import { InputGroupAddon, InputGroupButton } from "@/components/ui/input-group"
import { type Page, repository } from "@/content"
import type { Copy } from "@/lib/clipboard"
import { recentPages } from "@/lib/recent"
import { toggleTheme, useDark } from "@/lib/theme"
import { breakpoints } from "@/theme/breakpoints.stylex"
import { color, leading, text, width } from "@/theme/tokens.stylex"
import { visibility } from "@/theme/visibility"

const styles = stylex.create({
  dialog: {
    maxWidth: { default: "none", [breakpoints.md]: width.lg },
    "--arene-command-list-height": {
      default: null,
      [breakpoints.maxMd]: "none",
      [breakpoints.md]: "24rem",
    },
  },
  text: { display: "flex", flexDirection: "column", minWidth: 0 },
  truncate: { overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" },
  icon: { display: "flex", flexShrink: 0, color: color.mutedForeground },
  detail: { fontSize: text.xs, lineHeight: leading.xs, color: color.mutedForeground },
})

/** A page, a heading of a page, or a command. */
interface Entry {
  title: string
  group: string
  detail?: string
  keywords?: string
  icon?: ReactNode
  href?: string
  heading?: boolean
  action?: () => void
}
interface Group {
  value: string
  score: number
  items: Entry[]
}

const limit = 8
const lists = { guides: "Docs", own: "Build your own", rune: "Rune components", gpui: "GPUI components" }
type List = keyof typeof lists

const pagesOf = (list: List, group?: string): Entry[] =>
  index[list].map(({ path, icon, sections: _, ...page }) => ({
    ...page,
    group: group ?? page.group,
    href: path,
    icon: list === "guides" || list === "own" ? undefined : <Icon paths={index.icons[icon]!} />,
  }))

const headingsOf = (list: List): Entry[] =>
  index[list].flatMap(({ path, title, sections }) =>
    sections.map(({ id, label }) => ({
      title: label,
      detail: title,
      href: path + "#" + id,
      group: "Headings",
      heading: true,
    })),
  )

const normalize = (text: string) =>
  text
    .toLowerCase()
    .replace(/[-_\s]+/g, " ")
    .trim()

/** How well an entry fits, from 0 for its exact title. Nothing when it does not fit. */
function rank(entry: Entry, phrase: string) {
  const title = normalize(entry.title)
  const terms = phrase.split(" ")
  const context = normalize([entry.detail, entry.keywords, entry.group].join(" "))
  if (!terms.every((term) => (title + " " + context).includes(term))) return
  if (entry.heading && !terms.some((term) => title.includes(term))) return
  if (title === phrase) return 0
  if (title.startsWith(phrase)) return 1
  if ((" " + title).includes(" " + phrase)) return 2
  if (title.includes(phrase)) return 3
  return entry.heading ? 4 : 5
}

function grouped(entries: (Entry & { score: number })[]) {
  return [...Map.groupBy(entries, (entry) => entry.group)].map(([value, items]): Group => {
    items.sort((a, b) => a.score - b.score)
    return { value, score: items[0]!.score, items }
  })
}

function results(entries: Entry[], input: string) {
  const phrase = normalize(input)
  const found = entries.flatMap((entry) => {
    const score = rank(entry, phrase)
    return score === undefined ? [] : [{ ...entry, score }]
  })
  return grouped(found)
    .map((group) => ({ ...group, items: group.items.slice(0, limit) }))
    .sort((a, b) => a.score - b.score)
}

interface SearchProps {
  page: Page
  copy: Copy
  label: string
  close: () => void
}

export function Search({ page, copy, label, close }: SearchProps) {
  const [input, setInput] = useState("")
  const rows = useRef<HTMLDivElement>(null)
  // The best match comes first, so a list that was scrolled goes back to its start.
  useLayoutEffect(() => {
    if (rows.current) rows.current.scrollTop = 0
  }, [input])
  const dark = useDark()
  const Scheme = dark ? SunIcon : MoonIcon
  const list = page.framework ?? "guides"
  const [recent] = useState(recentPages)
  const items = useMemo(() => {
    const pages = list === "guides" ? [...pagesOf("guides"), ...pagesOf("own")] : pagesOf(list)
    const commands: Entry[] = [
      {
        title: dark ? "Switch to light theme" : "Switch to dark theme",
        group: "Commands",
        icon: <Scheme />,
        keywords: "mode appearance",
        action: toggleTheme,
      },
      {
        title: "Copy page as Markdown",
        group: "Commands",
        icon: <ClipboardTextIcon />,
        action: () => void copy(fetchMarkdown(page)),
      },
      {
        title: "Open GitHub",
        group: "Commands",
        icon: <GithubLogoIcon />,
        keywords: "source code repository",
        href: repository,
      },
    ]
    if (normalize(input)) {
      // A finished component comes before the logic below it.
      const others: List[] = list === "guides" ? ["rune", "gpui", "own"] : ["guides", "own"]
      const headings = list === "guides" ? [...headingsOf("guides"), ...headingsOf("own")] : headingsOf(list)
      const elsewhere = others.flatMap((other) => pagesOf(other, lists[other]))
      return results([...pagesOf(list), ...elsewhere, ...headings, ...commands], input)
    }
    const visited = recent.flatMap((path) =>
      path === page.path ? [] : pages.filter(({ href }) => href === path),
    )
    return grouped(
      [...visited.map((entry) => ({ ...entry, group: "Recent" })), ...pages, ...commands].map(
        (entry) => ({ ...entry, score: 0 }),
      ),
    )
  }, [page, list, recent, input, dark])
  return (
    <CommandDialog
      open
      onOpenChange={(open) => {
        if (!open) close()
      }}
      title={label}
      description="Search pages, headings and actions."
      xstyle={styles.dialog}
    >
      <Command
        render={<div id="search-dialog" />}
        filter={null}
        items={items}
        value={input}
        onValueChange={setInput}
        itemToStringValue={(entry: Entry) => entry.title}
      >
        <CommandInput placeholder={label + "…"} aria-label={label} spellCheck={false}>
          <InputGroupAddon align="inline-end" xstyle={visibility.flexBelowMd}>
            <DialogClose render={<InputGroupButton size="sm" />}>Cancel</DialogClose>
          </InputGroupAddon>
        </CommandInput>
        <CommandEmpty role="status">No results for “{input.trim()}”.</CommandEmpty>
        <CommandList ref={rows} id="results">
          {(group: Group) => (
            <CommandGroup key={group.value} items={group.items} heading={group.value}>
              {(entry: Entry) => (
                <CommandItem
                  key={entry.href ?? entry.title}
                  value={entry}
                  render={entry.href ? <PageLink href={entry.href} /> : <div />}
                  onClick={() => {
                    close()
                    entry.action?.()
                  }}
                >
                  {entry.icon && (
                    <span aria-hidden="true" {...stylex.props(styles.icon)}>
                      {entry.icon}
                    </span>
                  )}
                  <span {...stylex.props(styles.text)}>
                    <span {...stylex.props(styles.truncate)}>{entry.title}</span>
                    {entry.detail && (
                      <small {...stylex.props(styles.truncate, styles.detail)}>
                        {entry.detail}
                      </small>
                    )}
                  </span>
                </CommandItem>
              )}
            </CommandGroup>
          )}
        </CommandList>
      </Command>
    </CommandDialog>
  )
}
