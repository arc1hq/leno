import { createRootRoute, HeadContent, Outlet, Scripts, useMatches } from "@tanstack/react-router"
import * as stylex from "@stylexjs/stylex"
import font from "@fontsource-variable/geist/files/geist-latin-wght-normal.woff2?url"
import { enabledScript, themeScript } from "@/lib/theme"
import { color, shadow } from "@/theme/tokens.stylex"
import "@/styles/site.css"

// The names that the style sheets use.
const styles = stylex.create({
  theme: {
    "--surface": color.surface,
    "--border": color.border,
    "--foreground": color.foreground,
    "--ring": color.ring,
    "--page": color.surface,
    "--ink": color.foreground,
    "--muted": color.mutedForeground,
    "--muted-foreground": color.mutedForeground,
    "--line": color.border,
    "--soft": color.muted,
    "--accent": color.primary,
    "--active": color.surfaceContainerHighest,
    "--panel": color.surfaceContainer,
    "--tray": color.surfaceContainerLowest,
    "--raised": shadow.raised,
  },
})

export const Route = createRootRoute({
  head: () => ({
    meta: [
      { charSet: "utf-8" },
      { name: "viewport", content: "width=device-width, initial-scale=1" },
    ],
    links: [
      { rel: "icon", href: "/mark.svg", type: "image/svg+xml" },
      { rel: "preload", href: font, as: "font", type: "font/woff2", crossOrigin: "anonymous" },
    ],
  }),
  component: Root,
})

function Root() {
  // The host sends the 404 page for any address, and the router would look for that address.
  const hydrates = useMatches({ select: (matches) => matches.every(({ routeId }) => routeId !== "/404") })
  return (
    <html lang="en" {...stylex.props(styles.theme)} suppressHydrationWarning>
      <head>
        <HeadContent />
        {import.meta.env.DEV && (
          <>
            <link rel="stylesheet" href="/virtual:stylex.css" suppressHydrationWarning />
            <script type="module" src="/@id/virtual:stylex:runtime" />
          </>
        )}
        <script dangerouslySetInnerHTML={{ __html: themeScript }} />
        {hydrates && <script dangerouslySetInnerHTML={{ __html: enabledScript }} />}
      </head>
      <body>
        <Outlet />
        {hydrates && <Scripts />}
      </body>
    </html>
  )
}
