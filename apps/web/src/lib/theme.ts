import { earlyScript } from "@/lib/early"
import { useSyncExternalStore } from "react"

// Runs before the first paint, so a saved choice never flashes the other scheme.
// Storage can be blocked. The choice of the system applies then.
export const themeScript = `(function(d){var s;try{s=localStorage.getItem("leno-theme")}catch(e){}var t=(s?s==="dark":matchMedia("(prefers-color-scheme: dark)").matches)?"dark":"light";d.classList.add(t);d.dataset.theme=t;if(/Mac|iPhone|iPad/.test(navigator.platform))d.classList.add("mac")})(document.documentElement)`
// Styles for readers without JavaScript apply until this class is there.
export const enabledScript = `document.documentElement.classList.add("js");${earlyScript}`

const listeners = new Set<() => void>()
let frame = 0

function subscribe(listener: () => void) {
  listeners.add(listener)
  return () => listeners.delete(listener)
}
const isDark = () => document.documentElement.classList.contains("dark")

export const useDark = () => useSyncExternalStore(subscribe, isDark, () => false)

export function toggleTheme() {
  const root = document.documentElement
  const theme = isDark() ? "light" : "dark"
  localStorage.setItem("leno-theme", theme)
  cancelAnimationFrame(frame)
  root.classList.add("switching-theme")
  root.classList.remove("dark", "light")
  root.classList.add(theme)
  root.dataset.theme = theme
  frame = requestAnimationFrame(() => {
    frame = requestAnimationFrame(() => root.classList.remove("switching-theme"))
  })
  for (const listener of listeners) listener()
}
