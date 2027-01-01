// The component that each module of `leno` is part of. Its guide sends people there first.
import { componentPath, frameworks, type Framework } from "../src/content.ts"
import { components } from "./catalog.ts"

/** With `hint`, the guide shows this component to try. Without, it shows simulated input. */
interface Finished {
  component: string
  hint?: string
}

const finished: Record<string, Finished> = {
  // Behaviors
  roving: { component: "tabs" },
  grid: { component: "calendar", hint: "Press a day, then move with the arrow keys. Tab leaves the whole grid at once." },
  spatial: { component: "canvas" },
  typeahead: { component: "select", hint: "Open the list and type the first letters of an option." },
  focus: { component: "popover" },
  focus_recovery: { component: "editable" },
  selection: { component: "listbox" },
  choice: { component: "checkbox" },
  cell_range: { component: "table", hint: "Press a cell, then hold Shift and press an arrow key. Escape collapses the range." },
  lasso: { component: "canvas", hint: "Drag with the mouse from an empty spot across several cards." },
  collection: { component: "listbox" },
  listbox: { component: "listbox", hint: "Press an option, then use the arrow keys. Latin is disabled, so it is skipped." },
  filter: { component: "autocomplete", hint: "Type a letter, such as “g”. Only the languages that match stay." },
  async_options: { component: "combobox", hint: "Type to load tags. Search for “errors” to see a request fail, then try again." },
  chips: { component: "combobox", hint: "Press ← at the start of the field to reach the tags. Backspace removes one." },
  inline_edit: { component: "editable", hint: "Double-click the title to edit it. Enter saves, and Escape puts the text back." },
  preview: { component: "rating" },
  tree_collection: { component: "tree", hint: "Open and close folders. Only the rows in view take part in arrow keys." },
  trigger: { component: "trigger-menu", hint: "Type @ for people, or / at the start for commands." },
  token_text: { component: "token-input", hint: "Type @ or # and pick something. Backspace removes it as one piece." },
  drag: { component: "image-cropper" },
  auto_scroll: { component: "canvas" },
  reorder: { component: "sortable", hint: "Drag an item. Or focus one, press Space, and move it with the arrow keys." },
  tree_reorder: { component: "tree", hint: "Drag a file into another folder. Move sideways to change its level." },
  transfer: { component: "board", hint: "Drag a card to another column. Press Escape during the drag to put it back." },
  movement: { component: "canvas", hint: "Drag a card. Hold Shift and press another one to move both." },
  resize: { component: "canvas", hint: "Select the Poster card and drag its edges. It stops at its smallest size." },
  area: { component: "color-picker", hint: "Drag across the field. It sets saturation and brightness together." },
  spans: { component: "week-view", hint: "Drag an event to move it, or drag its lower edge to make it longer." },
  "spans::board": { component: "week-view", hint: "Press an event, then press Space and move it with the arrow keys." },
  swipe: { component: "drawer", hint: "Open Filters and drag the drawer down. A short, slow drag springs back." },
  swipe_actions: { component: "swipe-actions", hint: "Drag a message sideways to see its actions. Opening another closes the first." },
  snap_points: { component: "drawer", hint: "Open Places and drag the drawer. It rests at three heights." },
  wheel_picker: { component: "wheel-picker", hint: "Drag or scroll a wheel. It settles on the nearest option." },
  popup: { component: "popover" },
  popup_controller: { component: "popover" },
  layer: { component: "dialog" },
  hover: { component: "hover-card", hint: "Rest the pointer on the name, then move it into the card. The card stays." },
  group: { component: "tooltip", hint: "Rest the pointer on a button, then move to the next. Its hint opens at once." },
  presence: { component: "toast" },
  auto_close: { component: "toast", hint: "Press Archive and rest the pointer on the notice. It waits until you leave." },
  disclosure: { component: "accordion", hint: "Open a question, then another one." },
  viewport: { component: "canvas", hint: "Scroll to pan. Use the buttons to zoom, or pinch." },
  connect: { component: "canvas", hint: "Drag from the dot on Caption to a dot on Poster." },
  // Patterns
  board: { component: "board", hint: "Drag a card. The middle column takes two cards at most." },
  calendar: { component: "calendar", hint: "Pick a day, or move with the arrow keys." },
  canvas: { component: "canvas", hint: "Move, select and link the cards. Scroll to pan." },
  carousel: { component: "carousel", hint: "Drag the slides, or use the buttons." },
  composer: { component: "composer", hint: "Write a message and send it. The button then stops the answer." },
  date_field: { component: "date-input", hint: "Type numbers, or press ↑ and ↓ to change one part." },
  files: { component: "file-input", hint: "Add a file that is not a photo to see why it is refused." },
  image_cropper: { component: "image-cropper", hint: "Drag the frame or its corners, and zoom the image." },
  pagination: { component: "pagination", hint: "Go to another page and see where the gaps move." },
  rating: { component: "rating", hint: "Move over the stars for a preview. Only a press changes the score." },
  stepper: { component: "stepper", hint: "Go back to any step, but only forward to the next one." },
  timeline: { component: "timeline", hint: "Confirm the delivery to finish the line." },
  week: { component: "week-view", hint: "Drag an event to another day or time." },
  // Utilities
  color: { component: "color-picker", hint: "Pick a color and see it as text. Type another one to read it back." },
}

/** What a guide says and shows about its component. Nothing for a module that no component covers. */
export function finishedOf(namespace: string, module: string) {
  const entry = finished[module]
  if (!entry) return
  const component = components.find(({ slug }) => slug === entry.component)
  if (!component) throw Error("No component called " + entry.component + " in plugins/finished.ts")
  const { slug, title } = component
  const link = (name: Framework) =>
    "[" + title + " for " + frameworks[name] + "](." + componentPath(name, slug) + ")"
  const whole = namespace === "pattern"
  const note =
    "This is " + (whole ? "" : "one part of ") + "the logic behind " + title + ", without any UI. " +
    "To use a finished " + (whole ? "one" : "control") + ", see " + link("rune") + " or " + link("gpui") + "."
  return { note, demo: entry.hint ? { slug, hint: entry.hint } : undefined }
}

export const finishedModules = Object.keys(finished)
