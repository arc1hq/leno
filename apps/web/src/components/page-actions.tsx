import { useEffect, useState } from "react"
import * as stylex from "@stylexjs/stylex"
import { ArrowLeftIcon } from "@phosphor-icons/react/dist/csr/ArrowLeft"
import { ArrowRightIcon } from "@phosphor-icons/react/dist/csr/ArrowRight"
import { CaretDownIcon } from "@phosphor-icons/react/dist/csr/CaretDown"
import { CheckIcon } from "@phosphor-icons/react/dist/csr/Check"
import { ClipboardTextIcon } from "@phosphor-icons/react/dist/csr/ClipboardText"
import { LinkIcon } from "@phosphor-icons/react/dist/csr/Link"
import { PageLink } from "@/components/page-link"
import { Button } from "@/components/ui/button"
import { ButtonGroup, ButtonGroupSeparator } from "@/components/ui/button-group"
import {
  DropdownMenu,
  DropdownMenuTrigger,
  DropdownMenuContent,
  DropdownMenuLinkItem,
  DropdownMenuItem,
  DropdownMenuSeparator,
} from "@/components/ui/dropdown-menu"
import { markdownPath, type Page } from "@/content"
import type { Copy } from "@/lib/clipboard"
import { useContent } from "@/lib/content"
import { siblings } from "@/lib/pages"
import brands from "@/styles/brands.svg?no-inline"
import { space } from "@/theme/tokens.stylex"

const styles = stylex.create({
  square: { width: space.s7, paddingInline: 0 },
  item: { gap: space.s2, "--arene-icon-size": space.s3_5 },
})

const assistants = [
  ["ChatGPT", "https://chatgpt.com/?hints=search&q="],
  ["Claude", "https://claude.ai/new?q="],
] as const

export async function fetchMarkdown(page: Page) {
  const response = await fetch(markdownPath(page.path))
  if (!response.ok) throw Error("Missing " + markdownPath(page.path))
  return response.text()
}

function Brand({ name }: { name: string }) {
  return (
    <svg aria-hidden="true">
      <use href={brands + "#" + name.toLowerCase()} />
    </svg>
  )
}

interface PageActionsProps {
  page: Page
  copy: Copy
}

// Rendered only while the menu is open, so it can read the address.
function PageMenu({ page, copy }: PageActionsProps) {
  const { preview } = useContent(page.path)
  const local = ["localhost", "127.0.0.1", "[::1]"].includes(location.hostname)
  const url = new URL(markdownPath(page.path), location.href).href
  const prompt = encodeURIComponent(
    local
      ? `I have a question about Leno’s ${page.title} documentation. I’ll paste the Markdown next.`
      : `Read ${url} so I can ask questions about it.`,
  )
  const external = {
    xstyle: styles.item,
    closeOnClick: true,
    target: "_blank",
    rel: "noopener noreferrer",
  }
  return (
    <>
      <DropdownMenuLinkItem {...external} href={url}>
        <Brand name="Markdown" />
        View as Markdown
      </DropdownMenuLinkItem>
      {assistants.map(([name, href]) => (
        <DropdownMenuLinkItem
          {...external}
          key={name}
          href={href + prompt}
          title={local ? "Copies the local Markdown for you to paste into " + name : undefined}
          onClick={
            local
              ? () => copy(fetchMarkdown(page), "Markdown copied. Paste it into " + name + ".")
              : undefined
          }
        >
          <Brand name={name} />
          Open with {name}
        </DropdownMenuLinkItem>
      ))}
      <DropdownMenuSeparator />
      <DropdownMenuItem id="copy-link" xstyle={styles.item} onClick={() => copy(location.href)}>
        <LinkIcon aria-hidden="true" />
        Copy link
      </DropdownMenuItem>
      {preview && (
        <DropdownMenuItem id="import" xstyle={styles.item} onClick={() => copy(preview.rustImport)}>
          <ClipboardTextIcon aria-hidden="true" />
          Copy import
        </DropdownMenuItem>
      )}
    </>
  )
}

function CopyPage({ page, copy }: PageActionsProps) {
  const [copied, setCopied] = useState(false)
  useEffect(() => {
    if (!copied) return
    const timeout = setTimeout(() => setCopied(false), 1600)
    return () => clearTimeout(timeout)
  }, [copied])
  const Icon = copied ? CheckIcon : ClipboardTextIcon
  return (
    <ButtonGroup aria-label="Page">
      <Button
        id="copy-page"
        variant="outline"
        size="sm"
        iconPosition="start"
        onClick={async () => setCopied(await copy(fetchMarkdown(page)))}
      >
        <Icon aria-hidden="true" />
        Copy page
      </Button>
      <ButtonGroupSeparator />
      <DropdownMenu>
        <DropdownMenuTrigger
          render={
            <Button
              id="options"
              variant="outline"
              size="sm"
              xstyle={styles.square}
              aria-label="More page actions"
            />
          }
        >
          <CaretDownIcon aria-hidden="true" />
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end" id="copy-menu" aria-label="Page actions">
          <PageMenu page={page} copy={copy} />
        </DropdownMenuContent>
      </DropdownMenu>
    </ButtonGroup>
  )
}

function PageArrow({ page, step }: { page: Page; step: 1 | -1 }) {
  const list = siblings(page)
  const item = list[list.indexOf(page) + step]
  const Icon = step < 0 ? ArrowLeftIcon : ArrowRightIcon
  return (
    <Button
      id={step < 0 ? "prev" : "next"}
      aria-label={step < 0 ? "Previous page" : "Next page"}
      variant="outline"
      size="sm"
      xstyle={styles.square}
      disabled={!item}
      nativeButton={!item}
      render={item && <PageLink href={item.path} title={item.title} />}
    >
      <Icon aria-hidden="true" />
    </Button>
  )
}

export function PageActions({ page, copy }: PageActionsProps) {
  return (
    <>
      <CopyPage key={page.path} page={page} copy={copy} />
      <ButtonGroup aria-label="Pages">
        <PageArrow page={page} step={-1} />
        <ButtonGroupSeparator />
        <PageArrow page={page} step={1} />
      </ButtonGroup>
    </>
  )
}
