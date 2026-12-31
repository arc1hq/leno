import { createFileRoute } from "@tanstack/react-router"
import { pageRoute } from "@/lib/page-route"

export const Route = createFileRoute("/_site/components/$framework/$slug")({ ...pageRoute })
