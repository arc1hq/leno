import { chromium } from "playwright"
import { resolve } from "node:path"
import { serve } from "../serve.mjs"

export const dist = resolve(import.meta.dirname, "../dist/client")

// Serves the built site at http://leno.localhost, which counts as secure, and lets nothing else out.
export async function setup(t, { deviceScaleFactor = 1, args = [], ...options } = {}) {
  const server = await serve(0, dist)
  const browser = await chromium.launch({
    headless: true,
    args: [
      "--force-device-scale-factor=" + deviceScaleFactor,
      "--host-resolver-rules=MAP leno.localhost 127.0.0.1:" +
        server.address().port +
        ", MAP * ~NOTFOUND",
      ...args,
    ],
  })
  t.after(async () => {
    await browser.close()
    server.close()
  })
  const context = await browser.newContext({
    viewport: { width: 1376, height: 940 },
    colorScheme: "light",
    deviceScaleFactor,
    ...options,
  })
  const page = await context.newPage()
  const errors = []
  page.on("pageerror", (err) => errors.push(err.message))
  page.on("console", (msg) => {
    if (msg.type() === "error") errors.push(msg.text() + " " + msg.location().url)
  })
  return { page, errors, server }
}

const controls = {
  "button-group": ["button", "Redo"],
  button: ["button", "Continue"],
  checkbox: ["checkbox", "Select all"],
  input: ["textbox", "Project name"],
  textarea: ["textbox", "Comment"],
  field: ["combobox", "Role"],
  radio: ["radio", "System"],
  switch: ["switch", "Auto-save"],
  "alert-dialog": ["button", "Discard draft"],
  dialog: ["button", "File details"],
  dropdown: ["button", "View, List"],
  popover: ["button", "Sharing options"],
  tooltip: ["button", "Bold"],
  tabs: ["tab", "Security"],
  slider: ["slider", "Minimum"],
  progress: ["button", "Advance"],
  toast: ["button", "Archive"],
  toggle: ["button", "Bold"],
  "segmented-control": ["radio", "Week"],
  meter: ["progressbar", "Storage"],
  spinner: ["status", "Loading files"],
  avatar: ["img", "Ada Lovelace"],
  accordion: ["button", "Can I try it first?"],
  collapsible: ["button", "Recovery codes"],
  kbd: ["img", "⌘ K"],
  "scroll-area": ["region", "Cities"],
  select: ["combobox", "Role"],
  "password-input": ["textbox", "Password"],
  "number-input": ["textbox", "Guests"],
  "otp-input": ["textbox", "Verification code"],
  calendar: ["checkbox", "Week numbers"],
  "date-picker": ["button", "Clear the period"],
  "date-input": ["button", "Clear the due date"],
  "time-input": ["group", "Remind me at"],
  "wheel-picker": ["spinbutton", "Hour"],
  listbox: ["listbox", "Language"],
  combobox: ["combobox", "Tags"],
  autocomplete: ["combobox", "Language"],
  command: ["button", "Search commands"],
  toolbar: ["button", "Bold"],
  menubar: ["menuitem", "File"],
  tree: ["treeitem", "main.rs"],
  table: ["columnheader", "Invoice"],
  "week-view": ["option", "Planning, Monday 12 October 09:30 to 10:30"],
  board: ["button", "8 votes"],
  sortable: ["listitem", "Outline"],
  "swipe-actions": ["button", "Show actions, Ada, Lunch on Friday?"],
  canvas: ["button", "Zoom in"],
  resizable: ["slider", "Files"],
  "context-menu": ["group", "Clip"],
  "hover-card": ["button", "Grace Hopper"],
  drawer: ["button", "Filters"],
  composer: ["button", "Remove harbor.jpg"],
  "trigger-menu": ["textbox", "Comment"],
  "token-input": ["textbox", "Filter"],
  "file-input": ["button", "Remove harbor.jpg"],
  "image-cropper": ["slider", "Zoom"],
  carousel: ["button", "Next slide"],
  rating: ["slider", "Your rating"],
  "color-picker": ["radio", "Blue"],
  editable: ["button", "Title"],
  pagination: ["button", "Next"],
  stepper: ["button", "Plan"],
  timeline: ["listitem", "Order placed"],
}

export async function waitForPreview(page, slug) {
  const tree = page.locator("[data-rune-a11y]")
  // These show plain text, or nothing that assistive technology reads.
  const text = { badge: "Paid", separator: "Workspace" }[slug]
  if (text) return tree.getByText(text, { exact: true }).waitFor({ state: "attached" })
  if (slug === "skeleton") return tree.locator("> *").first().waitFor({ state: "detached" })
  const [role, name] = controls[slug]
  await tree.getByRole(role, { name, exact: true }).first().waitFor({ state: "attached" })
}
