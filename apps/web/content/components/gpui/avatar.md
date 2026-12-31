## API reference

| Call | Effect |
| --- | --- |
| [`Avatar::new`](./api/leno_gpui_ui/avatar/struct.Avatar.html#method.new) | Takes the theme and the person’s name. |
| [`Avatar::size`](./api/leno_gpui_ui/avatar/struct.Avatar.html#method.size) | Sets `Sm`, `Md` or `Lg`. |
| [`Avatar::image`](./api/leno_gpui_ui/avatar/struct.Avatar.html#method.image) | Shows a picture. Initials show if it fails or takes a moment to load. |
| [`Avatar::badge`](./api/leno_gpui_ui/avatar/struct.Avatar.html#method.badge) | Adds a dot with a color and a label, such as “Online”. |
| [`AvatarGroup::new`](./api/leno_gpui_ui/avatar/struct.AvatarGroup.html#method.new) | Creates an overlapping row with an accessible name. |
| [`AvatarGroup::max`](./api/leno_gpui_ui/avatar/struct.AvatarGroup.html#method.max) | Limits how many show. The rest become a count. |
| [`AvatarGroup::build`](./api/leno_gpui_ui/avatar/struct.AvatarGroup.html#method.build) | Takes the avatars in order. |

[GPUI bindings](./api/leno_gpui/avatar/index.html)

## Styling

Initials are `muted` on `soft`. Use `style_fallback` to restyle them. Members of a group are ringed in `bg`, so place the group on that color.

## Accessibility

The avatar is an image with the person’s name. A badge adds its label to that name.
