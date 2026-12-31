import * as stylex from "@stylexjs/stylex"
import { Description, styles } from "@/components/article"
import { PageLink } from "@/components/page-link"
import { Sidebar } from "@/components/sidebar"
import { SiteHeader } from "@/components/site-header"

const links = [
  ["Introduction", "/docs"],
  ["Installation", "/docs/installation"],
  ["Rune components", "/components/rune"],
  ["GPUI components", "/components/gpui"],
] as const

export function NotFound() {
  return (
    <>
      <SiteHeader />
      <div className="shell">
        <Sidebar />
        <main id="content">
          <div className="intro">
            <h1>Page not found</h1>
            <Description nodes={["This address does not exist, or the page has moved."]} />
          </div>
          <article id="guide" {...stylex.props(styles.article)}>
            <p>Start here:</p>
            <ul>
              {links.map(([title, href]) => (
                <li key={href}>
                  <PageLink href={href}>{title}</PageLink>
                </li>
              ))}
            </ul>
          </article>
        </main>
      </div>
    </>
  )
}
