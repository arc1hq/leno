## API reference

| Call | Effect |
| --- | --- |
| [`Kbd::new`](./api/leno_gpui_ui/kbd/struct.Kbd.html#method.new) | Takes the theme and one string per key. |
| [`Kbd::label`](./api/leno_gpui_ui/kbd/struct.Kbd.html#method.label) | Replaces the spoken name, which joins the keys with spaces. |
| [`Kbd::style_key`](./api/leno_gpui_ui/kbd/struct.Kbd.html#method.style_key) | Restyles every key. |
| [`Kbd::build`](./api/leno_gpui_ui/kbd/struct.Kbd.html#method.build) | Returns the keys. |

## Styling

Each key is a flat `soft` cap with a `border` edge, at least as wide as it is tall.

## Accessibility

Symbols such as ⌘ may be read poorly or skipped. Pass a label such as “Command K”. Kbd only shows a shortcut. Your app handles it.
