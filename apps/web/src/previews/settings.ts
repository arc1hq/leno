import type { Content, Page } from "@/content"

/** What a renderer needs to draw one control. */
export interface Settings {
  slug: string
  dark: boolean
  compact: boolean
  disabled: boolean
  options: number
}

/** What the reader chose below the preview. */
export const initial = {
  variant: "primary",
  orientation: "horizontal",
  tabs: "pill",
  size: "default",
  icon: "none",
  loading: false,
  disabled: false,
  enter: "sends",
  crop: "1:1",
  slides: "1",
  loop: false,
  autoplay: false,
  // Only on the page about themes.
  component: "button",
  scheme: undefined as "light" | "dark" | undefined,
  density: "regular",
  radius: "default",
}
export type Choices = typeof initial

const variants: Record<string, string> = {
  primary: "Primary",
  outline: "Outline",
  secondary: "Secondary",
  ghost: "Ghost",
  danger: "Danger",
  link: "Link",
}
const sizes: Record<string, string> = { default: "Default", xs: "Xs", sm: "Sm", lg: "Lg" }
const icons = ["none", "start", "end"]
/** What a preview can show in more than one way. The first is there at the start. */
export const picks = {
  enter: ["sends", "adds a line"],
  crop: ["1:1", "free", "16:9"],
  slides: ["1", "2"],
}
/** The bit that stops all motion, and the one of a busy control. */
export const still = 1 << 9
export const busy = 1 << 7

// Each pick has two bits, and a page has up to three of them.
function pick(slug: string, { enter, crop, slides, loop, autoplay }: Choices) {
  if (slug === "composer") return picks.enter.indexOf(enter)
  if (slug === "image-cropper") return picks.crop.indexOf(crop)
  if (slug !== "carousel") return 0
  return picks.slides.indexOf(slides) | (Number(loop) << 2) | (Number(autoplay) << 4)
}

export function settingsOf(page: Page, choices: Choices, dark: boolean): Settings {
  const { variant, size, icon, loading, tabs, orientation, disabled, scheme, radius } = choices
  if (page.slug === "styling") {
    const bits = radius === "default" ? 0 : Number(radius) + 1
    return {
      slug: choices.component,
      dark: scheme ? scheme === "dark" : dark,
      compact: choices.density === "compact",
      disabled: false,
      options: bits << 11,
    }
  }
  const scale = page.slug === "button" ? Object.keys(sizes).indexOf(size) : 0
  const options =
    Object.keys(variants).indexOf(variant) |
    (scale << 3) |
    (icons.indexOf(icon) << 5) |
    (loading ? busy : 0) |
    (Number(tabs === "line") << 8) |
    (Number(orientation === "vertical") << 10) |
    (pick(page.slug, choices) << 16)
  return { slug: page.demo?.slug ?? page.slug, dark, compact: size === "compact", disabled, options }
}

/** The code under the preview, with the choices in it. */
export function codeOf({ preview, theme }: Content, choices: Choices, settings: Settings) {
  const { dark, compact, disabled } = settings
  const names: Record<string, string> = {
    ChosenVariant: variants[choices.variant]!,
    ChosenSize: sizes[choices.size] ?? sizes.default!,
    ChosenStatus: disabled ? "Disabled" : choices.loading ? "Busy" : "Enabled",
    ChosenOrientation: choices.orientation === "vertical" ? "Vertical" : "Horizontal",
    ChosenTabs: choices.tabs === "line" ? "Line" : "Pill",
    ChosenDensity: compact ? "Compact" : "Regular",
    is_disabled: String(disabled),
    is_dark: String(dark),
    pixels: choices.radius + ".0",
  }
  const template = theme
    ? theme[choices.radius === "default" ? "standard" : "custom"]
    : (preview!.templates?.[choices.icon] ?? preview!.templates?.none)
  if (!template) return preview!.code
  return template.replace(new RegExp("\\b(" + Object.keys(names).join("|") + ")\\b", "g"), (name) => names[name]!)
}
