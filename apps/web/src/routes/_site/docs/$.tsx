import { createFileRoute } from "@tanstack/react-router"
import { pageRoute } from "@/lib/page-route"

export const Route = createFileRoute("/_site/docs/$")({
  ...pageRoute,
  // The styling guide shows its preview in either framework.
  validateSearch: ({ framework }): { framework?: "gpui" } =>
    framework === "gpui" ? { framework } : {},
})
