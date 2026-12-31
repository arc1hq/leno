import { type ReactNode, useMemo, useState } from "react"
import * as stylex from "@stylexjs/stylex"
import { ClipboardTextIcon } from "@phosphor-icons/react/dist/csr/ClipboardText"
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
import type { Framework, Page } from "@/content"
import type { Copy } from "@/lib/clipboard"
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
type Ranked = Entry & { score: number; index: number }
interface Group {
  value: string
  items: Ranked[]
}

function entriesOf(framework: Framework | undefined): Entry[] {
  return index[framework ?? "guides"].flatMap(({ path, icon, sections, ...page }) => [
    { ...page, href: path, icon: <Icon paths={index.icons[icon]!} /> },
    ...sections.map(({ id, label }) => ({
      title: label,
      detail: page.title,
      href: path + "#" + id,
      group: "Headings",
      heading: true,
    })),
  ])
}

const normalize = (text: string) =>
  text
    .toLowerCase()
    .replace(/[-_\s]+/g, " ")
    .trim()

function rank(title: string, phrase: string, heading?: boolean) {
  if (!phrase || title === phrase) return 0
  if (title.startsWith(phrase)) return 1
  if (title.includes(phrase)) return 2
  return heading ? 3 : 4
}

function results(entries: Entry[], input: string) {
  const phrase = normalize(input)
  const terms = phrase.split(" ")
  const groups = new Map<string, Group>()
  for (const entry of entries) {
    if (!phrase && entry.heading) continue
    const title = normalize(entry.title)
    const context = normalize([entry.detail, entry.keywords, entry.group].join(" "))
    if (entry.heading && !terms.some((term) => title.includes(term))) continue
    if (!terms.every((term) => (title + " " + context).includes(term))) continue
    const group = groups.get(entry.group) ?? { value: entry.group, items: [] }
    groups.set(entry.group, group)
    group.items.push({ ...entry, score: rank(title, phrase, entry.heading), index: 0 })
  }
  for (const group of groups.values()) {
    group.items.sort((a, b) => a.score - b.score)
    if (phrase) group.items = group.items.slice(0, 8)
  }
  const sorted = [...groups.values()].sort((a, b) => a.items[0]!.score - b.items[0]!.score)
  sorted.flatMap(({ items }) => items).forEach((item, index) => (item.index = index))
  return sorted
}

interface SearchProps {
  page: Page
  copy: Copy
  label: string
  close: () => void
}

export function Search({ page, copy, label, close }: SearchProps) {
  const [input, setInput] = useState("")
  const dark = useDark()
  const Scheme = dark ? SunIcon : MoonIcon
  const entries = useMemo(() => entriesOf(page.framework), [page.framework])
  const commands: Entry[] = [
    {
      title: dark ? "Switch to light theme" : "Switch to dark theme",
      group: "Commands",
      icon: <Scheme aria-hidden="true" />,
      keywords: "mode appearance",
      action: toggleTheme,
    },
    {
      title: "Copy page as Markdown",
      group: "Commands",
      icon: <ClipboardTextIcon aria-hidden="true" />,
      action: () => void copy(fetchMarkdown(page)),
    },
  ]
  const items = useMemo(() => results([...entries, ...commands], input), [entries, input, dark])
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
        itemToStringValue={(entry: Ranked) => entry.title}
      >
        <CommandInput placeholder={label + "…"} aria-label={label} spellCheck={false}>
          <InputGroupAddon align="inline-end" xstyle={visibility.flexBelowMd}>
            <DialogClose render={<InputGroupButton size="sm" />}>Cancel</DialogClose>
          </InputGroupAddon>
        </CommandInput>
        <CommandEmpty role="status">No results for “{input.trim()}”.</CommandEmpty>
        <CommandList id="results">
          {(group: Group) => (
            <CommandGroup key={group.value} items={group.items} heading={group.value}>
              {(entry: Ranked) => (
                <CommandItem
                  key={entry.href ?? entry.title}
                  value={entry}
                  index={entry.index}
                  render={entry.href ? <PageLink href={entry.href} /> : <div />}
                  onClick={() => {
                    close()
                    entry.action?.()
                  }}
                >
                  {entry.icon}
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
