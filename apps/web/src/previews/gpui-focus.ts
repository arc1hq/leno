export interface Focus {
  enter_preview(): boolean
  leave_preview(): boolean
}

const isTab = (event: KeyboardEvent) =>
  event.key === "Tab" && !event.altKey && !event.ctrlKey && !event.metaKey

/**
 * GPUI holds what moves by itself while its window is behind another. The frame is only a part of
 * the page, so while `plays` says so, the whole page counts as the window. Call what this returns
 * when that changes.
 */
export function bindWindow(plays: () => boolean) {
  const focused = document.hasFocus.bind(document)
  document.hasFocus = () => focused() || (plays() && parent.document.hasFocus())
  const look = () => window.dispatchEvent(new Event("focus"))
  parent.addEventListener("focus", look)
  parent.addEventListener("blur", look)
  return look
}

/** Moves the focus into the frame and out of it, between the controls of the page around it. */
export function bindFocus({ enter_preview, leave_preview }: Focus) {
  const receiver = document.querySelector("textarea")!
  const frame = window.frameElement as HTMLIFrameElement
  const neighbor = (after: boolean) =>
    parent.document.querySelector<HTMLElement>(after ? "#reset" : "#gpui-link")
  document.body.inert = false
  frame.tabIndex = -1
  receiver.tabIndex = -1
  receiver.setAttribute("aria-label", "GPUI preview")

  parent.document.addEventListener("keydown", (event) => {
    if (!isTab(event) || event.defaultPrevented || event.target !== neighbor(event.shiftKey)) return
    if (frame.parentElement!.inert || !frame.getClientRects().length || !enter_preview()) return
    event.preventDefault()
    receiver.focus({ preventScroll: true })
    // Forward the keyboard input so GPUI paints its focus-visible styles.
    receiver.dispatchEvent(new KeyboardEvent("keydown", event))
  })

  // GPUI handles the key at the textarea first, including any modal focus trap.
  window.addEventListener("keydown", (event) => {
    if (!isTab(event) || !leave_preview()) return
    event.preventDefault()
    neighbor(!event.shiftKey)?.focus()
  })
}
