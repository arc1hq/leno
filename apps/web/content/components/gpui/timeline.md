## API reference

| Call | Effect |
| --- | --- |
| [`Timeline::new`](./api/leno_gpui_ui/timeline/struct.Timeline.html#method.new) | Takes the theme, a key, an accessible name and the events in order. |
| [`Timeline::pending`](./api/leno_gpui_ui/timeline/struct.Timeline.html#method.pending) | Marks the last event as still to come. |
| [`Timeline::rtl`](./api/leno_gpui_ui/timeline/struct.Timeline.html#method.rtl) | Puts the line at the right. |
| [`Timeline::build`](./api/leno_gpui_ui/timeline/struct.Timeline.html#method.build) | Returns the list, which fills its container's width. |
| [`Event::new`](./api/leno_gpui_ui/timeline/struct.Event.html#method.new) | Takes a unique key and a title. |
| [`Event::time`](./api/leno_gpui_ui/timeline/struct.Event.html#method.time) | Says when it happened, in your own words. |
| [`Event::heading`](./api/leno_gpui_ui/timeline/struct.Event.html#method.heading) | Groups events under a heading, such as a day. Events in a row with the same heading share it. |
| [`Event::icon`](./api/leno_gpui_ui/timeline/struct.Event.html#method.icon) | Replaces the dot with an icon. |
| [`Event::content`](./api/leno_gpui_ui/timeline/struct.Event.html#method.content) | Shows anything below the title. |

A screen reader reads content that is plain text. Write text inside another element with `gpui::text!`, so that it is read too.

[GPUI bindings](./api/leno_gpui/timeline/index.html)

## Styling

Change the sizes in `metrics.timeline`. Icons fill a box of `metrics.timeline.icon`.

## Accessibility

Events are a list in one Tab stop, and each says its title and time. Headings can be reached as headings. Controls inside an event keep their own Tab stops. Icons are decoration, so put their meaning in the title.
