import { useEffect, useState } from "react"

export type Copy = (value: string | Promise<string>, message?: string) => Promise<boolean>

// Safari allows the write only within the click, so it gets the promise and not the text.
async function write(value: string | Promise<string>) {
  if (typeof value === "string" || !navigator.clipboard.write || !window.ClipboardItem)
    return navigator.clipboard.writeText(await value)
  const blob = value.then((text) => new Blob([text], { type: "text/plain" }))
  return navigator.clipboard.write([new ClipboardItem({ "text/plain": blob })])
}

/** Messages that leave on their own, and a function to copy that tells how it went. */
export function useNotice() {
  const [notice, setNotice] = useState<{ text: string }>()
  useEffect(() => {
    if (!notice) return
    const timeout = setTimeout(() => setNotice(undefined), 1900)
    return () => clearTimeout(timeout)
  }, [notice])
  const notify = (text: string) => setNotice({ text })
  const copy: Copy = async (value, message = "Copied to clipboard") => {
    try {
      await write(value)
      notify(message)
      return true
    } catch {
      notify("Clipboard unavailable. Select the code to copy it.")
      return false
    }
  }
  return { notice: notice?.text, notify, copy }
}
