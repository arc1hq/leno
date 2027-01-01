export interface Files {
  drag_files(over: boolean): boolean
  offer_files(names: string[], sizes: Uint32Array, types: string[]): boolean
}

declare global {
  interface Window {
    /** The preview calls this for its button that asks for files. */
    pickFiles?: (types: string) => void
  }
}

/**
 * GPUI has no files in a browser, so this takes them from a dialog or a drop. The preview gets
 * their names, sizes and types. Nothing reads what is in them, and nothing is sent.
 */
export function bindFiles({ drag_files, offer_files }: Files) {
  const offer = (list: FileList) => {
    const files = [...list]
    if (files.length)
      offer_files(
        files.map((file) => file.name),
        Uint32Array.from(files, (file) => Math.min(file.size, 2 ** 32 - 1)),
        files.map((file) => file.type),
      )
  }
  const input = document.createElement("input")
  input.type = "file"
  input.multiple = true
  input.hidden = true
  input.addEventListener("change", () => {
    offer(input.files!)
    input.value = ""
  })
  document.body.append(input)
  window.pickFiles = (types) => {
    input.accept = types
    input.click()
  }

  const holdsFiles = (event: DragEvent) => event.dataTransfer?.types.includes("Files")
  // Without this the browser opens a dropped file in place of the preview.
  window.addEventListener("dragover", (event) => {
    if (!holdsFiles(event)) return
    event.preventDefault()
    event.dataTransfer!.dropEffect = drag_files(true) ? "copy" : "none"
  })
  window.addEventListener("dragleave", (event) => {
    if (!event.relatedTarget) drag_files(false)
  })
  window.addEventListener("drop", (event) => {
    if (!holdsFiles(event)) return
    event.preventDefault()
    drag_files(false)
    offer(event.dataTransfer!.files)
  })
}
