const key = "leno-intro"

const calm = () => matchMedia("(prefers-reduced-motion: reduce)").matches

/** The opening plays once per visit, and never for readers who ask for less motion. */
export function playsIntro() {
  try {
    return !calm() && !sessionStorage.getItem(key)
  } catch {
    return false
  }
}

export function markSeen() {
  try {
    sessionStorage.setItem(key, "seen")
  } catch {}
}

// Keeps the finished page out of sight until the opening can start. The style sheet gives up waiting by itself.
export const waitScript = `try{if(!matchMedia("(prefers-reduced-motion: reduce)").matches&&!sessionStorage.getItem("${key}"))document.documentElement.dataset.intro=""}catch(e){}`

export const reveal = () => delete document.documentElement.dataset.intro
