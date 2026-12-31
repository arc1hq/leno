import { useHydrated, useLocation } from "@tanstack/react-router"
import * as stylex from "@stylexjs/stylex"
import { PageLink } from "@/components/page-link"
import { componentPath, type Framework, frameworks, type Page, type Section } from "@/content"
import { color, radius, shadow, space } from "@/theme/tokens.stylex"

const styles = stylex.create({
  picker: { display: "flex", columnGap: space.s6, marginBlockStart: space.s5 },
  link: {
    fontSize: "15px",
    fontWeight: 500,
    lineHeight: space.s5,
    color: { default: color.mutedForeground, ":hover": color.foreground },
    borderRadius: radius.sm,
    outlineColor: color.transparent,
    outlineOffset: 2,
    boxShadow: { default: null, ":focus-visible": shadow.ring },
  },
  name: {
    paddingBlock: space.s1_5,
    borderBlockEndWidth: 2,
    borderBlockEndStyle: "solid",
    borderBlockEndColor: "transparent",
  },
})

interface FrameworkPickerProps {
  page: Page
  current: Framework
  sections: Section[]
}

// The links keep the section the reader is in.
export function FrameworkPicker({ page, current, sections }: FrameworkPickerProps) {
  const hash = useLocation({ select: ({ hash }) => hash })
  // The finished HTML was made without knowing the section.
  const hydrated = useHydrated()
  const section = hydrated && sections.some(({ id }) => id === hash) ? "#" + hash : ""
  const path = (name: Framework) =>
    page.framework
      ? componentPath(name, page.slug)
      : page.path + (name === "gpui" ? "?framework=gpui" : "")
  return (
    <nav id="frameworks" aria-label="Framework" {...stylex.props(styles.picker)}>
      {(["rune", "gpui"] as const).map((name) => (
        <PageLink
          key={name}
          id={name + "-link"}
          href={path(name) + section}
          resetScroll={false}
          aria-current={name === current ? "page" : undefined}
          {...stylex.props(styles.link)}
        >
          <span {...stylex.props(styles.name)}>{frameworks[name]}</span>
        </PageLink>
      ))}
    </nav>
  )
}
