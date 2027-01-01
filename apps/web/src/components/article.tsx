import { type ComponentType, createElement, Fragment, type ReactNode } from "react"
import * as stylex from "@stylexjs/stylex"
import { Icon } from "@/components/icon"
import { PageLink } from "@/components/page-link"
import { Snippet } from "@/components/snippet"
import type { Node } from "@/content"
import { loadedLab, useContent } from "@/lib/content"
import { useCurrentPage } from "@/lib/pages"
import { color, leading, line, radius, shadow, space, text } from "@/theme/tokens.stylex"

const small = "@media (width < 48rem)"
export const styles = stylex.create({
  description: {
    gridArea: "sub",
    color: color.mutedForeground,
    fontSize: text.sm,
    lineHeight: leading.sm,
    textWrap: "balance",
    marginBlockStart: { default: 0, [small]: space.s2 },
  },
  note: {
    color: color.foreground,
    backgroundColor: color.surfaceContainerLowest,
    borderRadius: radius.lg,
    paddingBlock: space.s3,
    paddingInline: space.s4,
    marginBlockStart: space.s5,
    fontSize: text.sm,
    lineHeight: 1.6,
    overflowWrap: "anywhere",
  },
  article: {
    fontSize: "15px",
    lineHeight: 1.75,
    overflowWrap: "anywhere",
    color: color.foreground,
    outlineStyle: "none",
    "--typeset-flow": "1.25em",
  },
  heading: {
    fontSize: "1.5em",
    fontWeight: 600,
    lineHeight: leading.xl2,
    marginBlockStart: "1.75em",
    marginBlockEnd: 0,
  },
  inline: {
    color: color.foreground,
    backgroundColor: color.muted,
    borderColor: color.border,
    borderWidth: line.hairline,
    borderStyle: "solid",
    borderRadius: radius.sm,
    paddingBlock: "0.1em",
    paddingInline: "0.3em",
    fontSize: "0.875em",
  },
  cards: {
    display: "grid",
    gridTemplateColumns: {
      default: "repeat(3,minmax(0,1fr))",
      "@media (width < 60rem)": "repeat(2,minmax(0,1fr))",
      "@media (width < 26rem)": "minmax(0,1fr)",
    },
    gap: space.s3,
    marginBlockStart: space.s4,
  },
  card: {
    display: "flex",
    flexDirection: "column",
    alignItems: "flex-start",
    padding: space.s4,
    gap: space.s2,
    color: color.foreground,
    borderRadius: radius.lg,
    backgroundColor: { default: color.surfaceContainer, ":hover": color.muted },
    boxShadow: shadow.raised,
    fontSize: text.sm,
    lineHeight: leading.sm,
    fontWeight: 500,
    textDecoration: "none",
    textWrap: "balance",
  },
  cardIcon: { width: space.s6, height: space.s6, marginBlockEnd: space.s3 },
  footer: {
    borderBlockStartWidth: line.hairline,
    borderBlockStartColor: color.border,
    borderBlockStartStyle: "solid",
    marginBlockStart: space.s10,
    paddingBlock: space.s5,
    display: "flex",
    rowGap: space.s3,
    columnGap: space.s5,
    flexWrap: "wrap",
    fontSize: text.sm,
  },
})

interface Card {
  path: string
  title: string
  description: string
  icon: string
}

function Cards({ items }: { items: Card[] }) {
  return (
    <div {...stylex.props(styles.cards)}>
      {items.map(({ path, title, description, icon }) => (
        <PageLink key={path} href={path} title={description} {...stylex.props(styles.card)}>
          <Icon paths={icon} {...stylex.props(styles.cardIcon)} />
          {title}
        </PageLink>
      ))}
    </div>
  )
}

type Props = { children?: ReactNode }
const elements: Record<string, ComponentType<never>> = {
  a: PageLink,
  pre: Snippet,
  cards: Cards,
  h2: (props: Props) => <h2 {...props} {...stylex.props(styles.heading)} />,
  code: (props: Props) => <code {...props} {...stylex.props(styles.inline)} />,
  table: (props: Props) => (
    <div className="table-wrap">
      <table {...props} />
    </div>
  ),
}

function toReact(node: Node): ReactNode {
  if (typeof node === "string") return node
  const [tag, props, ...children] = node
  return createElement(elements[tag] ?? tag, props as never, ...children.map(toReact))
}

const Nodes = ({ nodes }: { nodes: Node[] }) =>
  createElement(Fragment, null, ...nodes.map(toReact))

export const Description = ({ nodes }: { nodes: Node[] }) => (
  <p id="description" {...stylex.props(styles.description)}>
    <Nodes nodes={nodes} />
  </p>
)

/** Who needs the page, and where to go instead. */
export const Note = ({ node }: { node: Node }) => (
  <div id="note" role="note" {...stylex.props(styles.note)}>
    {toReact(node)}
  </div>
)

/** What the author wrote, below the title and the preview. */
export function Article() {
  const page = useCurrentPage()!
  const { body, related } = useContent(page.path)
  const Lab = loadedLab()
  return (
    <article
      key={page.path}
      id="guide"
      data-page={page.slug}
      tabIndex={-1}
      {...stylex.props(styles.article)}
    >
      {page.module && !page.demo && Lab && <Lab slug={page.slug} module={page.module} />}
      <Nodes nodes={body} />
      {related.length > 0 && (
        <footer {...stylex.props(styles.footer)}>
          <strong>Related</strong>
          {related.map(({ path, title, icon }) => (
            <PageLink key={path} href={path}>
              <Icon paths={icon} />
              {title}
            </PageLink>
          ))}
        </footer>
      )}
    </article>
  )
}
