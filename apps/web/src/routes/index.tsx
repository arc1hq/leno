import { createFileRoute } from "@tanstack/react-router"
import { Home } from "@/home/home"
import { pageMeta } from "@/lib/page-route"

export const Route = createFileRoute("/")({
  component: Home,
  head: () =>
    pageMeta(
      "/",
      "Leno · A UI SDK for Rust",
      "Behaviors, bindings and components for Rust apps built with Rune or GPUI.",
      "Leno. The last letter stretches into a four-petal flower.",
    ),
})
