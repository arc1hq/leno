import { createFileRoute } from "@tanstack/react-router"
import { NotFound } from "@/components/not-found"
import { pageMeta } from "@/lib/page-route"

export const Route = createFileRoute("/404")({
  head: () => {
    const { meta } = pageMeta(
      "/404",
      "Page not found · Leno",
      "Return to Leno or browse the docs and components.",
      "404. The zero is the Leno flower, spinning like a pinwheel.",
    )
    return { meta: [...meta, { name: "robots", content: "noindex" }] }
  },
  component: NotFound,
})
