## API reference

| Call | Effect |
| --- | --- |
| [`WeekView::new`](./api/leno_rune_ui/week_view/struct.WeekView.html#method.new) | Takes the theme, a key and an accessible name. |
| [`days`](./api/leno_rune_ui/week_view/struct.WeekView.html#method.days) | Sets the columns. Number the days so that the next day is one more, and leave out the ones you do not show. |
| [`events`](./api/leno_rune_ui/week_view/struct.WeekView.html#method.events) | Sets the events. Each has a key, a title and a slot, and may run over midnight. |
| [`Event::tone`](./api/leno_rune_ui/week_view/struct.Event.html#method.tone) | Colors an event: `Neutral`, `Info`, `Success`, `Warning` or `Danger`. |
| [`Event::locked`](./api/leno_rune_ui/week_view/struct.Event.html#method.locked) | Lets people open an event but not change it, and shows a lock. |
| [`working_hours`](./api/leno_rune_ui/week_view/struct.WeekView.html#method.working_hours) | Shades the other hours. The view opens at the first working hour. |
| [`now`](./api/leno_rune_ui/week_view/struct.WeekView.html#method.now) | Marks the current time. Pass it again when it moves on. |
| [`step`](./api/leno_rune_ui/week_view/struct.WeekView.html#method.step) | Sets the minutes that times snap to. The default is 15. |
| [`on_change`](./api/leno_rune_ui/week_view/struct.WeekView.html#method.on_change) | Receives an added, moved or removed event. Save it, or return an error that says why not. Without this, people can only open events. |
| [`on_open`](./api/leno_rune_ui/week_view/struct.WeekView.html#method.on_open) | Receives the key of an event after a click or Enter. |
| [`build`](./api/leno_rune_ui/week_view/struct.WeekView.html#method.build) | Takes a `week_view::Model` and where the app keeps it. |
| [`Model::add`](./api/leno_rune/spans/struct.Model.html#method.add) | Holds a new event that the keyboard can place, such as from a button. |
| [`Model::show`](./api/leno_rune/spans/struct.Model.html#method.show) | Scrolls to an event and makes it the current one. |

People drag on empty hours to add an event, drag an event to move it, and drag its edges to change its length. Dragging between the hours and the row above them switches between a set time and whole days.

Translate the texts with `time`, `label`, `words`, `hint`, `new_title` and `all_day`.

## Styling

The view fills its parent’s width and shows all hours. Give the parent a height to make the hours scroll. `style_heading` and `style_event` restyle the headings and the events. Sizes are in `metrics.week`.

## Accessibility

The view has one Tab stop. The arrow keys go to an event, Enter opens it and Delete removes it. Space picks it up: the arrows move it, Shift with an arrow changes its length, Enter keeps it and Escape puts it back. N adds an event. A screen reader says each change, or your reason for refusing it. Give each day a full name with `Day::name`.
