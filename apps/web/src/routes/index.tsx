import { createFileRoute } from "@tanstack/react-router"
import { origin, repository } from "@/content"
import { Home } from "@/home/home"
import { pageMeta, structuredData } from "@/lib/page-route"

const title = "Leno · Rust UI components for GPUI and Rune"
const summary =
  "An open-source UI SDK for Rust. Copy styled components into your GPUI or Rune app, or build your own controls on the same logic."

// Search engines take the name of the site from here.
const facts = {
  "@graph": [
    { "@type": "WebSite", name: "Leno", url: origin + "/" },
    {
      "@type": "SoftwareSourceCode",
      name: "Leno",
      description: summary,
      url: origin + "/",
      codeRepository: repository,
      programmingLanguage: "Rust",
      license: "https://www.apache.org/licenses/LICENSE-2.0",
    },
  ],
}

export const Route = createFileRoute("/")({
  component: Home,
  head() {
    const { meta, links } = pageMeta("/", title, summary, "Leno. The last letter stretches into a four-petal flower.")
    return { meta: [...meta, structuredData(facts)], links }
  },
})
