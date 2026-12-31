import type { ComponentProps } from "react"
import { Link } from "@tanstack/react-router"
import { origin } from "@/content"
import { findPage } from "@/lib/pages"

const exact = { exact: true, includeHash: true }

/** A link by its address, as Markdown and the build write it. Pages of this site open in place. */
export function PageLink({
  href,
  resetScroll,
  ...props
}: ComponentProps<"a"> & { href: string; resetScroll?: boolean }) {
  const { pathname, search, hash, origin: target } = new URL(href, origin)
  if (target !== origin || (pathname !== "/" && !findPage(pathname))) return <a href={href} {...props} />
  return (
    <Link
      to={pathname}
      search={Object.fromEntries(new URLSearchParams(search)) as { framework?: "gpui" }}
      hash={hash.slice(1)}
      resetScroll={resetScroll}
      activeOptions={exact}
      activeProps={{}}
      {...props}
    />
  )
}
